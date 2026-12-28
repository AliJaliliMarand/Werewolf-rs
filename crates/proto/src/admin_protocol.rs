use crate::dotnet_serde::{DotNetDateTime, TimeSpan};
use crate::game_info::GameListInfo;

protocol_message! {
    pub struct GetStatusInfo("GetStatusInfo") {
    }
}

protocol_message! {
    pub struct StatusResponseInfo("StatusResponseInfo") {
        pub bot_name: String,
        pub num_games: i32,
        pub num_players: i32,
        pub uptime: TimeSpan,
        pub nodes: Vec<NodeResponseInfo>,
        pub messages_proc_per_second: i64,
        pub messages_per_second_in: i64,
        pub messages_per_second_out: i64,
        pub status: String,
        pub max_games: i32,
        pub max_games_time: DotNetDateTime,
    }
}

protocol_message! {
    pub struct GetNodeInfo("GetNodeInfo") {
        pub client_id: String,
    }
}

protocol_message! {
    pub struct NodeResponseInfo("NodeResponseInfo") {
        pub client_id: String,
        pub current_games: i32,
        pub current_players: i32,
        pub uptime: TimeSpan,
        pub games: Vec<GameListInfo>,
        pub version: String,
        pub shutting_down: bool,
        pub messages_sent: i32,
    }
}

protocol_message! {
    pub struct GetGameInfo("GetGameInfo") {
        pub group_id: i64,
        pub client_id: String,
    }
}

protocol_message! {
    pub struct StopNodeRequest("StopNodeRequest") {
        pub client_id: String,
    }
}
