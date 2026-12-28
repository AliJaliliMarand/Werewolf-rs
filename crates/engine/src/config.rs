use crate::rng::{GameRng, seed_from_game};
use domain::{ConfigGroup, GameMode, GroupConfig, Role, RoleSet};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::fmt;
use std::str::FromStr;

/// Game situations that can optionally play a GIF or sticker.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum MediaSituation {
    StartGame,
    StartChaos,
    WolvesEat,
    SerialKillerKill,
    Burn,
    WolvesSpotted,
    SerialKillerSpotted,
    BurningBar,
    WinWolves,
    WinVillage,
    WinTanner,
    WinCult,
    WinSerialKiller,
    WinArsonist,
    WinLovers,
    NoWinner,
}

impl MediaSituation {
    pub const ALL: [MediaSituation; 16] = [
        Self::StartGame,
        Self::StartChaos,
        Self::WolvesEat,
        Self::SerialKillerKill,
        Self::Burn,
        Self::WolvesSpotted,
        Self::SerialKillerSpotted,
        Self::BurningBar,
        Self::WinWolves,
        Self::WinVillage,
        Self::WinTanner,
        Self::WinCult,
        Self::WinSerialKiller,
        Self::WinArsonist,
        Self::WinLovers,
        Self::NoWinner,
    ];

    /// Stable identifier used in commands and callback data.
    pub const fn key(self) -> &'static str {
        match self {
            Self::StartGame => "start",
            Self::StartChaos => "chaos",
            Self::WolvesEat => "wolves",
            Self::SerialKillerKill => "sk",
            Self::Burn => "burn",
            Self::WolvesSpotted => "wolves_spotted",
            Self::SerialKillerSpotted => "sk_spotted",
            Self::BurningBar => "burning_bar",
            Self::WinWolves => "win_wolves",
            Self::WinVillage => "win_village",
            Self::WinTanner => "win_tanner",
            Self::WinCult => "win_cult",
            Self::WinSerialKiller => "win_sk",
            Self::WinArsonist => "win_arsonist",
            Self::WinLovers => "win_lovers",
            Self::NoWinner => "no_winner",
        }
    }

    /// Localization key for the human-readable situation label.
    pub const fn label_key(self) -> &'static str {
        match self {
            Self::StartGame => "MediaStartGame",
            Self::StartChaos => "MediaStartChaos",
            Self::WolvesEat => "MediaWolvesEat",
            Self::SerialKillerKill => "MediaSerialKillerKill",
            Self::Burn => "MediaBurn",
            Self::WolvesSpotted => "MediaWolvesSpotted",
            Self::SerialKillerSpotted => "MediaSerialKillerSpotted",
            Self::BurningBar => "MediaBurningBar",
            Self::WinWolves => "MediaWinWolves",
            Self::WinVillage => "MediaWinVillage",
            Self::WinTanner => "MediaWinTanner",
            Self::WinCult => "MediaWinCult",
            Self::WinSerialKiller => "MediaWinSerialKiller",
            Self::WinArsonist => "MediaWinArsonist",
            Self::WinLovers => "MediaWinLovers",
            Self::NoWinner => "MediaNoWinner",
        }
    }

    pub fn from_key(value: &str) -> Option<Self> {
        let normalized = value.trim().to_ascii_lowercase().replace('-', "_");
        let canonical = match normalized.as_str() {
            "start" | "startgame" | "start_game" => "start",
            "chaos" | "startchaos" | "start_chaos" => "chaos",
            "wolves" | "wolves_eat" | "wolveseaty" | "wolves_eat_you" => "wolves",
            "sk" | "serial_killer" | "sk_killed" | "serial_killer_kill" => "sk",
            "burn" | "arsonist_burn" => "burn",
            "wolves_spotted" | "wolves_spotted_you" => "wolves_spotted",
            "sk_spotted" | "serial_killer_spotted" => "sk_spotted",
            "burning_bar" | "villager_burning_bar" => "burning_bar",
            "win_wolves" | "wolves_win" | "wolf_wins" => "win_wolves",
            "win_village" | "village_wins" => "win_village",
            "win_tanner" | "tanner_wins" => "win_tanner",
            "win_cult" | "cult_wins" => "win_cult",
            "win_sk" | "win_serial_killer" | "serial_killer_wins" => "win_sk",
            "win_arsonist" | "arsonist_wins" => "win_arsonist",
            "win_lovers" | "lovers_win" => "win_lovers",
            "no_winner" | "nowinner" => "no_winner",
            _ => normalized.as_str(),
        };
        Self::ALL
            .into_iter()
            .find(|situation| situation.key() == canonical)
    }
}

/// Telegram media type stored for a situation.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum MediaKind {
    Animation,
    Sticker,
}

impl MediaKind {
    pub const fn label_key(self) -> &'static str {
        match self {
            Self::Animation => "MediaKindGif",
            Self::Sticker => "MediaKindSticker",
        }
    }
}

/// Telegram `file_id` plus the API method needed to send it again.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct MediaAttachment {
    pub file_id: String,
    pub kind: MediaKind,
}

/// Per-group media overrides, keyed by game situation.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct MediaSettings {
    #[serde(default)]
    pub entries: BTreeMap<MediaSituation, MediaAttachment>,
}

impl MediaSettings {
    pub fn get(&self, situation: MediaSituation) -> Option<&MediaAttachment> {
        self.entries.get(&situation)
    }

    pub fn set(&mut self, situation: MediaSituation, attachment: MediaAttachment) {
        self.entries.insert(situation, attachment);
    }

    pub fn remove(&mut self, situation: MediaSituation) -> Option<MediaAttachment> {
        self.entries.remove(&situation)
    }

    pub fn is_empty(&self) -> bool {
        self.entries.is_empty()
    }
}

/// The group's configured game mode. `Player` lets `/startgame` use normal
/// mode while `/startchaos` still starts a chaos game.
#[derive(Copy, Clone, Debug, Default, Serialize, Deserialize, PartialEq, Eq)]
pub enum GroupMode {
    Normal,
    Chaos,
    #[default]
    Player,
}

impl GroupMode {
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Normal => "Normal",
            Self::Chaos => "Chaos",
            Self::Player => "Player",
        }
    }

    pub const fn label_key(self) -> &'static str {
        match self {
            Self::Normal => "NormalOnly",
            Self::Chaos => "ChaosOnly",
            Self::Player => "PlayerChoice",
        }
    }
}

impl fmt::Display for GroupMode {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.as_str())
    }
}

impl FromStr for GroupMode {
    type Err = String;

    fn from_str(value: &str) -> Result<Self, Self::Err> {
        match value.to_ascii_lowercase().as_str() {
            "normal" => Ok(Self::Normal),
            "chaos" => Ok(Self::Chaos),
            "player" => Ok(Self::Player),
            other => Err(format!("unknown group mode: {other}")),
        }
    }
}

/// How roles are shown in the end-of-game summary.
#[derive(Copy, Clone, Debug, Default, Serialize, Deserialize, PartialEq, Eq)]
pub enum ShowRolesEnd {
    None,
    Living,
    #[default]
    All,
}

impl ShowRolesEnd {
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::None => "None",
            Self::Living => "Living",
            Self::All => "All",
        }
    }

    pub const fn label_key(self) -> &'static str {
        match self {
            Self::None => "ShowNone",
            Self::Living => "ShowLiving",
            Self::All => "ShowAll",
        }
    }
}

impl fmt::Display for ShowRolesEnd {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.as_str())
    }
}

impl FromStr for ShowRolesEnd {
    type Err = String;

    fn from_str(value: &str) -> Result<Self, Self::Err> {
        match value.to_ascii_lowercase().as_str() {
            "none" => Ok(Self::None),
            "living" => Ok(Self::Living),
            "all" => Ok(Self::All),
            other => Err(format!("unknown end-roles setting: {other}")),
        }
    }
}

/// Per-game configuration snapshot. All fields are serializable so a Durable
/// Object can persist the state verbatim.
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
pub struct GameConfig {
    pub min_players: usize,
    pub max_players: usize,
    pub join_seconds: i64,
    pub max_join_seconds: i64,
    pub max_extend_seconds: i64,
    pub day_seconds: i64,
    pub night_seconds: i64,
    pub lynch_seconds: i64,
    /// Disabled-role bits passed to `balance::balance` (`VALID` bit set).
    pub role_flags: i64,
    /// `domain::GroupConfig` bits.
    pub group_config: u64,
    pub shuffle_player_list: bool,
    #[serde(default)]
    pub group_mode: GroupMode,
    #[serde(default)]
    pub show_roles_end: ShowRolesEnd,
    #[serde(default = "default_language")]
    pub language: String,
    /// Optional GIF/sticker overrides per game situation.
    #[serde(default)]
    pub media: MediaSettings,
}

impl GameConfig {
    pub fn defaults() -> Self {
        let group = GroupConfig::defaults();
        Self::from_group(group)
    }

    pub fn from_group(group: GroupConfig) -> Self {
        Self {
            min_players: 5,
            max_players: 35,
            join_seconds: 180,
            max_join_seconds: 360,
            max_extend_seconds: 60,
            day_seconds: 60,
            night_seconds: 90,
            lynch_seconds: 90,
            role_flags: default_role_flags(group).to_db(),
            group_config: group.bits(),
            shuffle_player_list: group.contains(GroupConfig::SHUFFLE_PLAYER_LIST),
            group_mode: GroupMode::Player,
            show_roles_end: ShowRolesEnd::All,
            language: default_language(),
            media: MediaSettings::default(),
        }
    }

    pub fn role_set(&self) -> RoleSet {
        RoleSet::from_db(self.role_flags)
    }

    pub fn group(&self) -> GroupConfig {
        GroupConfig::from_bits(self.group_config)
    }

    pub fn with_disabled_roles(mut self, roles: &[Role]) -> Self {
        let mut set = RoleSet::EMPTY.with_valid_flag();
        for role in roles {
            set.insert(*role);
        }
        self.role_flags = set.to_db();
        self
    }

    pub fn with_min_players(mut self, min_players: usize) -> Self {
        self.min_players = min_players;
        self
    }

    pub fn with_max_players(mut self, max_players: usize) -> Self {
        self.max_players = max_players;
        self
    }

    pub fn with_timers(
        mut self,
        join_seconds: i64,
        day_seconds: i64,
        night_seconds: i64,
        lynch_seconds: i64,
    ) -> Self {
        self.join_seconds = join_seconds;
        self.max_join_seconds = join_seconds.max(self.max_join_seconds);
        self.day_seconds = day_seconds;
        self.night_seconds = night_seconds;
        self.lynch_seconds = lynch_seconds;
        self
    }

    pub fn allow_flee(&self) -> bool {
        self.group().contains(GroupConfig::ALLOW_FLEE)
    }

    pub fn show_roles_death(&self) -> bool {
        self.group().contains(GroupConfig::SHOW_ROLES_DEATH)
    }

    pub fn allow_extend(&self) -> bool {
        self.group().contains(GroupConfig::ALLOW_EXTEND)
    }

    pub fn burning_overkill(&self) -> bool {
        self.group().contains(GroupConfig::BURNING_OVERKILL)
    }
}

impl Default for GameConfig {
    fn default() -> Self {
        Self::defaults()
    }
}

/// Roles disabled by the default group settings.
pub fn default_role_flags(group: GroupConfig) -> RoleSet {
    let mut set = RoleSet::EMPTY.with_valid_flag();
    if !group.contains(GroupConfig::ALLOW_TANNER) {
        set.insert(Role::Tanner);
    }
    if !group.contains(GroupConfig::ALLOW_FOOL) {
        set.insert(Role::Fool);
    }
    if !group.contains(GroupConfig::ALLOW_CULT) {
        set.insert(Role::Cultist);
        set.insert(Role::CultistHunter);
    }
    if !group.contains(GroupConfig::ALLOW_THIEF) {
        set.insert(Role::Thief);
    }
    if !group.contains(GroupConfig::ALLOW_ARSONIST) {
        set.insert(Role::Arsonist);
    }
    set
}

fn default_group_flags() -> u64 {
    GroupConfig::defaults().bits()
}

const fn default_max_players() -> usize {
    35
}

const fn default_max_extend_seconds() -> i64 {
    60
}

const fn default_day_seconds() -> i64 {
    60
}

const fn default_night_seconds() -> i64 {
    90
}

const fn default_lynch_seconds() -> i64 {
    90
}

fn default_language() -> String {
    "English".to_owned()
}

fn default_role_flags_value() -> i64 {
    default_role_flags(GroupConfig::defaults()).to_db()
}

/// Persistent per-chat settings configured through `/config`. These settings
/// are copied into [`GameConfig`] when the next game starts; an in-progress
/// game keeps the snapshot it started with.
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
pub struct GroupSettings {
    #[serde(default = "default_group_flags")]
    pub flags: u64,
    #[serde(default = "default_max_players")]
    pub max_players: usize,
    #[serde(default = "default_max_extend_seconds")]
    pub max_extend_seconds: i64,
    #[serde(default = "default_day_seconds")]
    pub day_seconds: i64,
    #[serde(default = "default_night_seconds")]
    pub night_seconds: i64,
    #[serde(default = "default_lynch_seconds")]
    pub lynch_seconds: i64,
    #[serde(default = "default_role_flags_value")]
    pub role_flags: i64,
    #[serde(default)]
    pub group_mode: GroupMode,
    #[serde(default)]
    pub show_roles_end: ShowRolesEnd,
    #[serde(default = "default_language")]
    pub language: String,
    /// Optional GIF/sticker overrides per game situation.
    #[serde(default)]
    pub media: MediaSettings,
}

impl Default for GroupSettings {
    fn default() -> Self {
        Self {
            flags: default_group_flags(),
            max_players: default_max_players(),
            max_extend_seconds: default_max_extend_seconds(),
            day_seconds: default_day_seconds(),
            night_seconds: default_night_seconds(),
            lynch_seconds: default_lynch_seconds(),
            role_flags: default_role_flags_value(),
            group_mode: GroupMode::Player,
            show_roles_end: ShowRolesEnd::All,
            language: default_language(),
            media: MediaSettings::default(),
        }
    }
}

impl GroupSettings {
    pub fn group(&self) -> GroupConfig {
        GroupConfig::from_bits(self.flags)
    }

    pub fn role_set(&self) -> RoleSet {
        RoleSet::from_db(self.role_flags)
    }

    pub fn set_flag(&mut self, flag: GroupConfig, value: bool) {
        let mut group = self.group();
        if value {
            group.insert(flag);
        } else {
            group.remove(flag);
        }
        self.flags = group.bits();
        self.sync_roles_for_flag(flag, value);
    }

    pub fn toggle_role(&mut self, role: Role) {
        let mut set = self.role_set();
        set.toggle(role);
        // Wolf, Villager and Spumpkin can never be disabled.
        set.remove(Role::Wolf);
        set.remove(Role::Villager);
        set.remove(Role::Spumpkin);
        // Match C#: role changes require pressing Validate before they apply.
        set = set.without_valid_flag();
        self.role_flags = set.to_db();
        self.sync_flags_from_roles();
    }

    pub fn enable_all_roles(&mut self) {
        self.role_flags = RoleSet::VALID.to_db();
        self.sync_flags_from_roles();
    }

    pub fn disable_all_roles(&mut self) {
        let mut set = RoleSet::EMPTY;
        for role in Role::ALL {
            if role.info().can_be_disabled {
                set.insert(role);
            }
        }
        self.role_flags = set.to_db();
        self.sync_flags_from_roles();
    }

    /// Validate the current disabled-role set for every supported lobby size.
    /// Sets or clears the `VALID` bit and returns whether the set is usable.
    pub fn validate_roles(&mut self, now: i64) -> bool {
        let mut set = self.role_set().without_valid_flag();
        for role in [Role::Wolf, Role::Villager, Role::Spumpkin] {
            set.remove(role);
        }
        let mut rng = GameRng::new((now as u64) ^ 0x9e37_79b9_7f4a_7c15);
        let timestamp = chrono::DateTime::from_timestamp(now, 0).unwrap_or_else(chrono::Utc::now);
        let max_players = self.max_players.clamp(5, 35);
        let mut valid = true;
        for player_count in 5..=max_players {
            if balance::balance(set, player_count, false, true, true, &mut rng, timestamp).is_err()
            {
                valid = false;
                break;
            }
        }
        if valid {
            set = set.with_valid_flag();
        }
        self.role_flags = set.to_db();
        valid
    }

    pub fn to_game_config(&self) -> GameConfig {
        let group = self.group();
        GameConfig {
            min_players: 5,
            max_players: self.max_players,
            join_seconds: 180,
            max_join_seconds: 360,
            max_extend_seconds: self.max_extend_seconds,
            day_seconds: self.day_seconds,
            night_seconds: self.night_seconds,
            lynch_seconds: self.lynch_seconds,
            role_flags: self.role_flags,
            group_config: self.flags,
            shuffle_player_list: group.contains(GroupConfig::SHUFFLE_PLAYER_LIST),
            group_mode: self.group_mode,
            show_roles_end: self.show_roles_end,
            language: self.language.clone(),
            media: self.media.clone(),
        }
    }

    /// Snapshot the settings into a new game. When the group has `RandomMode`
    /// enabled, the mode and a handful of mechanics are randomized per game
    /// without mutating the saved group settings (matching the Node's
    /// per-game randomization).
    pub fn start_config(
        &self,
        requested_mode: GameMode,
        chat_id: i64,
        now: i64,
    ) -> (GameMode, GameConfig) {
        let group = self.group();
        if !group.contains(GroupConfig::RANDOM_MODE) {
            let mode = match self.group_mode {
                GroupMode::Normal => GameMode::Normal,
                GroupMode::Chaos => GameMode::Chaos,
                GroupMode::Player => requested_mode,
            };
            return (mode, self.to_game_config());
        }

        let mut rng = GameRng::new(seed_from_game("random-mode", chat_id, now));
        let mode = if rng.chance(50) {
            GameMode::Chaos
        } else {
            GameMode::Normal
        };

        let mut flags = group;
        let mut set_flag = |flag: GroupConfig, enabled: bool| {
            if enabled {
                flags.insert(flag);
            } else {
                flags.remove(flag);
            }
        };
        set_flag(GroupConfig::THIEF_FULL, rng.chance(50));
        set_flag(GroupConfig::ENABLE_SECRET_LYNCH, rng.chance(50));
        set_flag(GroupConfig::SHOW_ROLES_DEATH, rng.chance(50));
        set_flag(GroupConfig::SECRET_LYNCH_SHOW_VOTES, rng.chance(50));
        set_flag(GroupConfig::SECRET_LYNCH_SHOW_VOTERS, rng.chance(50));
        set_flag(GroupConfig::BURNING_OVERKILL, rng.chance(1));

        let allow_arsonist = rng.chance(50);
        set_flag(GroupConfig::ALLOW_ARSONIST, allow_arsonist);
        let mut roles = self.role_set();
        if allow_arsonist {
            roles.remove(Role::Arsonist);
        } else {
            roles.insert(Role::Arsonist);
        }

        let show_roles_end = match rng.next_usize(3) {
            0 => ShowRolesEnd::None,
            1 => ShowRolesEnd::Living,
            _ => ShowRolesEnd::All,
        };

        let mut config = self.to_game_config();
        config.group_config = flags.bits();
        config.role_flags = roles.to_db();
        config.shuffle_player_list = flags.contains(GroupConfig::SHUFFLE_PLAYER_LIST);
        config.show_roles_end = show_roles_end;
        config.group_mode = if mode == GameMode::Chaos {
            GroupMode::Chaos
        } else {
            GroupMode::Normal
        };
        (mode, config)
    }

    fn sync_roles_for_flag(&mut self, flag: GroupConfig, enabled: bool) {
        let mut set = self.role_set();
        let set_role = |set: &mut RoleSet, role: Role, enabled: bool| {
            if enabled {
                set.remove(role);
            } else {
                set.insert(role);
            }
        };
        match flag {
            GroupConfig::ALLOW_TANNER => set_role(&mut set, Role::Tanner, enabled),
            GroupConfig::ALLOW_FOOL => set_role(&mut set, Role::Fool, enabled),
            GroupConfig::ALLOW_CULT => {
                set_role(&mut set, Role::Cultist, enabled);
                set_role(&mut set, Role::CultistHunter, enabled);
            }
            GroupConfig::ALLOW_THIEF => set_role(&mut set, Role::Thief, enabled),
            GroupConfig::ALLOW_ARSONIST => set_role(&mut set, Role::Arsonist, enabled),
            _ => return,
        }
        self.role_flags = set.to_db();
    }

    fn sync_flags_from_roles(&mut self) {
        let set = self.role_set();
        let mut group = self.group();
        let sync = |group: &mut GroupConfig, flag: GroupConfig, enabled: bool| {
            if enabled {
                group.insert(flag);
            } else {
                group.remove(flag);
            }
        };
        sync(
            &mut group,
            GroupConfig::ALLOW_TANNER,
            !set.contains(Role::Tanner),
        );
        sync(
            &mut group,
            GroupConfig::ALLOW_FOOL,
            !set.contains(Role::Fool),
        );
        sync(
            &mut group,
            GroupConfig::ALLOW_CULT,
            !set.contains(Role::Cultist) || !set.contains(Role::CultistHunter),
        );
        sync(
            &mut group,
            GroupConfig::ALLOW_THIEF,
            !set.contains(Role::Thief),
        );
        sync(
            &mut group,
            GroupConfig::ALLOW_ARSONIST,
            !set.contains(Role::Arsonist),
        );
        self.flags = group.bits();
    }
}

/// Parsed `/config` callback data. The group chat id is embedded in the
/// callback data because the menu is edited in the admin's private chat while
/// the settings themselves belong to the group.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ConfigCallback {
    Done {
        chat_id: Option<i64>,
    },
    /// The `dummmy` button shown once role configuration is already valid.
    Dummy,
    Group {
        chat_id: i64,
        group: ConfigGroup,
        back: bool,
    },
    LanguageBase {
        chat_id: i64,
        base_index: usize,
    },
    LanguageFile {
        chat_id: i64,
        language_index: usize,
    },
    Action {
        chat_id: i64,
        command: String,
        choice: Option<String>,
    },
}

impl ConfigCallback {
    pub const fn chat_id(&self) -> Option<i64> {
        match self {
            Self::Done { chat_id } => *chat_id,
            Self::Dummy => None,
            Self::Group { chat_id, .. }
            | Self::LanguageBase { chat_id, .. }
            | Self::LanguageFile { chat_id, .. }
            | Self::Action { chat_id, .. } => Some(*chat_id),
        }
    }
}

const HARDCODED_CONFIG_OPTIONS: [&str; 9] = [
    "lang",
    "maxplayer",
    "mode",
    "endroles",
    "daytimer",
    "nighttimer",
    "lynchtimer",
    "maxextend",
    "mediainfo",
];

const HARDCODED_CONFIG_SETTERS: [&str; 10] = [
    "setmaxplayer",
    "setmode",
    "setendroles",
    "setday",
    "setnight",
    "setlynch",
    "setmaxextend",
    "togglerole",
    "validateroles",
    "cleargif",
];

fn is_config_command(command: &str) -> bool {
    if HARDCODED_CONFIG_OPTIONS.contains(&command) || HARDCODED_CONFIG_SETTERS.contains(&command) {
        return true;
    }
    if GroupConfig::by_short_name(command).is_some_and(|spec| spec.editable) {
        return true;
    }
    command
        .strip_prefix("set")
        .and_then(GroupConfig::by_short_name)
        .is_some_and(|spec| spec.editable)
}

/// Parse callback data produced by the `/config` menus.
pub fn parse_config_callback(data: &str) -> Option<ConfigCallback> {
    let parts: Vec<&str> = data.split('|').collect();
    let command = *parts.first()?;
    if command.is_empty() || command.eq_ignore_ascii_case("join") || command == "vote" {
        return None;
    }
    if command.eq_ignore_ascii_case("done") {
        return match parts.len() {
            1 => Some(ConfigCallback::Done { chat_id: None }),
            2 => Some(ConfigCallback::Done {
                chat_id: Some(parts[1].parse().ok()?),
            }),
            _ => None,
        };
    }
    if command.eq_ignore_ascii_case("dummmy") {
        return (parts.len() == 1).then_some(ConfigCallback::Dummy);
    }
    if command.eq_ignore_ascii_case("setlang") {
        if parts.len() != 4 {
            return None;
        }
        let chat_id: i64 = parts[1].parse().ok()?;
        let index: usize = parts[3].parse().ok()?;
        return match parts[2].to_ascii_lowercase().as_str() {
            "base" => Some(ConfigCallback::LanguageBase {
                chat_id,
                base_index: index,
            }),
            "file" => Some(ConfigCallback::LanguageFile {
                chat_id,
                language_index: index,
            }),
            _ => None,
        };
    }
    if let Some(group) = parse_config_group(command) {
        if parts.len() != 2 && parts.len() != 3 {
            return None;
        }
        let chat_id = parts[1].parse().ok()?;
        let back = match parts.get(2) {
            None => false,
            Some(choice) if choice.eq_ignore_ascii_case("back") => true,
            Some(_) => return None,
        };
        return Some(ConfigCallback::Group {
            chat_id,
            group,
            back,
        });
    }
    if parts.len() != 2 && parts.len() != 3 {
        return None;
    }
    let lower = command.to_ascii_lowercase();
    if !is_config_command(&lower) {
        return None;
    }
    let chat_id: i64 = parts[1].parse().ok()?;
    let choice = parts
        .get(2)
        .filter(|value| !value.is_empty())
        .map(|value| (*value).to_owned());
    Some(ConfigCallback::Action {
        chat_id,
        command: lower,
        choice,
    })
}

fn parse_config_group(value: &str) -> Option<ConfigGroup> {
    match value.to_ascii_lowercase().as_str() {
        "timers" => Some(ConfigGroup::Timers),
        "roleconfig" => Some(ConfigGroup::RoleConfig),
        "mechanics" => Some(ConfigGroup::Mechanics),
        "groupsettings" => Some(ConfigGroup::GroupSettings),
        "media" => Some(ConfigGroup::Media),
        _ => None,
    }
}
