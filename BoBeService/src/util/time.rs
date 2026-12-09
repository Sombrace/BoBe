use std::fmt;
use std::ops::{Add, AddAssign, Sub, SubAssign};
use std::str::FromStr;

use jiff::SignedDuration;
use jiff::civil::DateTime;
use jiff::tz::{Offset, TimeZone};
use serde::de::Error as _;
use sqlx::encode::IsNull;
use sqlx::error::BoxDynError;
use sqlx::sqlite::{Sqlite, SqliteArgumentsBuffer, SqliteTypeInfo, SqliteValueRef};
use sqlx::{Decode, Encode, Type, TypeInfo, ValueRef};

const JULIAN_DAY_AT_UNIX_EPOCH: f64 = 2_440_587.5;
const SECONDS_PER_DAY: f64 = 86_400.0;

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub(crate) struct Timestamp(jiff::Timestamp);

impl Timestamp {
    pub(crate) const MIN: Self = Self(jiff::Timestamp::MIN);

    pub(crate) fn now() -> Self {
        Self(jiff::Timestamp::now())
    }

    pub(crate) const fn get(self) -> jiff::Timestamp {
        self.0
    }

    pub(crate) fn duration_since(self, earlier: Self) -> SignedDuration {
        self.0.duration_since(earlier.0)
    }

    pub(crate) fn checked_add(self, duration: SignedDuration) -> Option<Self> {
        self.0.checked_add(duration).ok().map(Self)
    }

    pub(crate) fn checked_sub(self, duration: SignedDuration) -> Option<Self> {
        self.0.checked_sub(duration).ok().map(Self)
    }

    pub(crate) fn seconds(self) -> String {
        format!("{:.0}", self.0)
    }

    pub(crate) fn millis(self) -> String {
        format!("{:.3}", self.0)
    }

    pub(crate) fn nanos(self) -> String {
        format!("{:.9}", self.0)
    }

    pub(crate) fn with_utc_offset(self) -> String {
        format!(
            "{:.*}",
            self.si_precision(),
            self.0.display_with_offset(Offset::UTC)
        )
    }

    pub(crate) fn local(self) -> jiff::ZonedDateTime {
        self.0.to_zoned_datetime(TimeZone::system())
    }

    pub(crate) fn utc_date(self) -> jiff::civil::Date {
        self.0.to_zoned_datetime(TimeZone::UTC).date()
    }

    fn si_precision(self) -> usize {
        let nanos = self.0.as_nanosecond().rem_euclid(1_000_000_000);
        if nanos == 0 {
            0
        } else if nanos % 1_000_000 == 0 {
            3
        } else if nanos % 1_000 == 0 {
            6
        } else {
            9
        }
    }
}

impl From<jiff::Timestamp> for Timestamp {
    fn from(timestamp: jiff::Timestamp) -> Self {
        Self(timestamp)
    }
}

impl From<Timestamp> for jiff::Timestamp {
    fn from(timestamp: Timestamp) -> Self {
        timestamp.0
    }
}

impl fmt::Display for Timestamp {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{:.*}", self.si_precision(), self.0)
    }
}

impl FromStr for Timestamp {
    type Err = jiff::Error;

    fn from_str(text: &str) -> Result<Self, Self::Err> {
        text.parse().map(Self)
    }
}

impl Add<SignedDuration> for Timestamp {
    type Output = Self;

    fn add(self, duration: SignedDuration) -> Self {
        Self(self.0 + duration)
    }
}

impl AddAssign<SignedDuration> for Timestamp {
    fn add_assign(&mut self, duration: SignedDuration) {
        self.0 += duration;
    }
}

impl Sub<SignedDuration> for Timestamp {
    type Output = Self;

    fn sub(self, duration: SignedDuration) -> Self {
        Self(self.0 - duration)
    }
}

impl SubAssign<SignedDuration> for Timestamp {
    fn sub_assign(&mut self, duration: SignedDuration) {
        self.0 -= duration;
    }
}

impl Sub for Timestamp {
    type Output = SignedDuration;

    fn sub(self, earlier: Self) -> SignedDuration {
        self.duration_since(earlier)
    }
}

impl serde::Serialize for Timestamp {
    fn serialize<S: serde::Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        serializer.collect_str(self)
    }
}

impl<'de> serde::Deserialize<'de> for Timestamp {
    fn deserialize<D: serde::Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        let text = <std::borrow::Cow<'de, str>>::deserialize(deserializer)?;
        text.parse().map_err(D::Error::custom)
    }
}

impl Type<Sqlite> for Timestamp {
    fn type_info() -> SqliteTypeInfo {
        <str as Type<Sqlite>>::type_info()
    }

    fn compatible(ty: &SqliteTypeInfo) -> bool {
        matches!(ty.name(), "DATETIME" | "TEXT" | "INTEGER" | "REAL")
    }
}

impl Encode<'_, Sqlite> for Timestamp {
    fn encode_by_ref(&self, buf: &mut SqliteArgumentsBuffer) -> Result<IsNull, BoxDynError> {
        Encode::<Sqlite>::encode(self.with_utc_offset(), buf)
    }
}

impl<'r> Decode<'r, Sqlite> for Timestamp {
    fn decode(value: SqliteValueRef<'r>) -> Result<Self, BoxDynError> {
        let storage = value.type_info().name().to_owned();
        let decoded = match storage.as_str() {
            "INTEGER" => jiff::Timestamp::from_second(<i64 as Decode<Sqlite>>::decode(value)?).ok(),
            "REAL" => from_julian_day(<f64 as Decode<Sqlite>>::decode(value)?),
            _ => {
                let text = <&str as Decode<Sqlite>>::decode(value)?;
                return stored(text)
                    .map(Self)
                    .ok_or_else(|| format!("invalid datetime: {text}").into());
            }
        };
        decoded
            .map(Self)
            .ok_or_else(|| format!("invalid {storage} datetime").into())
    }
}

fn stored(text: &str) -> Option<jiff::Timestamp> {
    if let Ok(timestamp) = text.parse::<jiff::Timestamp>() {
        return Some(timestamp);
    }
    let civil = text.parse::<DateTime>().ok()?;
    TimeZone::UTC.to_timestamp(civil).ok()
}

fn from_julian_day(day: f64) -> Option<jiff::Timestamp> {
    let elapsed = (day - JULIAN_DAY_AT_UNIX_EPOCH) * SECONDS_PER_DAY;
    if !elapsed.is_finite() {
        return None;
    }
    let seconds = elapsed.floor();
    let nanos = ((elapsed - seconds) * 1e9) as i32;
    jiff::Timestamp::new(seconds as i64, nanos).ok()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn at(text: &str) -> Timestamp {
        text.parse().unwrap()
    }

    #[test]
    fn formats_match_the_strings_already_stored_and_sent() {
        let cases = [
            (
                "2026-01-15T09:30:15Z",
                "2026-01-15T09:30:15Z",
                "2026-01-15T09:30:15+00:00",
            ),
            (
                "2026-01-15T09:30:15.5Z",
                "2026-01-15T09:30:15.500Z",
                "2026-01-15T09:30:15.500+00:00",
            ),
            (
                "2026-01-15T09:30:15.1234Z",
                "2026-01-15T09:30:15.123400Z",
                "2026-01-15T09:30:15.123400+00:00",
            ),
            (
                "2026-01-15T09:30:15.123456789Z",
                "2026-01-15T09:30:15.123456789Z",
                "2026-01-15T09:30:15.123456789+00:00",
            ),
            (
                "1969-12-31T23:59:59.25Z",
                "1969-12-31T23:59:59.250Z",
                "1969-12-31T23:59:59.250+00:00",
            ),
        ];
        for (input, serialized, encoded) in cases {
            let time = at(input);
            assert_eq!(time.to_string(), serialized);
            assert_eq!(
                serde_json::to_string(&time).unwrap(),
                format!("\"{serialized}\"")
            );
            assert_eq!(time.with_utc_offset(), encoded);
        }
        let time = at("2026-01-15T09:30:15.987654321Z");
        assert_eq!(time.seconds(), "2026-01-15T09:30:15Z");
        assert_eq!(time.millis(), "2026-01-15T09:30:15.987Z");
        assert_eq!(time.nanos(), "2026-01-15T09:30:15.987654321Z");
        assert_eq!(
            at("2026-01-15T09:30:15Z").millis(),
            "2026-01-15T09:30:15.000Z"
        );
    }

    #[test]
    fn decodes_every_stored_text_form() {
        let expected = |text: &str| at(text).get();
        let cases = [
            (
                "2026-01-15T09:30:15.123456789+00:00",
                "2026-01-15T09:30:15.123456789Z",
            ),
            ("2026-01-15T09:30:15.123Z", "2026-01-15T09:30:15.123Z"),
            ("2026-01-15T11:30:15.123+02:00", "2026-01-15T09:30:15.123Z"),
            ("2026-01-15 09:30:15.123", "2026-01-15T09:30:15.123Z"),
            ("2026-01-15 09:30:15.123Z", "2026-01-15T09:30:15.123Z"),
            ("2026-01-15 11:30:15.123+02:00", "2026-01-15T09:30:15.123Z"),
            ("2026-01-15 09:30", "2026-01-15T09:30:00Z"),
            ("2026-01-15 09:30Z", "2026-01-15T09:30:00Z"),
            ("2026-01-15 11:30+02:00", "2026-01-15T09:30:00Z"),
            ("2026-01-15T09:30", "2026-01-15T09:30:00Z"),
            ("2026-01-15T09:30Z", "2026-01-15T09:30:00Z"),
            ("2026-01-15T11:30+02:00", "2026-01-15T09:30:00Z"),
            ("2026-01-15T09:30:15.123", "2026-01-15T09:30:15.123Z"),
        ];
        for (stored_text, instant) in cases {
            assert_eq!(
                stored(stored_text),
                Some(expected(instant)),
                "{stored_text}"
            );
        }
        assert_eq!(stored("yesterday"), None);
        assert_eq!(
            from_julian_day(2_461_055.896_006_944_4).map(|time| Timestamp(time).seconds()),
            Some("2026-01-15T09:30:15Z".to_owned())
        );
        assert_eq!(from_julian_day(f64::NAN), None);
    }

    #[tokio::test]
    async fn round_trips_through_sqlite_columns() {
        let pool = sqlx::SqlitePool::connect("sqlite::memory:").await.unwrap();
        let time = at("2026-01-15T09:30:15.123456Z");
        let (stored_text, decoded): (String, Timestamp) = sqlx::query_as("SELECT ?1, ?1")
            .bind(time)
            .fetch_one(&pool)
            .await
            .unwrap();
        assert_eq!(stored_text, "2026-01-15T09:30:15.123456+00:00");
        assert_eq!(decoded, time);
        let (from_default, from_integer, from_real): (Timestamp, Timestamp, Timestamp) = sqlx::query_as(
            "SELECT strftime('%Y-%m-%dT%H:%M:%fZ', '2026-01-15 09:30:15.123'), 1768469415, julianday('2026-01-15 09:30:15')",
        )
        .fetch_one(&pool)
        .await
        .unwrap();
        assert_eq!(from_default, at("2026-01-15T09:30:15.123Z"));
        assert_eq!(from_integer, at("2026-01-15T09:30:15Z"));
        assert_eq!(from_real.seconds(), "2026-01-15T09:30:15Z");
    }
}
