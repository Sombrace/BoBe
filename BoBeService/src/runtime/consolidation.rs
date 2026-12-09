use std::sync::Arc;
use std::time::{Duration, Instant};

use jiff::civil::{self, Time};
use serde_json::json;
use tokio_util::sync::CancellationToken;
use uuid::Uuid;

use crate::agent::PiRuntime;
use crate::error::AppError;
use crate::provider::JobInput;
use crate::provider::memory_file::{MemoryFile, TARGET_MAX_BYTES};
use crate::util::time::Timestamp;

const DEFAULT_FIRE_AT: Time = civil::time(3, 0, 0, 0);

pub(crate) struct ConsolidationScheduler {
    workers: Arc<PiRuntime>,
    memory_file: Arc<MemoryFile>,
    personal_data_lifecycle: Arc<tokio::sync::RwLock<()>>,
    fire_at: Time,
}

impl ConsolidationScheduler {
    pub(crate) fn new(
        workers: Arc<PiRuntime>,
        memory_file: Arc<MemoryFile>,
        personal_data_lifecycle: Arc<tokio::sync::RwLock<()>>,
    ) -> Self {
        Self {
            workers,
            memory_file,
            personal_data_lifecycle,
            fire_at: DEFAULT_FIRE_AT,
        }
    }

    pub(crate) async fn run(self, shutdown: CancellationToken) {
        let mut first_pass = true;
        loop {
            let needs_catchup = first_pass
                && self
                    .memory_file
                    .read()
                    .await
                    .is_ok_and(|body| body.len() > TARGET_MAX_BYTES * 3 / 4);
            first_pass = false;
            let scheduled_wait = duration_until_next(self.fire_at, Timestamp::now());
            let wait = if needs_catchup {
                Duration::ZERO
            } else {
                scheduled_wait.min(Duration::from_mins(15))
            };
            tracing::info!(
                wait_secs = wait.as_secs(),
                fire_at = %self.fire_at,
                "consolidation.sleeping"
            );

            if shutdown
                .run_until_cancelled(tokio::time::sleep(wait))
                .await
                .is_none()
            {
                tracing::info!("consolidation.stopped");
                return;
            }

            let oversized = self
                .memory_file
                .read()
                .await
                .is_ok_and(|body| body.len() > TARGET_MAX_BYTES * 3 / 4);
            if wait < scheduled_wait && !oversized {
                continue;
            }

            match self.consolidate_once().await {
                Ok(()) => {}
                Err(AppError::Conflict(reason)) => {
                    tracing::info!(reason = %reason, "consolidation.skipped");
                }
                Err(e) => {
                    tracing::warn!(err = %e, "consolidation.run_failed");
                }
            }
        }
    }

    pub(crate) async fn consolidate_once(&self) -> Result<(), AppError> {
        let _personal_data = self.personal_data_lifecycle.read().await;
        let started = Instant::now();

        let before = self.memory_file.read().await?;
        let before_bytes = before.len();

        let job = JobInput {
            job_id: Uuid::new_v4(),
            kind: "consolidate".into(),
            instructions: format!(
                "Read the markdown in `input.body`. Produce a pruned, deduplicated \
                 version that preserves all load-bearing facts but drops near-duplicates, \
                 stale Recent entries that aren't promoted to Long-term, and noise. \
                 Target ≤ {TARGET_MAX_BYTES} bytes. \
                 Return JSON {{\"body\": \"<the new full markdown>\"}} — do not write \
                 to memory.md yourself; the daemon owns that file."
            ),
            input: json!({ "body": before }),
        };

        let out = self
            .workers
            .run_auxiliary(crate::provider::AuxiliaryClass::Consolidate, job)
            .await
            .map_err(|e| AppError::Internal(format!("consolidation inference: {e}")))?;

        let new_body = out
            .output
            .get("body")
            .and_then(|v| v.as_str())
            .ok_or_else(|| {
                AppError::Internal("consolidate worker returned no `output.body`".into())
            })?
            .to_string();

        if new_body.trim().is_empty() {
            return Err(AppError::Internal(
                "consolidate worker returned empty body — refusing to clobber memory.md".into(),
            ));
        }

        let after_bytes = new_body.len();

        let writer = self.memory_file.acquire_writer().await;
        let current = writer.read().await?;
        if current != before {
            tracing::warn!(
                before_bytes,
                current_bytes = current.len(),
                "consolidation.aborted_concurrent_write"
            );
            return Err(AppError::Conflict(
                "memory.md changed during consolidation; skipping this pass".into(),
            ));
        }
        writer.replace_all(new_body).await?;
        drop(writer);

        let took = started.elapsed();
        tracing::info!(
            before_bytes,
            after_bytes,
            saved_bytes = before_bytes.saturating_sub(after_bytes),
            took_ms = took.as_millis(),
            "consolidation.run_complete"
        );

        Ok(())
    }
}

fn duration_until_next(fire_at: Time, now: Timestamp) -> Duration {
    let now_local = now.local();
    let target = now_local
        .with()
        .time(fire_at)
        .build()
        .ok()
        .filter(|today| *today > now_local)
        .or_else(|| {
            now_local
                .date()
                .tomorrow()
                .and_then(|tomorrow| {
                    tomorrow
                        .to_datetime(fire_at)
                        .to_zoned_datetime(now_local.time_zone().clone())
                })
                .ok()
        });
    target
        .and_then(|target| Duration::try_from(target.timestamp().duration_since(now.get())).ok())
        .unwrap_or(Duration::from_hours(24))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn local(hour: i8) -> Timestamp {
        civil::date(2026, 5, 8)
            .at(hour, 0, 0, 0)
            .to_zoned_datetime(jiff::tz::TimeZone::system())
            .unwrap()
            .timestamp()
            .into()
    }

    #[test]
    fn duration_until_next_picks_today_when_in_future() {
        let d = duration_until_next(civil::time(3, 0, 0, 0), local(1));
        assert!(d.abs_diff(Duration::from_hours(2)) <= Duration::from_secs(1));
    }

    #[test]
    fn duration_until_next_picks_tomorrow_when_past() {
        let d = duration_until_next(civil::time(3, 0, 0, 0), local(4));
        assert!(d.abs_diff(Duration::from_hours(23)) <= Duration::from_secs(1));
    }
}
