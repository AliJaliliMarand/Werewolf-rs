use crate::dotnet_serde::TimeSpan;
use crate::game_info::GameInfo;
use crate::telegram_payload::{TelegramCallbackQuery, TelegramChat, TelegramUpdate, TelegramUser};
use domain::GameMode;

protocol_message! {
    pub struct NodeInfo("NodeInfo") {
        pub client_id: String,
        pub current_games: i32,
        pub total_games: i32,
        pub current_players: i32,
        pub total_players: i32,
        pub thread_count: i32,
        pub duplicate_games_removed: i32,
        pub uptime: TimeSpan,
        pub games: Vec<GameInfo>,
        pub version: String,
        pub shutting_down: bool,
        pub messages_sent: i32,
    }
}

protocol_message! {
    pub struct ClientRegistrationInfo("ClientRegistrationInfo") {
        pub client_id: String,
        pub secret: String,
    }
}

protocol_message! {
    pub struct PlayerJoinInfo("PlayerJoinInfo") {
        pub user: TelegramUser,
        pub game_id: String,
    }
}

protocol_message! {
    pub struct GameStartInfo("GameStartInfo") {
        pub game_mode: GameMode,
        pub user: TelegramUser,
        pub chat: TelegramChat,
    }
}

protocol_message! {
    pub struct GameEndInfo("GameEndInfo") {
        pub group_id: i64,
        pub player_count: i32,
        pub client_id: String,
    }
}

protocol_message! {
    pub struct ForceStartInfo("ForceStartInfo") {
        pub group_id: i64,
    }
}

protocol_message! {
    pub struct ReplyInfo("ReplyInfo") {
        pub update: TelegramUpdate,
    }
}

protocol_message! {
    pub struct PlayerListRequestInfo("PlayerListRequestInfo") {
        pub group_id: i64,
    }
}

protocol_message! {
    pub struct PlayerFleeInfo("PlayerFleeInfo") {
        pub user: TelegramUser,
        pub group_id: i64,
    }
}

protocol_message! {
    pub struct UpdateNodeInfo("UpdateNodeInfo") {
        pub kill: bool = false,
    }
}

protocol_message! {
    pub struct LoadLangInfo("LoadLangInfo") {
        pub file_name: String,
        pub group_id: i64,
    }
}

protocol_message! {
    pub struct PlayerSmiteInfo("PlayerSmiteInfo") {
        pub user_id: i64,
        pub group_id: i64,
    }
}

protocol_message! {
    pub struct CallbackInfo("CallbackInfo") {
        pub query: TelegramCallbackQuery,
        pub game_id: String,
    }
}

protocol_message! {
    pub struct SkipVoteInfo("SkipVoteInfo") {
        pub group_id: i64,
    }
}

protocol_message! {
    pub struct GameKillInfo("GameKillInfo") {
        pub group_id: i64,
    }
}

protocol_message! {
    pub struct ExtendTimeInfo("ExtendTimeInfo") {
        pub group_id: i64,
        pub user: i64,
        pub admin: bool,
        pub seconds: i32,
    }
}

protocol_message! {
    pub struct JoinButtonRequestInfo("JoinButtonRequestInfo") {
        pub group_id: i64,
    }
}

protocol_message! {
    pub struct ReloadLangInfo("ReloadLangInfo") {
        pub lang_name: String,
    }
}
