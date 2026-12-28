use chrono::{
    DateTime, Datelike, FixedOffset, Local, NaiveDate, NaiveDateTime, TimeZone, Timelike, Utc,
};
use serde::de::Error as _;
use serde::{Deserialize, Deserializer, Serialize, Serializer};
use std::fmt;
use std::str::FromStr;

/// Deserializes a present JSON `null` as `T::default()`, matching Newtonsoft's
/// handling of missing/null fields for the reference and value properties used
/// by the protocol.
pub fn deserialize_or_default<'de, D, T>(deserializer: D) -> Result<T, D::Error>
where
    D: Deserializer<'de>,
    T: Deserialize<'de> + Default,
{
    Ok(Option::<T>::deserialize(deserializer)?.unwrap_or_default())
}

/// Port of .NET `System.TimeSpan`, preserving its 100 ns tick precision.
///
/// Serializes in the invariant constant (`"c"`) format used by Newtonsoft's
/// `TimeSpanConverter`, e.g. `"00:00:05"` or `"1.00:00:02"`.
#[derive(Copy, Clone, Debug, Default, Eq, Hash, Ord, PartialEq, PartialOrd)]
pub struct TimeSpan {
    ticks: i64,
}

impl TimeSpan {
    pub const TICKS_PER_MICROSECOND: i64 = 10;
    pub const TICKS_PER_MILLISECOND: i64 = 10_000;
    pub const TICKS_PER_SECOND: i64 = 10_000_000;
    pub const TICKS_PER_MINUTE: i64 = 600_000_000;
    pub const TICKS_PER_HOUR: i64 = 36_000_000_000;
    pub const TICKS_PER_DAY: i64 = 864_000_000_000;

    pub const ZERO: Self = Self { ticks: 0 };

    pub const fn from_ticks(ticks: i64) -> Self {
        Self { ticks }
    }

    pub const fn from_milliseconds(milliseconds: i64) -> Self {
        Self {
            ticks: milliseconds * Self::TICKS_PER_MILLISECOND,
        }
    }

    pub const fn from_seconds(seconds: i64) -> Self {
        Self {
            ticks: seconds * Self::TICKS_PER_SECOND,
        }
    }

    pub const fn from_days(days: i64) -> Self {
        Self {
            ticks: days * Self::TICKS_PER_DAY,
        }
    }

    pub const fn ticks(self) -> i64 {
        self.ticks
    }

    pub const fn is_zero(self) -> bool {
        self.ticks == 0
    }
}

impl fmt::Display for TimeSpan {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let negative = self.ticks < 0;
        let mut remaining = self.ticks.unsigned_abs();
        let days = remaining / Self::TICKS_PER_DAY as u64;
        remaining %= Self::TICKS_PER_DAY as u64;
        let hours = remaining / Self::TICKS_PER_HOUR as u64;
        remaining %= Self::TICKS_PER_HOUR as u64;
        let minutes = remaining / Self::TICKS_PER_MINUTE as u64;
        remaining %= Self::TICKS_PER_MINUTE as u64;
        let seconds = remaining / Self::TICKS_PER_SECOND as u64;
        let fraction = remaining % Self::TICKS_PER_SECOND as u64;

        if negative {
            f.write_str("-")?;
        }
        if days > 0 {
            write!(f, "{days}.")?;
        }
        write!(f, "{hours:02}:{minutes:02}:{seconds:02}")?;
        if fraction > 0 {
            write!(f, ".{fraction:07}")?;
        }
        Ok(())
    }
}

impl FromStr for TimeSpan {
    type Err = String;

    fn from_str(value: &str) -> Result<Self, Self::Err> {
        let text = value.trim();
        if text.is_empty() {
            return Err("empty TimeSpan".to_owned());
        }
        let (negative, text) = if let Some(rest) = text.strip_prefix('-') {
            (true, rest)
        } else if let Some(rest) = text.strip_prefix('+') {
            (false, rest)
        } else {
            (false, text)
        };

        let mut parts = text.split(':');
        let first = parts.next().ok_or_else(|| "missing hours".to_owned())?;
        let minutes_text = parts.next().ok_or_else(|| "missing minutes".to_owned())?;
        let seconds_text = parts.next().ok_or_else(|| "missing seconds".to_owned())?;
        if parts.next().is_some() {
            return Err(format!("invalid TimeSpan: {value}"));
        }

        let (days_text, hours_text) = match first.split_once('.') {
            Some((days, hours)) => (Some(days), hours),
            None => (None, first),
        };
        let (seconds_only, fraction_text) = match seconds_text.split_once('.') {
            Some((seconds, fraction)) => (seconds, Some(fraction)),
            None => (seconds_text, None),
        };

        let days = parse_component(days_text.unwrap_or("0"), value)?;
        let hours = parse_component(hours_text, value)?;
        let minutes = parse_component(minutes_text, value)?;
        let seconds = parse_component(seconds_only, value)?;
        if minutes >= 60 || seconds >= 60 {
            return Err(format!("invalid TimeSpan: {value}"));
        }

        let fraction_ticks = match fraction_text {
            None => 0,
            Some(fraction) => {
                if fraction.is_empty()
                    || fraction.len() > 7
                    || !fraction.bytes().all(|byte| byte.is_ascii_digit())
                {
                    return Err(format!("invalid TimeSpan fraction: {value}"));
                }
                let mut padded = fraction.to_owned();
                padded.extend(std::iter::repeat_n('0', 7 - fraction.len()));
                padded
                    .parse::<i64>()
                    .map_err(|_| format!("invalid TimeSpan fraction: {value}"))?
            }
        };

        let total = days
            .checked_mul(Self::TICKS_PER_DAY as u64)
            .and_then(|v| v.checked_add(hours.checked_mul(Self::TICKS_PER_HOUR as u64)?))
            .and_then(|v| v.checked_add(minutes.checked_mul(Self::TICKS_PER_MINUTE as u64)?))
            .and_then(|v| v.checked_add(seconds.checked_mul(Self::TICKS_PER_SECOND as u64)?))
            .and_then(|v| v.checked_add(fraction_ticks as u64))
            .ok_or_else(|| format!("TimeSpan out of range: {value}"))?;

        let total = i64::try_from(total).map_err(|_| format!("TimeSpan out of range: {value}"))?;
        Ok(Self {
            ticks: if negative {
                total
                    .checked_neg()
                    .ok_or_else(|| format!("TimeSpan out of range: {value}"))?
            } else {
                total
            },
        })
    }
}

fn parse_component(component: &str, whole: &str) -> Result<u64, String> {
    if component.is_empty() || !component.bytes().all(|byte| byte.is_ascii_digit()) {
        return Err(format!("invalid TimeSpan: {whole}"));
    }
    component
        .parse::<u64>()
        .map_err(|_| format!("invalid TimeSpan: {whole}"))
}

impl Serialize for TimeSpan {
    fn serialize<S>(&self, serializer: S) -> Result<S::Ok, S::Error>
    where
        S: Serializer,
    {
        serializer.collect_str(self)
    }
}

impl<'de> Deserialize<'de> for TimeSpan {
    fn deserialize<D>(deserializer: D) -> Result<Self, D::Error>
    where
        D: Deserializer<'de>,
    {
        match Option::<String>::deserialize(deserializer)? {
            Some(text) => TimeSpan::from_str(&text).map_err(D::Error::custom),
            None => Ok(TimeSpan::ZERO),
        }
    }
}

/// Preserves the subset of `System.DateTime` kind information that affects
/// Newtonsoft.Json serialization.
#[derive(Copy, Clone, Debug, Default, Eq, Hash, PartialEq)]
pub enum DateTimeKind {
    Utc,
    Local,
    #[default]
    Unspecified,
}

/// Port of .NET `System.DateTime` as serialized by Newtonsoft.Json.
///
/// UTC values end in `Z`, local values include their UTC offset, and
/// unspecified values have no suffix. Fractional seconds use up to seven
/// digits with trailing zeros removed.
#[derive(Copy, Clone, Debug, Eq, Hash, PartialEq)]
pub struct DotNetDateTime {
    value: DateTime<FixedOffset>,
    kind: DateTimeKind,
}

impl DotNetDateTime {
    /// .NET `DateTime.MinValue` (`0001-01-01T00:00:00`, unspecified).
    pub fn min_value() -> Self {
        let naive = NaiveDate::from_ymd_opt(1, 1, 1)
            .expect("valid minimum date")
            .and_hms_opt(0, 0, 0)
            .expect("valid midnight");
        let offset = FixedOffset::east_opt(0).expect("zero offset");
        let value = offset
            .from_local_datetime(&naive)
            .single()
            .expect("unambiguous local time");
        Self {
            value,
            kind: DateTimeKind::Unspecified,
        }
    }

    pub fn from_utc(value: DateTime<Utc>) -> Self {
        let offset = FixedOffset::east_opt(0).expect("zero offset");
        Self {
            value: value.with_timezone(&offset),
            kind: DateTimeKind::Utc,
        }
    }

    pub fn from_local(value: DateTime<Local>) -> Self {
        Self {
            value: value.fixed_offset(),
            kind: DateTimeKind::Local,
        }
    }

    pub fn from_unspecified(value: NaiveDateTime) -> Self {
        let offset = FixedOffset::east_opt(0).expect("zero offset");
        Self {
            value: offset
                .from_local_datetime(&value)
                .single()
                .expect("unambiguous naive time"),
            kind: DateTimeKind::Unspecified,
        }
    }

    pub const fn kind(self) -> DateTimeKind {
        self.kind
    }

    pub fn to_utc(self) -> DateTime<Utc> {
        self.value.with_timezone(&Utc)
    }
}

impl Default for DotNetDateTime {
    fn default() -> Self {
        Self::min_value()
    }
}

impl From<DateTime<Utc>> for DotNetDateTime {
    fn from(value: DateTime<Utc>) -> Self {
        Self::from_utc(value)
    }
}

impl From<DateTime<Local>> for DotNetDateTime {
    fn from(value: DateTime<Local>) -> Self {
        Self::from_local(value)
    }
}

impl fmt::Display for DotNetDateTime {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        // chrono's year formatting is zero-padded to four digits for the
        // normal DateTime range.
        write!(
            f,
            "{:04}-{:02}-{:02}T{:02}:{:02}:{:02}",
            self.value.year(),
            self.value.month(),
            self.value.day(),
            self.value.hour(),
            self.value.minute(),
            self.value.second()
        )?;
        let ticks = self.value.timestamp_subsec_nanos() / 100;
        if ticks != 0 {
            let fraction = format!("{ticks:07}");
            let fraction = fraction.trim_end_matches('0');
            write!(f, ".{fraction}")?;
        }
        match self.kind {
            DateTimeKind::Utc => f.write_str("Z"),
            DateTimeKind::Unspecified => Ok(()),
            DateTimeKind::Local => {
                let total_minutes = self.value.offset().local_minus_utc() / 60;
                let sign = if total_minutes < 0 { '-' } else { '+' };
                let total_minutes = total_minutes.unsigned_abs();
                let hours = total_minutes / 60;
                let minutes = total_minutes % 60;
                write!(f, "{sign}{hours:02}:{minutes:02}")
            }
        }
    }
}

impl FromStr for DotNetDateTime {
    type Err = String;

    fn from_str(value: &str) -> Result<Self, Self::Err> {
        let text = value.trim();
        if text.is_empty() {
            return Err("empty DateTime".to_owned());
        }

        let after_date = text.get(10..).unwrap_or("");
        if text.ends_with('Z') || text.ends_with('z') {
            let parsed = DateTime::parse_from_rfc3339(text)
                .map_err(|error| format!("invalid DateTime {value}: {error}"))?;
            return Ok(Self::from_utc(parsed.with_timezone(&Utc)));
        }
        if after_date.contains('+') || after_date.contains('-') {
            let parsed = DateTime::parse_from_rfc3339(text)
                .map_err(|error| format!("invalid DateTime {value}: {error}"))?;
            return Ok(Self {
                value: parsed,
                kind: DateTimeKind::Local,
            });
        }

        let naive = NaiveDateTime::parse_from_str(text, "%Y-%m-%dT%H:%M:%S%.f")
            .map_err(|error| format!("invalid DateTime {value}: {error}"))?;
        Ok(Self::from_unspecified(naive))
    }
}

impl Serialize for DotNetDateTime {
    fn serialize<S>(&self, serializer: S) -> Result<S::Ok, S::Error>
    where
        S: Serializer,
    {
        serializer.collect_str(self)
    }
}

impl<'de> Deserialize<'de> for DotNetDateTime {
    fn deserialize<D>(deserializer: D) -> Result<Self, D::Error>
    where
        D: Deserializer<'de>,
    {
        match Option::<String>::deserialize(deserializer)? {
            Some(text) => DotNetDateTime::from_str(&text).map_err(D::Error::custom),
            None => Ok(DotNetDateTime::min_value()),
        }
    }
}
