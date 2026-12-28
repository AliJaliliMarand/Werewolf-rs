use serde::{Deserialize, Deserializer, Serialize, Serializer};
use std::fmt;
use std::str::FromStr;

/// Team values from the Node project (`Werewolf Node/Models/IPlayer.cs`),
/// which is the superset of the stale Control/Website copies.
#[derive(Copy, Clone, Debug, Eq, PartialEq, Hash)]
pub enum Team {
    Village,
    Cult,
    Wolf,
    Tanner,
    Neutral,
    SerialKiller,
    Lovers,
    Arsonist,
    SKHunter,
    NoOne,
    Thief,
}

impl Team {
    pub const ALL: [Team; 11] = [
        Team::Village,
        Team::Cult,
        Team::Wolf,
        Team::Tanner,
        Team::Neutral,
        Team::SerialKiller,
        Team::Lovers,
        Team::Arsonist,
        Team::SKHunter,
        Team::NoOne,
        Team::Thief,
    ];

    pub const fn as_str(self) -> &'static str {
        match self {
            Team::Village => "Village",
            Team::Cult => "Cult",
            Team::Wolf => "Wolf",
            Team::Tanner => "Tanner",
            Team::Neutral => "Neutral",
            Team::SerialKiller => "SerialKiller",
            Team::Lovers => "Lovers",
            Team::Arsonist => "Arsonist",
            Team::SKHunter => "SKHunter",
            Team::NoOne => "NoOne",
            Team::Thief => "Thief",
        }
    }
}

impl fmt::Display for Team {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.as_str())
    }
}

impl FromStr for Team {
    type Err = String;

    fn from_str(value: &str) -> Result<Self, Self::Err> {
        match value {
            "Village" => Ok(Team::Village),
            "Cult" => Ok(Team::Cult),
            "Wolf" => Ok(Team::Wolf),
            "Tanner" => Ok(Team::Tanner),
            "Neutral" => Ok(Team::Neutral),
            "SerialKiller" => Ok(Team::SerialKiller),
            "Lovers" => Ok(Team::Lovers),
            "Arsonist" => Ok(Team::Arsonist),
            "SKHunter" => Ok(Team::SKHunter),
            "NoOne" => Ok(Team::NoOne),
            "Thief" => Ok(Team::Thief),
            other => Err(format!("unknown team: {other}")),
        }
    }
}

impl Serialize for Team {
    fn serialize<S>(&self, serializer: S) -> Result<S::Ok, S::Error>
    where
        S: Serializer,
    {
        serializer.serialize_str(self.as_str())
    }
}

impl<'de> Deserialize<'de> for Team {
    fn deserialize<D>(deserializer: D) -> Result<Self, D::Error>
    where
        D: Deserializer<'de>,
    {
        let value = String::deserialize(deserializer)?;
        value.parse().map_err(serde::de::Error::custom)
    }
}
