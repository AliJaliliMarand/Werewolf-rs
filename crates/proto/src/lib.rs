#[macro_use]
mod macros;

pub mod admin_protocol;
pub mod dotnet_serde;
pub mod frame;
pub mod game_info;
pub mod message;
pub mod node_protocol;
pub mod telegram_payload;

pub use admin_protocol::{
    GetGameInfo, GetNodeInfo, GetStatusInfo, NodeResponseInfo, StatusResponseInfo, StopNodeRequest,
};
pub use dotnet_serde::{DateTimeKind, DotNetDateTime, TimeSpan, deserialize_or_default};
pub use game_info::{GameInfo, GameListInfo};
pub use message::{MessageKind, j_type_from_json, j_type_from_value, message_kind_from_json};
pub use node_protocol::{
    CallbackInfo, ClientRegistrationInfo, ExtendTimeInfo, ForceStartInfo, GameEndInfo,
    GameKillInfo, GameStartInfo, JoinButtonRequestInfo, LoadLangInfo, NodeInfo, PlayerFleeInfo,
    PlayerJoinInfo, PlayerListRequestInfo, PlayerSmiteInfo, ReloadLangInfo, ReplyInfo,
    SkipVoteInfo, UpdateNodeInfo,
};

#[derive(Debug, thiserror::Error)]
pub enum ProtoError {
    #[error("JSON error: {0}")]
    Json(#[from] serde_json::Error),
}
