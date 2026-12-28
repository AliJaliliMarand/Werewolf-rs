use serde::{Deserialize, Deserializer, Serialize, Serializer};
use std::fmt;
use std::str::FromStr;

/// A single playable role.
///
/// Discriminants are the raw bit values used by the C# `IRole` flags enum and
/// persisted in `Group.RoleFlags`. Never renumber these values.
#[repr(u64)]
#[derive(Copy, Clone, Debug, Eq, PartialEq, Hash, PartialOrd, Ord)]
pub enum Role {
    Villager = 2,
    Drunk = 4,
    Harlot = 8,
    Seer = 16,
    Traitor = 32,
    GuardianAngel = 64,
    Detective = 128,
    Wolf = 256,
    Cursed = 512,
    Gunner = 1024,
    Tanner = 2048,
    Fool = 4096,
    WildChild = 8192,
    Beholder = 16384,
    ApprenticeSeer = 32768,
    Cultist = 65536,
    CultistHunter = 131072,
    Mason = 262144,
    Doppelganger = 524288,
    Cupid = 1048576,
    Hunter = 2097152,
    SerialKiller = 4194304,
    Sorcerer = 8388608,
    AlphaWolf = 16777216,
    WolfCub = 33554432,
    Blacksmith = 67108864,
    ClumsyGuy = 134217728,
    Mayor = 268435456,
    Prince = 536870912,
    Lycan = 1073741824,
    Pacifist = 2147483648,
    WiseElder = 4294967296,
    Oracle = 8589934592,
    Sandman = 17179869184,
    WolfMan = 34359738368,
    Thief = 68719476736,
    Troublemaker = 137438953472,
    Chemist = 274877906944,
    SnowWolf = 549755813888,
    GraveDigger = 1099511627776,
    Augur = 2199023255552,
    Arsonist = 4398046511104,
    Spumpkin = 8796093022208,
    Chef = 17592186044416,
    Barkeep = 35184372088832,
}

#[derive(Copy, Clone, Debug, Eq, PartialEq)]
pub struct RoleInfo {
    pub emoji: &'static str,
    pub can_be_disabled: bool,
}

impl Role {
    /// All 45 playable roles, in ascending enum/bit order.
    pub const ALL: [Role; 45] = [
        Role::Villager,
        Role::Drunk,
        Role::Harlot,
        Role::Seer,
        Role::Traitor,
        Role::GuardianAngel,
        Role::Detective,
        Role::Wolf,
        Role::Cursed,
        Role::Gunner,
        Role::Tanner,
        Role::Fool,
        Role::WildChild,
        Role::Beholder,
        Role::ApprenticeSeer,
        Role::Cultist,
        Role::CultistHunter,
        Role::Mason,
        Role::Doppelganger,
        Role::Cupid,
        Role::Hunter,
        Role::SerialKiller,
        Role::Sorcerer,
        Role::AlphaWolf,
        Role::WolfCub,
        Role::Blacksmith,
        Role::ClumsyGuy,
        Role::Mayor,
        Role::Prince,
        Role::Lycan,
        Role::Pacifist,
        Role::WiseElder,
        Role::Oracle,
        Role::Sandman,
        Role::WolfMan,
        Role::Thief,
        Role::Troublemaker,
        Role::Chemist,
        Role::SnowWolf,
        Role::GraveDigger,
        Role::Augur,
        Role::Arsonist,
        Role::Spumpkin,
        Role::Chef,
        Role::Barkeep,
    ];

    pub const fn all() -> &'static [Role] {
        &Self::ALL
    }

    /// Raw bit value (same as the C# enum value).
    pub const fn bit(self) -> u64 {
        self as u64
    }

    /// C# enum name, matching `IRole.ToString()` / Newtonsoft `StringEnumConverter`.
    pub const fn as_str(self) -> &'static str {
        match self {
            Role::Villager => "Villager",
            Role::Drunk => "Drunk",
            Role::Harlot => "Harlot",
            Role::Seer => "Seer",
            Role::Traitor => "Traitor",
            Role::GuardianAngel => "GuardianAngel",
            Role::Detective => "Detective",
            Role::Wolf => "Wolf",
            Role::Cursed => "Cursed",
            Role::Gunner => "Gunner",
            Role::Tanner => "Tanner",
            Role::Fool => "Fool",
            Role::WildChild => "WildChild",
            Role::Beholder => "Beholder",
            Role::ApprenticeSeer => "ApprenticeSeer",
            Role::Cultist => "Cultist",
            Role::CultistHunter => "CultistHunter",
            Role::Mason => "Mason",
            Role::Doppelganger => "Doppelgänger",
            Role::Cupid => "Cupid",
            Role::Hunter => "Hunter",
            Role::SerialKiller => "SerialKiller",
            Role::Sorcerer => "Sorcerer",
            Role::AlphaWolf => "AlphaWolf",
            Role::WolfCub => "WolfCub",
            Role::Blacksmith => "Blacksmith",
            Role::ClumsyGuy => "ClumsyGuy",
            Role::Mayor => "Mayor",
            Role::Prince => "Prince",
            Role::Lycan => "Lycan",
            Role::Pacifist => "Pacifist",
            Role::WiseElder => "WiseElder",
            Role::Oracle => "Oracle",
            Role::Sandman => "Sandman",
            Role::WolfMan => "WolfMan",
            Role::Thief => "Thief",
            Role::Troublemaker => "Troublemaker",
            Role::Chemist => "Chemist",
            Role::SnowWolf => "SnowWolf",
            Role::GraveDigger => "GraveDigger",
            Role::Augur => "Augur",
            Role::Arsonist => "Arsonist",
            Role::Spumpkin => "Spumpkin",
            Role::Chef => "Chef",
            Role::Barkeep => "Barkeep",
        }
    }

    pub const fn info(self) -> RoleInfo {
        let (emoji, can_be_disabled) = match self {
            Role::Villager => ("👱", false),
            Role::Drunk => ("🍻", true),
            Role::Harlot => ("💋", true),
            Role::Seer => ("👳", true),
            Role::Traitor => ("🖕", true),
            Role::GuardianAngel => ("👼", true),
            Role::Detective => ("🕵", true),
            Role::Wolf => ("🐺", false),
            Role::Cursed => ("😾", true),
            Role::Gunner => ("🔫", true),
            Role::Tanner => ("👺", true),
            Role::Fool => ("🃏", true),
            Role::WildChild => ("👶", true),
            Role::Beholder => ("👁", true),
            Role::ApprenticeSeer => ("🙇", true),
            Role::Cultist => ("👤", true),
            Role::CultistHunter => ("💂", true),
            Role::Mason => ("👷", true),
            Role::Doppelganger => ("🎭", true),
            Role::Cupid => ("🏹", true),
            Role::Hunter => ("🎯", true),
            Role::SerialKiller => ("🔪", true),
            Role::Sorcerer => ("🔮", true),
            Role::AlphaWolf => ("⚡️", true),
            Role::WolfCub => ("🐶", true),
            Role::Blacksmith => ("⚒", true),
            Role::ClumsyGuy => ("🤕", true),
            Role::Mayor => ("🎖", true),
            Role::Prince => ("👑", true),
            Role::Lycan => ("🐺🌝", true),
            Role::Pacifist => ("☮️", true),
            Role::WiseElder => ("📚", true),
            Role::Oracle => ("🌀", true),
            Role::Sandman => ("💤", true),
            Role::WolfMan => ("👱🌚", true),
            Role::Thief => ("😈", true),
            Role::Troublemaker => ("🤯", true),
            Role::Chemist => ("👨‍🔬", true),
            Role::SnowWolf => ("🐺☃️", true),
            Role::GraveDigger => ("☠️", true),
            Role::Augur => ("🦅", true),
            Role::Arsonist => ("🔥", true),
            Role::Spumpkin => ("🎃", false),
            Role::Chef => ("🍚", true),
            Role::Barkeep => ("🍸", true),
        };
        RoleInfo {
            emoji,
            can_be_disabled,
        }
    }
}

impl fmt::Display for Role {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.as_str())
    }
}

impl FromStr for Role {
    type Err = ParseRoleError;

    fn from_str(value: &str) -> Result<Self, Self::Err> {
        match value {
            "Villager" => Ok(Role::Villager),
            "Drunk" => Ok(Role::Drunk),
            "Harlot" => Ok(Role::Harlot),
            "Seer" => Ok(Role::Seer),
            "Traitor" => Ok(Role::Traitor),
            "GuardianAngel" => Ok(Role::GuardianAngel),
            "Detective" => Ok(Role::Detective),
            "Wolf" => Ok(Role::Wolf),
            "Cursed" => Ok(Role::Cursed),
            "Gunner" => Ok(Role::Gunner),
            "Tanner" => Ok(Role::Tanner),
            "Fool" => Ok(Role::Fool),
            "WildChild" => Ok(Role::WildChild),
            "Beholder" => Ok(Role::Beholder),
            "ApprenticeSeer" => Ok(Role::ApprenticeSeer),
            "Cultist" => Ok(Role::Cultist),
            "CultistHunter" => Ok(Role::CultistHunter),
            "Mason" => Ok(Role::Mason),
            "Doppelgänger" => Ok(Role::Doppelganger),
            "Cupid" => Ok(Role::Cupid),
            "Hunter" => Ok(Role::Hunter),
            "SerialKiller" => Ok(Role::SerialKiller),
            "Sorcerer" => Ok(Role::Sorcerer),
            "AlphaWolf" => Ok(Role::AlphaWolf),
            "WolfCub" => Ok(Role::WolfCub),
            "Blacksmith" => Ok(Role::Blacksmith),
            "ClumsyGuy" => Ok(Role::ClumsyGuy),
            "Mayor" => Ok(Role::Mayor),
            "Prince" => Ok(Role::Prince),
            "Lycan" => Ok(Role::Lycan),
            "Pacifist" => Ok(Role::Pacifist),
            "WiseElder" => Ok(Role::WiseElder),
            "Oracle" => Ok(Role::Oracle),
            "Sandman" => Ok(Role::Sandman),
            "WolfMan" => Ok(Role::WolfMan),
            "Thief" => Ok(Role::Thief),
            "Troublemaker" => Ok(Role::Troublemaker),
            "Chemist" => Ok(Role::Chemist),
            "SnowWolf" => Ok(Role::SnowWolf),
            "GraveDigger" => Ok(Role::GraveDigger),
            "Augur" => Ok(Role::Augur),
            "Arsonist" => Ok(Role::Arsonist),
            "Spumpkin" => Ok(Role::Spumpkin),
            "Chef" => Ok(Role::Chef),
            "Barkeep" => Ok(Role::Barkeep),
            other => Err(ParseRoleError(other.to_owned())),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ParseRoleError(String);

impl fmt::Display for ParseRoleError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "unknown role: {}", self.0)
    }
}

impl std::error::Error for ParseRoleError {}

impl Serialize for Role {
    fn serialize<S>(&self, serializer: S) -> Result<S::Ok, S::Error>
    where
        S: Serializer,
    {
        serializer.serialize_str(self.as_str())
    }
}

impl<'de> Deserialize<'de> for Role {
    fn deserialize<D>(deserializer: D) -> Result<Self, D::Error>
    where
        D: Deserializer<'de>,
    {
        let value = String::deserialize(deserializer)?;
        value.parse().map_err(serde::de::Error::custom)
    }
}

/// Bit set matching C# `IRole` flags.
///
/// Bit 0 (`VALID`) is not a role: when set, the remaining bits in the DB value
/// are treated as *disabled* roles by role configuration. Unknown bits are
/// preserved so values can round-trip through the DB unchanged.
#[derive(Copy, Clone, Debug, Default, Eq, PartialEq, Hash)]
pub struct RoleSet(u64);

impl RoleSet {
    pub const EMPTY: Self = Self(0);
    pub const VALID: Self = Self(1);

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

    pub const fn contains(self, role: Role) -> bool {
        (self.0 & role.bit()) != 0
    }

    pub fn insert(&mut self, role: Role) {
        self.0 |= role.bit();
    }

    pub fn remove(&mut self, role: Role) {
        self.0 &= !role.bit();
    }

    pub fn toggle(&mut self, role: Role) {
        self.0 ^= role.bit();
    }

    pub const fn has_valid_flag(self) -> bool {
        (self.0 & Self::VALID.0) != 0
    }

    pub const fn with_valid_flag(self) -> Self {
        Self(self.0 | Self::VALID.0)
    }

    pub const fn without_valid_flag(self) -> Self {
        Self(self.0 & !Self::VALID.0)
    }

    pub fn iter(self) -> impl Iterator<Item = Role> {
        Role::ALL
            .iter()
            .copied()
            .filter(move |role| self.contains(*role))
    }

    pub fn is_empty_roles(self) -> bool {
        self.iter().next().is_none()
    }

    pub fn is_empty(self) -> bool {
        self.is_empty_roles()
    }

    pub fn len(self) -> usize {
        self.iter().count()
    }

    /// Matches `GameBalancing.Balance`: disabled roles are only read from the
    /// flags when `VALID` is set (or validation mode is explicitly requested).
    /// Otherwise role configuration is treated as having no disabled roles.
    pub fn disabled_roles_for_balance(self, validation_mode: bool) -> Vec<Role> {
        if self.has_valid_flag() || validation_mode {
            self.iter().collect()
        } else {
            Vec::new()
        }
    }

    pub fn from_roles<I: IntoIterator<Item = Role>>(roles: I) -> Self {
        let mut set = Self::EMPTY;
        for role in roles {
            set.insert(role);
        }
        set
    }
}

impl From<Role> for RoleSet {
    fn from(role: Role) -> Self {
        Self(role.bit())
    }
}

impl FromIterator<Role> for RoleSet {
    fn from_iter<I: IntoIterator<Item = Role>>(iter: I) -> Self {
        Self::from_roles(iter)
    }
}

impl std::ops::BitOr for RoleSet {
    type Output = Self;

    fn bitor(self, rhs: Self) -> Self::Output {
        Self(self.0 | rhs.0)
    }
}

impl std::ops::BitOrAssign for RoleSet {
    fn bitor_assign(&mut self, rhs: Self) {
        self.0 |= rhs.0;
    }
}

impl std::ops::BitAnd for RoleSet {
    type Output = Self;

    fn bitand(self, rhs: Self) -> Self::Output {
        Self(self.0 & rhs.0)
    }
}

impl std::ops::BitAndAssign for RoleSet {
    fn bitand_assign(&mut self, rhs: Self) {
        self.0 &= rhs.0;
    }
}

impl std::ops::Not for RoleSet {
    type Output = Self;

    fn not(self) -> Self::Output {
        Self(!self.0)
    }
}
