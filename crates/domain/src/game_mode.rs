use serde::{Deserialize, Deserializer, Serialize, Serializer};
use std::fmt;
use std::str::FromStr;

/// Game mode. Serialized as a number for compatibility with Newtonsoft's
/// default enum handling.
#[repr(u8)]
#[derive(Copy, Clone, Debug, Default, Eq, PartialEq, Hash)]
pub enum GameMode {
    #[default]
    Normal = 0,
    Chaos = 1,
}

impl GameMode {
    pub const fn as_u8(self) -> u8 {
        self as u8
    }

    pub const fn from_u8(value: u8) -> Option<Self> {
        match value {
            0 => Some(GameMode::Normal),
            1 => Some(GameMode::Chaos),
            _ => None,
        }
    }

    pub const fn as_str(self) -> &'static str {
        match self {
            GameMode::Normal => "Normal",
            GameMode::Chaos => "Chaos",
        }
    }
}

impl fmt::Display for GameMode {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.as_str())
    }
}

impl FromStr for GameMode {
    type Err = String;

    fn from_str(value: &str) -> Result<Self, Self::Err> {
        match value {
            "Normal" => Ok(GameMode::Normal),
            "Chaos" => Ok(GameMode::Chaos),
            other => Err(format!("unknown game mode: {other}")),
        }
    }
}

impl Serialize for GameMode {
    fn serialize<S>(&self, serializer: S) -> Result<S::Ok, S::Error>
    where
        S: Serializer,
    {
        serializer.serialize_u8(self.as_u8())
    }
}

impl<'de> Deserialize<'de> for GameMode {
    fn deserialize<D>(deserializer: D) -> Result<Self, D::Error>
    where
        D: Deserializer<'de>,
    {
        let value = u8::deserialize(deserializer)?;
        GameMode::from_u8(value)
            .ok_or_else(|| serde::de::Error::custom(format!("unknown game mode: {value}")))
    }
}
