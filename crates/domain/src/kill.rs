use std::fmt;
use std::str::FromStr;

/// Kill methods from the Node project (`Werewolf Node/Models/IPlayer.cs`).
///
/// The numeric IDs are written to `GameKill.KillMethodId` by the C# code
/// (`(int)method`), so ordering must remain stable. They are checked against
/// the DB `KillMethod` table before gameplay persistence is enabled.
#[repr(i32)]
#[derive(Copy, Clone, Debug, Eq, PartialEq, Hash)]
pub enum KillMethod {
    None = 0,
    Lynch = 1,
    Eat = 2,
    Shoot = 3,
    VisitWolf = 4,
    VisitVictim = 5,
    GuardWolf = 6,
    Detected = 7,
    Flee = 8,
    Hunt = 9,
    HunterShot = 10,
    LoverDied = 11,
    SerialKilled = 12,
    HunterCult = 13,
    GuardKiller = 14,
    VisitKiller = 15,
    Idle = 16,
    Suicide = 17,
    StealKiller = 18,
    Chemistry = 19,
    FallGrave = 20,
    Spotted = 21,
    Burn = 22,
    VisitBurning = 23,
}

impl KillMethod {
    pub const ALL: [KillMethod; 24] = [
        KillMethod::None,
        KillMethod::Lynch,
        KillMethod::Eat,
        KillMethod::Shoot,
        KillMethod::VisitWolf,
        KillMethod::VisitVictim,
        KillMethod::GuardWolf,
        KillMethod::Detected,
        KillMethod::Flee,
        KillMethod::Hunt,
        KillMethod::HunterShot,
        KillMethod::LoverDied,
        KillMethod::SerialKilled,
        KillMethod::HunterCult,
        KillMethod::GuardKiller,
        KillMethod::VisitKiller,
        KillMethod::Idle,
        KillMethod::Suicide,
        KillMethod::StealKiller,
        KillMethod::Chemistry,
        KillMethod::FallGrave,
        KillMethod::Spotted,
        KillMethod::Burn,
        KillMethod::VisitBurning,
    ];

    pub const fn id(self) -> i32 {
        self as i32
    }

    pub fn from_id(id: i32) -> Option<Self> {
        Self::ALL.into_iter().find(|method| method.id() == id)
    }

    pub const fn as_str(self) -> &'static str {
        match self {
            KillMethod::None => "None",
            KillMethod::Lynch => "Lynch",
            KillMethod::Eat => "Eat",
            KillMethod::Shoot => "Shoot",
            KillMethod::VisitWolf => "VisitWolf",
            KillMethod::VisitVictim => "VisitVictim",
            KillMethod::GuardWolf => "GuardWolf",
            KillMethod::Detected => "Detected",
            KillMethod::Flee => "Flee",
            KillMethod::Hunt => "Hunt",
            KillMethod::HunterShot => "HunterShot",
            KillMethod::LoverDied => "LoverDied",
            KillMethod::SerialKilled => "SerialKilled",
            KillMethod::HunterCult => "HunterCult",
            KillMethod::GuardKiller => "GuardKiller",
            KillMethod::VisitKiller => "VisitKiller",
            KillMethod::Idle => "Idle",
            KillMethod::Suicide => "Suicide",
            KillMethod::StealKiller => "StealKiller",
            KillMethod::Chemistry => "Chemistry",
            KillMethod::FallGrave => "FallGrave",
            KillMethod::Spotted => "Spotted",
            KillMethod::Burn => "Burn",
            KillMethod::VisitBurning => "VisitBurning",
        }
    }
}

impl fmt::Display for KillMethod {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.as_str())
    }
}

impl FromStr for KillMethod {
    type Err = String;

    fn from_str(value: &str) -> Result<Self, Self::Err> {
        Self::ALL
            .into_iter()
            .find(|method| method.as_str() == value)
            .ok_or_else(|| format!("unknown kill method: {value}"))
    }
}
