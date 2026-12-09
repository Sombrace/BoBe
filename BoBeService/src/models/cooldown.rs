use jiff::SignedDuration;

use super::ids::CooldownId;
use crate::util::time::Timestamp;

#[derive(Debug, Clone)]
pub(crate) struct CooldownInfo {
    pub(crate) remaining: SignedDuration,
    pub(crate) cooldown_type: String,
}

#[derive(Debug, Clone, serde::Serialize, serde::Deserialize, sqlx::FromRow)]
pub(crate) struct Cooldown {
    pub(crate) id: CooldownId,
    pub(crate) last_engagement: Option<Timestamp>,
    pub(crate) last_user_response: Option<Timestamp>,
    pub(crate) created_at: Timestamp,
    pub(crate) updated_at: Timestamp,
}

impl Cooldown {
    pub(crate) fn new() -> Self {
        let now = Timestamp::now();
        Self {
            id: CooldownId::new(),
            last_engagement: None,
            last_user_response: None,
            created_at: now,
            updated_at: now,
        }
    }

    pub(crate) fn check_cooldown(
        &self,
        base_minutes: i64,
        extended_minutes: i64,
    ) -> Option<CooldownInfo> {
        let now = Timestamp::now();

        if let Some(last_response) = self.last_user_response {
            let extended =
                SignedDuration::try_from_mins(extended_minutes).unwrap_or(SignedDuration::MAX);
            let elapsed = now - last_response;
            if elapsed < extended {
                return Some(CooldownInfo {
                    remaining: extended - elapsed,
                    cooldown_type: "user_response".to_owned(),
                });
            }
        }

        if let Some(last_eng) = self.last_engagement {
            let base = SignedDuration::try_from_mins(base_minutes).unwrap_or(SignedDuration::MAX);
            let elapsed = now - last_eng;
            if elapsed < base {
                return Some(CooldownInfo {
                    remaining: base - elapsed,
                    cooldown_type: "ai_engagement".to_owned(),
                });
            }
        }

        None
    }
}
