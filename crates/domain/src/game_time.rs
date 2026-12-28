use serde::{Deserialize, Deserializer, Serialize, Serializer};
use std::fmt;
use std::str::FromStr;

/// Phase of a running game, matching `Werewolf.GameTime` and Control's copy.
/// Serialized as a number for Newtonsoft.Json compatibility.
#[repr(u8)]
#[derive(Copy, Clone, Debug, Default, Eq, PartialEq, Hash)]
pub enum GameTime {
    #[default]
    Day = 0,
    Lynch = 1,
    Night = 2,
}

impl GameTime {
    pub const fn as_u8(self) -> u8 {
        self as u8
    }

    pub const fn from_u8(value: u8) -> Option<Self> {
        match value {
            0 => Some(GameTime::Day),
            1 => Some(GameTime::Lynch),
            2 => Some(GameTime::Night),
            _ => None,
        }
    }

    pub const fn as_str(self) -> &'static str {
        match self {
            GameTime::Day => "Day",
            GameTime::Lynch => "Lynch",
            GameTime::Night => "Night",
        }
    }
}

impl fmt::Display for GameTime {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.as_str())
    }
}

impl FromStr for GameTime {
    type Err = String;

    fn from_str(value: &str) -> Result<Self, Self::Err> {
        match value {
            "Day" => Ok(GameTime::Day),
            "Lynch" => Ok(GameTime::Lynch),
            "Night" => Ok(GameTime::Night),
            other => Err(format!("unknown game time: {other}")),
        }
    }
}

impl Serialize for GameTime {
    fn serialize<S>(&self, serializer: S) -> Result<S::Ok, S::Error>
    where
        S: Serializer,
    {
        serializer.serialize_u8(self.as_u8())
    }
}

impl<'de> Deserialize<'de> for GameTime {
    fn deserialize<D>(deserializer: D) -> Result<Self, D::Error>
    where
        D: Deserializer<'de>,
    {
        let value = u8::deserialize(deserializer)?;
        GameTime::from_u8(value)
            .ok_or_else(|| serde::de::Error::custom(format!("unknown game time: {value}")))
    }
}
