use std::fmt;
use std::str::FromStr;

/// Group configuration flags from `Database/GroupConfig.cs`.
///
/// Values are persisted in `Group.Flags` (`bigint`), so bit values must stay
/// identical to the C# enum.
#[derive(Copy, Clone, Debug, Default, Eq, PartialEq, Hash)]
pub struct GroupConfig(u64);

#[derive(Copy, Clone, Debug, Eq, PartialEq)]
pub enum SettingQuestion {
    AllowDisallow,
    YesNo,
    ShowHide,
}

#[derive(Copy, Clone, Debug, Eq, PartialEq)]
pub enum ConfigGroup {
    Timers,
    RoleConfig,
    Mechanics,
    GroupSettings,
    Media,
}

#[derive(Copy, Clone, Debug, Eq, PartialEq)]
pub struct QuestionSpec {
    pub short_name: &'static str,
    pub setting_question: SettingQuestion,
}

#[derive(Copy, Clone, Debug, Eq, PartialEq)]
pub struct GroupConfigSpec {
    pub flag: GroupConfig,
    pub enum_name: &'static str,
    pub editable: bool,
    pub question: Option<QuestionSpec>,
    pub default: bool,
    pub config_group: Option<ConfigGroup>,
}

const fn spec(
    flag: GroupConfig,
    enum_name: &'static str,
    editable: bool,
    short_name: &'static str,
    setting_question: SettingQuestion,
    default: bool,
    config_group: ConfigGroup,
) -> GroupConfigSpec {
    GroupConfigSpec {
        flag,
        enum_name,
        editable,
        question: Some(QuestionSpec {
            short_name,
            setting_question,
        }),
        default,
        config_group: Some(config_group),
    }
}

impl GroupConfig {
    pub const NONE: Self = Self(0);
    pub const ALLOW_TANNER: Self = Self(1);
    pub const ALLOW_FOOL: Self = Self(2);
    pub const ALLOW_CULT: Self = Self(4);
    pub const ENABLE_SECRET_LYNCH: Self = Self(8);
    pub const RANDOM_MODE: Self = Self(16);
    pub const ALLOW_EXTEND: Self = Self(32);
    pub const SHOW_ROLES_DEATH: Self = Self(64);
    pub const ALLOW_FLEE: Self = Self(128);
    pub const SHOW_IDS: Self = Self(256);
    pub const ALLOW_NSFW: Self = Self(512);
    pub const ALLOW_THIEF: Self = Self(1024);
    pub const THIEF_FULL: Self = Self(2048);
    pub const SECRET_LYNCH_SHOW_VOTES: Self = Self(4096);
    pub const SECRET_LYNCH_SHOW_VOTERS: Self = Self(8192);
    pub const RANDOM_LANG_VARIANT: Self = Self(16384);
    pub const SHUFFLE_PLAYER_LIST: Self = Self(32768);
    pub const ALLOW_ARSONIST: Self = Self(65536);
    pub const BURNING_OVERKILL: Self = Self(131072);
    pub const UPDATE: Self = Self(4611686018427387904);

    pub const ALL_FLAGS: [GroupConfig; 19] = [
        Self::ALLOW_TANNER,
        Self::ALLOW_FOOL,
        Self::ALLOW_CULT,
        Self::ENABLE_SECRET_LYNCH,
        Self::RANDOM_MODE,
        Self::ALLOW_EXTEND,
        Self::SHOW_ROLES_DEATH,
        Self::ALLOW_FLEE,
        Self::SHOW_IDS,
        Self::ALLOW_NSFW,
        Self::ALLOW_THIEF,
        Self::THIEF_FULL,
        Self::SECRET_LYNCH_SHOW_VOTES,
        Self::SECRET_LYNCH_SHOW_VOTERS,
        Self::RANDOM_LANG_VARIANT,
        Self::SHUFFLE_PLAYER_LIST,
        Self::ALLOW_ARSONIST,
        Self::BURNING_OVERKILL,
        Self::UPDATE,
    ];

    pub const SPECS: [GroupConfigSpec; 19] = [
        spec(
            Self::ALLOW_TANNER,
            "AllowTanner",
            true,
            "tanner",
            SettingQuestion::AllowDisallow,
            true,
            ConfigGroup::RoleConfig,
        ),
        spec(
            Self::ALLOW_FOOL,
            "AllowFool",
            true,
            "fool",
            SettingQuestion::AllowDisallow,
            true,
            ConfigGroup::RoleConfig,
        ),
        spec(
            Self::ALLOW_CULT,
            "AllowCult",
            true,
            "cult",
            SettingQuestion::AllowDisallow,
            true,
            ConfigGroup::RoleConfig,
        ),
        spec(
            Self::ENABLE_SECRET_LYNCH,
            "EnableSecretLynch",
            true,
            "secretlynch",
            SettingQuestion::YesNo,
            false,
            ConfigGroup::Mechanics,
        ),
        spec(
            Self::RANDOM_MODE,
            "RandomMode",
            true,
            "randommode",
            SettingQuestion::YesNo,
            false,
            ConfigGroup::Mechanics,
        ),
        spec(
            Self::ALLOW_EXTEND,
            "AllowExtend",
            true,
            "extend",
            SettingQuestion::AllowDisallow,
            false,
            ConfigGroup::GroupSettings,
        ),
        spec(
            Self::SHOW_ROLES_DEATH,
            "ShowRolesDeath",
            true,
            "roles",
            SettingQuestion::ShowHide,
            true,
            ConfigGroup::Mechanics,
        ),
        spec(
            Self::ALLOW_FLEE,
            "AllowFlee",
            true,
            "flee",
            SettingQuestion::AllowDisallow,
            true,
            ConfigGroup::GroupSettings,
        ),
        spec(
            Self::SHOW_IDS,
            "ShowIDs",
            true,
            "showid",
            SettingQuestion::ShowHide,
            false,
            ConfigGroup::GroupSettings,
        ),
        spec(
            Self::ALLOW_NSFW,
            "AllowNSFW",
            true,
            "allownsfw",
            SettingQuestion::AllowDisallow,
            false,
            ConfigGroup::GroupSettings,
        ),
        spec(
            Self::ALLOW_THIEF,
            "AllowThief",
            true,
            "allowthief",
            SettingQuestion::AllowDisallow,
            true,
            ConfigGroup::RoleConfig,
        ),
        spec(
            Self::THIEF_FULL,
            "ThiefFull",
            true,
            "thieffull",
            SettingQuestion::YesNo,
            false,
            ConfigGroup::Mechanics,
        ),
        spec(
            Self::SECRET_LYNCH_SHOW_VOTES,
            "SecretLynchShowVotes",
            true,
            "secretlynchshowvotes",
            SettingQuestion::ShowHide,
            false,
            ConfigGroup::Mechanics,
        ),
        spec(
            Self::SECRET_LYNCH_SHOW_VOTERS,
            "SecretLynchShowVoters",
            true,
            "secretlynchshowvoters",
            SettingQuestion::ShowHide,
            false,
            ConfigGroup::Mechanics,
        ),
        GroupConfigSpec {
            flag: Self::RANDOM_LANG_VARIANT,
            enum_name: "RandomLangVariant",
            editable: false,
            question: Some(QuestionSpec {
                short_name: "randomlangvariant",
                setting_question: SettingQuestion::AllowDisallow,
            }),
            default: false,
            config_group: None,
        },
        spec(
            Self::SHUFFLE_PLAYER_LIST,
            "ShufflePlayerList",
            true,
            "shuffleplayerlist",
            SettingQuestion::YesNo,
            false,
            ConfigGroup::GroupSettings,
        ),
        spec(
            Self::ALLOW_ARSONIST,
            "AllowArsonist",
            true,
            "allowarsonist",
            SettingQuestion::AllowDisallow,
            true,
            ConfigGroup::RoleConfig,
        ),
        spec(
            Self::BURNING_OVERKILL,
            "BurningOverkill",
            true,
            "burningoverkill",
            SettingQuestion::AllowDisallow,
            false,
            ConfigGroup::GroupSettings,
        ),
        GroupConfigSpec {
            flag: Self::UPDATE,
            enum_name: "Update",
            editable: false,
            question: None,
            default: false,
            config_group: None,
        },
    ];

    pub const fn from_bits(bits: u64) -> Self {
        Self(bits)
    }

    pub const fn bits(self) -> u64 {
        self.0
    }

    pub const fn from_db(value: i64) -> Self {
        Self(value as u64)
    }

    pub const fn to_db(self) -> i64 {
        self.0 as i64
    }

    pub const fn contains(self, flag: GroupConfig) -> bool {
        (self.0 & flag.0) == flag.0 && flag.0 != 0
    }

    pub fn insert(&mut self, flag: GroupConfig) {
        self.0 |= flag.0;
    }

    pub fn remove(&mut self, flag: GroupConfig) {
        self.0 &= !flag.0;
    }

    pub fn toggle(&mut self, flag: GroupConfig) {
        self.0 ^= flag.0;
    }

    /// Matches `GroupDefaults.LoadDefaults()`: `Update` plus every flag whose
    /// `DefaultValue` is true.
    pub const fn defaults() -> Self {
        let mut value = Self::UPDATE.0;
        let mut i = 0;
        while i < Self::SPECS.len() {
            if Self::SPECS[i].default {
                value |= Self::SPECS[i].flag.0;
            }
            i += 1;
        }
        Self(value)
    }

    pub fn specs(self) -> impl Iterator<Item = &'static GroupConfigSpec> {
        Self::SPECS
            .iter()
            .filter(move |spec| spec.flag.0 != 0 && (self.0 & spec.flag.0) == spec.flag.0)
    }

    pub fn spec(flag: GroupConfig) -> Option<&'static GroupConfigSpec> {
        Self::SPECS.iter().find(|spec| spec.flag == flag)
    }

    pub fn by_short_name(short_name: &str) -> Option<&'static GroupConfigSpec> {
        Self::SPECS.iter().find(|spec| {
            spec.question
                .is_some_and(|q| q.short_name.eq_ignore_ascii_case(short_name))
        })
    }
}

impl std::ops::BitOr for GroupConfig {
    type Output = Self;

    fn bitor(self, rhs: Self) -> Self::Output {
        Self(self.0 | rhs.0)
    }
}

impl std::ops::BitOrAssign for GroupConfig {
    fn bitor_assign(&mut self, rhs: Self) {
        self.0 |= rhs.0;
    }
}

impl std::ops::BitAnd for GroupConfig {
    type Output = Self;

    fn bitand(self, rhs: Self) -> Self::Output {
        Self(self.0 & rhs.0)
    }
}

impl std::ops::BitAndAssign for GroupConfig {
    fn bitand_assign(&mut self, rhs: Self) {
        self.0 &= rhs.0;
    }
}

impl std::ops::BitXor for GroupConfig {
    type Output = Self;

    fn bitxor(self, rhs: Self) -> Self::Output {
        Self(self.0 ^ rhs.0)
    }
}

impl std::ops::BitXorAssign for GroupConfig {
    fn bitxor_assign(&mut self, rhs: Self) {
        self.0 ^= rhs.0;
    }
}

impl std::ops::Not for GroupConfig {
    type Output = Self;

    fn not(self) -> Self::Output {
        Self(!self.0)
    }
}

impl ConfigGroup {
    pub const fn hardcoded_options(self) -> &'static [&'static str] {
        match self {
            ConfigGroup::Timers => &["MaxExtend", "DayTimer", "LynchTimer", "NightTimer"],
            ConfigGroup::RoleConfig => &[],
            ConfigGroup::Mechanics => &["EndRoles"],
            ConfigGroup::GroupSettings => &["Lang", "Mode", "MaxPlayer"],
            ConfigGroup::Media => &[],
        }
    }

    /// Matches `ConfigGroupAttribute.GetConfigGroup`.
    pub fn from_option_name(name: &str) -> Option<Self> {
        if let Some(spec) = GroupConfig::by_short_name(name)
            && let Some(group) = spec.config_group
        {
            return Some(group);
        }
        if let Some(group) = [
            ConfigGroup::GroupSettings,
            ConfigGroup::Mechanics,
            ConfigGroup::Timers,
        ]
        .into_iter()
        .find(|group| {
            group
                .hardcoded_options()
                .iter()
                .any(|option| option.eq_ignore_ascii_case(name))
        }) {
            return Some(group);
        }
        match name {
            "night" | "lynch" | "day" => Some(ConfigGroup::Timers),
            _ => None,
        }
    }
}

impl fmt::Display for SettingQuestion {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let name = match self {
            SettingQuestion::AllowDisallow => "AllowDisallow",
            SettingQuestion::YesNo => "YesNo",
            SettingQuestion::ShowHide => "ShowHide",
        };
        f.write_str(name)
    }
}

impl FromStr for SettingQuestion {
    type Err = String;

    fn from_str(value: &str) -> Result<Self, Self::Err> {
        match value {
            "AllowDisallow" => Ok(SettingQuestion::AllowDisallow),
            "YesNo" => Ok(SettingQuestion::YesNo),
            "ShowHide" => Ok(SettingQuestion::ShowHide),
            other => Err(format!("unknown setting question: {other}")),
        }
    }
}

impl fmt::Display for ConfigGroup {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let name = match self {
            ConfigGroup::Timers => "Timers",
            ConfigGroup::RoleConfig => "RoleConfig",
            ConfigGroup::Mechanics => "Mechanics",
            ConfigGroup::GroupSettings => "GroupSettings",
            ConfigGroup::Media => "Media",
        };
        f.write_str(name)
    }
}

impl FromStr for ConfigGroup {
    type Err = String;

    fn from_str(value: &str) -> Result<Self, Self::Err> {
        match value {
            "Timers" => Ok(ConfigGroup::Timers),
            "RoleConfig" => Ok(ConfigGroup::RoleConfig),
            "Mechanics" => Ok(ConfigGroup::Mechanics),
            "GroupSettings" => Ok(ConfigGroup::GroupSettings),
            "Media" => Ok(ConfigGroup::Media),
            other => Err(format!("unknown config group: {other}")),
        }
    }
}
