use serde::{Deserialize, Deserializer, Serialize, Serializer};
use std::fmt;
use std::str::FromStr;

/// Lifecycle state of a game, matching the Node and Control `GameState` enum.
/// Serialized as a number for Newtonsoft.Json compatibility.
#[repr(u8)]
#[derive(Copy, Clone, Debug, Default, Eq, PartialEq, Hash)]
pub enum GameState {
    #[default]
    Joining = 0,
    Running = 1,
    Dead = 2,
}

impl GameState {
    pub const fn as_u8(self) -> u8 {
        self as u8
    }

    pub const fn from_u8(value: u8) -> Option<Self> {
        match value {
            0 => Some(GameState::Joining),
            1 => Some(GameState::Running),
            2 => Some(GameState::Dead),
            _ => None,
        }
    }

    pub const fn as_str(self) -> &'static str {
        match self {
            GameState::Joining => "Joining",
            GameState::Running => "Running",
            GameState::Dead => "Dead",
        }
    }
}

impl fmt::Display for GameState {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.as_str())
    }
}

impl FromStr for GameState {
    type Err = String;

    fn from_str(value: &str) -> Result<Self, Self::Err> {
        match value {
            "Joining" => Ok(GameState::Joining),
            "Running" => Ok(GameState::Running),
            "Dead" => Ok(GameState::Dead),
            other => Err(format!("unknown game state: {other}")),
        }
    }
}

impl Serialize for GameState {
    fn serialize<S>(&self, serializer: S) -> Result<S::Ok, S::Error>
    where
        S: Serializer,
    {
        serializer.serialize_u8(self.as_u8())
    }
}

impl<'de> Deserialize<'de> for GameState {
    fn deserialize<D>(deserializer: D) -> Result<Self, D::Error>
    where
        D: Deserializer<'de>,
    {
        let value = u8::deserialize(deserializer)?;
        GameState::from_u8(value)
            .ok_or_else(|| serde::de::Error::custom(format!("unknown game state: {value}")))
    }
}
