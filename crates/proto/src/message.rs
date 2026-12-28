//! `JType` discriminator helpers matching the C# dynamic dispatch code.
//!
//! The original handlers deserialize an arbitrary JSON value, read `JType`,
//! and switch on its string value. Concrete message structs live in
//! [`crate::node_protocol`], [`crate::admin_protocol`], and
//! [`crate::game_info`].

use crate::ProtoError;
use serde_json::Value;
use std::fmt;
use std::str::FromStr;

#[derive(Copy, Clone, Debug, Eq, Hash, PartialEq)]
pub enum MessageKind {
    NodeInfo,
    ClientRegistrationInfo,
    PlayerJoinInfo,
    GameStartInfo,
    GameEndInfo,
    ForceStartInfo,
    ReplyInfo,
    PlayerListRequestInfo,
    PlayerFleeInfo,
    UpdateNodeInfo,
    LoadLangInfo,
    PlayerSmiteInfo,
    CallbackInfo,
    SkipVoteInfo,
    GameKillInfo,
    ExtendTimeInfo,
    JoinButtonRequestInfo,
    ReloadLangInfo,
    GetStatusInfo,
    StatusResponseInfo,
    GetNodeInfo,
    NodeResponseInfo,
    GetGameInfo,
    StopNodeRequest,
}

impl MessageKind {
    pub const ALL: [Self; 24] = [
        Self::NodeInfo,
        Self::ClientRegistrationInfo,
        Self::PlayerJoinInfo,
        Self::GameStartInfo,
        Self::GameEndInfo,
        Self::ForceStartInfo,
        Self::ReplyInfo,
        Self::PlayerListRequestInfo,
        Self::PlayerFleeInfo,
        Self::UpdateNodeInfo,
        Self::LoadLangInfo,
        Self::PlayerSmiteInfo,
        Self::CallbackInfo,
        Self::SkipVoteInfo,
        Self::GameKillInfo,
        Self::ExtendTimeInfo,
        Self::JoinButtonRequestInfo,
        Self::ReloadLangInfo,
        Self::GetStatusInfo,
        Self::StatusResponseInfo,
        Self::GetNodeInfo,
        Self::NodeResponseInfo,
        Self::GetGameInfo,
        Self::StopNodeRequest,
    ];

    pub const fn as_str(self) -> &'static str {
        match self {
            Self::NodeInfo => "NodeInfo",
            Self::ClientRegistrationInfo => "ClientRegistrationInfo",
            Self::PlayerJoinInfo => "PlayerJoinInfo",
            Self::GameStartInfo => "GameStartInfo",
            Self::GameEndInfo => "GameEndInfo",
            Self::ForceStartInfo => "ForceStartInfo",
            Self::ReplyInfo => "ReplyInfo",
            Self::PlayerListRequestInfo => "PlayerListRequestInfo",
            Self::PlayerFleeInfo => "PlayerFleeInfo",
            Self::UpdateNodeInfo => "UpdateNodeInfo",
            Self::LoadLangInfo => "LoadLangInfo",
            Self::PlayerSmiteInfo => "PlayerSmiteInfo",
            Self::CallbackInfo => "CallbackInfo",
            Self::SkipVoteInfo => "SkipVoteInfo",
            Self::GameKillInfo => "GameKillInfo",
            Self::ExtendTimeInfo => "ExtendTimeInfo",
            Self::JoinButtonRequestInfo => "JoinButtonRequestInfo",
            Self::ReloadLangInfo => "ReloadLangInfo",
            Self::GetStatusInfo => "GetStatusInfo",
            Self::StatusResponseInfo => "StatusResponseInfo",
            Self::GetNodeInfo => "GetNodeInfo",
            Self::NodeResponseInfo => "NodeResponseInfo",
            Self::GetGameInfo => "GetGameInfo",
            Self::StopNodeRequest => "StopNodeRequest",
        }
    }
}

impl fmt::Display for MessageKind {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.as_str())
    }
}

impl FromStr for MessageKind {
    type Err = String;

    fn from_str(value: &str) -> Result<Self, Self::Err> {
        Self::ALL
            .into_iter()
            .find(|kind| kind.as_str() == value)
            .ok_or_else(|| format!("unknown JType: {value}"))
    }
}

/// Reads `JType` from an already parsed JSON document.
///
/// Mirrors `dynamic m = JsonConvert.DeserializeObject(msg);
/// string t = m.JType?.ToString();`: non-objects and a missing/null `JType`
/// produce `None`; scalar values are stringified.
pub fn j_type_from_value(value: &Value) -> Option<String> {
    match value.get("JType")? {
        Value::String(text) => Some(text.clone()),
        Value::Number(number) => Some(number.to_string()),
        Value::Bool(boolean) => Some(boolean.to_string()),
        Value::Null | Value::Array(_) | Value::Object(_) => None,
    }
}

/// Parses JSON and returns its `JType` value, if any.
pub fn j_type_from_json(json: &str) -> Result<Option<String>, ProtoError> {
    let value: Value = serde_json::from_str(json)?;
    Ok(j_type_from_value(&value))
}

/// Parses JSON and maps a known `JType` to [`MessageKind`].
///
/// Unknown `JType` values return `Ok(None)`, matching the `default` branch of
/// the C# dispatch switches.
pub fn message_kind_from_json(json: &str) -> Result<Option<MessageKind>, ProtoError> {
    let value: Value = serde_json::from_str(json)?;
    Ok(j_type_from_value(&value).and_then(|name| MessageKind::from_str(&name).ok()))
}
