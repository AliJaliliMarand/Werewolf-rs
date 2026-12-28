use serde::{Deserialize, Deserializer, Serialize, Serializer};
use std::fmt;
use std::str::FromStr;

/// Question types from `Werewolf Node/Models/QuestionAsked.cs`.
///
/// Numeric IDs are embedded in callback data as `(int)QuestionType`, so their
/// order is part of the protocol.
#[repr(i32)]
#[derive(Copy, Clone, Debug, Eq, PartialEq, Hash)]
pub enum QuestionType {
    Lynch = 0,
    Kill = 1,
    Visit = 2,
    See = 3,
    Shoot = 4,
    Guard = 5,
    Detect = 6,
    Convert = 7,
    RoleModel = 8,
    Hunt = 9,
    HunterKill = 10,
    SerialKill = 11,
    Lover1 = 12,
    Lover2 = 13,
    Mayor = 14,
    SpreadSilver = 15,
    Kill2 = 16,
    Sandman = 17,
    Pacifist = 18,
    Thief = 19,
    Trouble = 20,
    Chemistry = 21,
    Freeze = 22,
    Douse = 23,
    ScatterRice = 24,
}

impl QuestionType {
    pub const ALL: [QuestionType; 25] = [
        QuestionType::Lynch,
        QuestionType::Kill,
        QuestionType::Visit,
        QuestionType::See,
        QuestionType::Shoot,
        QuestionType::Guard,
        QuestionType::Detect,
        QuestionType::Convert,
        QuestionType::RoleModel,
        QuestionType::Hunt,
        QuestionType::HunterKill,
        QuestionType::SerialKill,
        QuestionType::Lover1,
        QuestionType::Lover2,
        QuestionType::Mayor,
        QuestionType::SpreadSilver,
        QuestionType::Kill2,
        QuestionType::Sandman,
        QuestionType::Pacifist,
        QuestionType::Thief,
        QuestionType::Trouble,
        QuestionType::Chemistry,
        QuestionType::Freeze,
        QuestionType::Douse,
        QuestionType::ScatterRice,
    ];

    pub const fn id(self) -> i32 {
        self as i32
    }

    pub fn from_id(id: i32) -> Option<Self> {
        Self::ALL.into_iter().find(|qtype| qtype.id() == id)
    }

    pub const fn as_str(self) -> &'static str {
        match self {
            QuestionType::Lynch => "Lynch",
            QuestionType::Kill => "Kill",
            QuestionType::Visit => "Visit",
            QuestionType::See => "See",
            QuestionType::Shoot => "Shoot",
            QuestionType::Guard => "Guard",
            QuestionType::Detect => "Detect",
            QuestionType::Convert => "Convert",
            QuestionType::RoleModel => "RoleModel",
            QuestionType::Hunt => "Hunt",
            QuestionType::HunterKill => "HunterKill",
            QuestionType::SerialKill => "SerialKill",
            QuestionType::Lover1 => "Lover1",
            QuestionType::Lover2 => "Lover2",
            QuestionType::Mayor => "Mayor",
            QuestionType::SpreadSilver => "SpreadSilver",
            QuestionType::Kill2 => "Kill2",
            QuestionType::Sandman => "Sandman",
            QuestionType::Pacifist => "Pacifist",
            QuestionType::Thief => "Thief",
            QuestionType::Trouble => "Trouble",
            QuestionType::Chemistry => "Chemistry",
            QuestionType::Freeze => "Freeze",
            QuestionType::Douse => "Douse",
            QuestionType::ScatterRice => "ScatterRice",
        }
    }
}

impl fmt::Display for QuestionType {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.as_str())
    }
}

impl FromStr for QuestionType {
    type Err = String;

    fn from_str(value: &str) -> Result<Self, Self::Err> {
        Self::ALL
            .into_iter()
            .find(|qtype| qtype.as_str() == value)
            .ok_or_else(|| format!("unknown question type: {value}"))
    }
}

impl Serialize for QuestionType {
    fn serialize<S>(&self, serializer: S) -> Result<S::Ok, S::Error>
    where
        S: Serializer,
    {
        serializer.serialize_i32(self.id())
    }
}

impl<'de> Deserialize<'de> for QuestionType {
    fn deserialize<D>(deserializer: D) -> Result<Self, D::Error>
    where
        D: Deserializer<'de>,
    {
        let id = i32::deserialize(deserializer)?;
        QuestionType::from_id(id)
            .ok_or_else(|| serde::de::Error::custom(format!("unknown question type: {id}")))
    }
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct QuestionAsked {
    pub q_type: QuestionType,
    pub valid_answers: Vec<String>,
    pub message_id: i32,
}

impl QuestionAsked {
    pub fn new(q_type: QuestionType, valid_answers: Vec<String>, message_id: i32) -> Self {
        Self {
            q_type,
            valid_answers,
            message_id,
        }
    }
}
