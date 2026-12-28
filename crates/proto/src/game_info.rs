use crate::dotnet_serde::deserialize_or_default;
use domain::{GameState, GameTime};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::collections::BTreeSet;

/// Game summary exchanged in `NodeInfo`, `GetGameInfo`, and admin responses.
///
/// The C# class has no `JType` property. `Players` is a dynamic anonymous
/// object list when present and `null` when omitted (as in `NodeInfo.Games`).
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default, rename_all = "PascalCase")]
pub struct GameInfo {
    pub users: BTreeSet<i64>,
    pub group_id: i64,
    #[serde(deserialize_with = "deserialize_or_default")]
    pub guid: String,
    #[serde(deserialize_with = "deserialize_or_default")]
    pub language: String,
    #[serde(deserialize_with = "deserialize_or_default")]
    pub chat_group: String,
    pub state: GameState,
    #[serde(deserialize_with = "deserialize_or_default")]
    pub node_id: String,
    pub players: Option<Vec<Value>>,
    pub player_count: i32,
    pub cycle: GameTime,
}

/// Game entry used by control/admin `NodeResponseInfo.Games`.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default, rename_all = "PascalCase")]
pub struct GameListInfo {
    pub group_id: i64,
    #[serde(deserialize_with = "deserialize_or_default")]
    pub group_name: String,
    pub num_players: i32,
    pub players_alive: i32,
    pub state: GameState,
}
