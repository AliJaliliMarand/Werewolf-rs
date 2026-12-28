//! Exact port of `Shared/GameBalancing.cs`.
//!
//! All randomness and the current UTC time are injected so the balancing
//! algorithm is deterministic and testable.

pub mod rng;

use chrono::{DateTime, Datelike, Duration, Utc};
use domain::{Role, RoleSet};
use std::fmt;

pub use rng::{RandomSource, ThreadRandom};

/// Wolf roles that may be substituted for a lone Sorcerer/Traitor/SnowWolf.
/// Note: matches C# `GameBalancing.WolfRoles`; it intentionally excludes
/// `SnowWolf`.
pub const WOLF_ROLES: [Role; 4] = [Role::Wolf, Role::AlphaWolf, Role::WolfCub, Role::Lycan];

const NON_VG_ROLES: [Role; 11] = [
    Role::Cultist,
    Role::SerialKiller,
    Role::Tanner,
    Role::Wolf,
    Role::AlphaWolf,
    Role::Sorcerer,
    Role::WolfCub,
    Role::Lycan,
    Role::Thief,
    Role::SnowWolf,
    Role::Arsonist,
];

const REVEALED_VG_ROLES: [Role; 6] = [
    Role::Blacksmith,
    Role::Mayor,
    Role::Pacifist,
    Role::Gunner,
    Role::Sandman,
    Role::Troublemaker,
];

const NON_CONVERTIBLE_ROLES: [Role; 14] = [
    Role::Seer,
    Role::GuardianAngel,
    Role::Detective,
    Role::Cursed,
    Role::Harlot,
    Role::Hunter,
    Role::Doppelganger,
    Role::Wolf,
    Role::AlphaWolf,
    Role::WolfCub,
    Role::SerialKiller,
    Role::Lycan,
    Role::Thief,
    Role::SnowWolf,
];

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BalanceResult {
    /// Roles assigned to players (`rolesToAssign`).
    pub roles: Vec<Role>,
    /// Role pool before shuffling/truncation (`possibleRoles` out param).
    pub possible_roles: Vec<Role>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum BalanceError {
    /// C# throws `IndexOutOfRangeException` after 499 completed attempts.
    MaxAttempts { player_count: usize },
    /// No enabled wolf role is available, or the selection ran out of wolf roles.
    NoPossibleWolves,
    /// A required role fix-up could not find a role to replace.
    MissingSubstitutionRole,
}

impl fmt::Display for BalanceError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            BalanceError::MaxAttempts { player_count } => write!(
                f,
                "Unable to create a balanced game.  Please try again.\nPlayer count: {player_count}"
            ),
            BalanceError::NoPossibleWolves => f.write_str("no possible wolves to assign"),
            BalanceError::MissingSubstitutionRole => {
                f.write_str("unable to find a role to substitute")
            }
        }
    }
}

impl std::error::Error for BalanceError {}

fn contains_role(roles: &[Role], role: Role) -> bool {
    roles.contains(&role)
}

/// Port of `GameBalancing.Shuffle` (byte rejection sampling).
fn shuffle<T>(list: &mut [T], rng: &mut dyn RandomSource) {
    let mut n = list.len();
    while n > 1 {
        let bound = n * (u8::MAX as usize / n);
        let byte = loop {
            let value = rng.next_u8() as usize;
            if value < bound {
                break value;
            }
        };
        let k = byte % n;
        n -= 1;
        list.swap(k, n);
    }
}

/// Port of `GameBalancing.Balance`.
///
/// `role_flags` holds disabled-role bits. As in C#, those bits are only
/// honored when the `VALID` flag is present or `validation_mode` is true.
/// `possible_roles` from the C# `out` parameter is returned in
/// [`BalanceResult::possible_roles`].
#[allow(clippy::too_many_arguments)]
pub fn balance(
    role_flags: RoleSet,
    player_count: usize,
    chaos: bool,
    burning_overkill: bool,
    validation_mode: bool,
    rng: &mut dyn RandomSource,
    now: DateTime<Utc>,
) -> Result<BalanceResult, BalanceError> {
    let disabled_roles: Vec<Role> = if role_flags.has_valid_flag() || validation_mode {
        role_flags.iter().collect()
    } else {
        Vec::new()
    };

    let mut attempts = 0usize;
    loop {
        attempts += 1;
        if attempts >= 500 {
            return Err(BalanceError::MaxAttempts { player_count });
        }

        // Determine which roles should be assigned.
        let mut roles_to_assign = get_role_list(player_count, &disabled_roles, rng, now)?;
        while roles_to_assign.len() < player_count {
            roles_to_assign.push(Role::Villager);
        }

        let possible_roles = roles_to_assign.clone();
        shuffle(&mut roles_to_assign, rng);
        roles_to_assign.truncate(player_count);

        // Sorcerer or Traitor or SnowWolf, without wolves, are pointless.
        // Change one of them to a wolf.
        let has_sorcerer_or_traitor_or_snow_wolf = roles_to_assign
            .iter()
            .any(|role| matches!(role, Role::Sorcerer | Role::Traitor | Role::SnowWolf));
        let has_wolf = roles_to_assign.iter().any(|role| WOLF_ROLES.contains(role));
        if has_sorcerer_or_traitor_or_snow_wolf && !has_wolf {
            let towolf = roles_to_assign
                .iter()
                .position(|role| matches!(role, Role::Sorcerer | Role::Traitor | Role::SnowWolf))
                .ok_or(BalanceError::MissingSubstitutionRole)?;
            let possible_wolves: Vec<Role> = WOLF_ROLES
                .into_iter()
                .filter(|role| !disabled_roles.contains(role))
                .collect();
            if possible_wolves.is_empty() {
                return Err(BalanceError::NoPossibleWolves);
            }
            let index = rng.next_usize(possible_wolves.len());
            roles_to_assign[towolf] = possible_wolves[index];
        }

        // Cult without CH -> add CH (unless the group really doesn't want it).
        if contains_role(&roles_to_assign, Role::Cultist)
            && !contains_role(&roles_to_assign, Role::CultistHunter)
            && !disabled_roles.contains(&Role::CultistHunter)
        {
            let vg = roles_to_assign
                .iter()
                .position(|role| !NON_VG_ROLES.contains(role))
                .ok_or(BalanceError::MissingSubstitutionRole)?;
            roles_to_assign[vg] = Role::CultistHunter;
        }

        // Apprentice Seer without Seer -> Seer.
        if contains_role(&roles_to_assign, Role::ApprenticeSeer)
            && !contains_role(&roles_to_assign, Role::Seer)
        {
            let apps = roles_to_assign
                .iter()
                .position(|role| *role == Role::ApprenticeSeer)
                .ok_or(BalanceError::MissingSubstitutionRole)?;
            roles_to_assign[apps] = Role::Seer;
        }

        // Barkeep only gets customers from basic Villagers. With the default
        // all-roles card pile, small games rarely contain more than one
        // Villager, which makes the bar look stuck at one customer/visit.
        // Keep a small guaranteed Villager base whenever a Barkeep is dealt.
        if roles_to_assign.contains(&Role::Barkeep) {
            let target_villagers = ((roles_to_assign.len() + 2) / 4).max(2);
            let mut villagers = roles_to_assign
                .iter()
                .filter(|role| **role == Role::Villager)
                .count();
            for role in &mut roles_to_assign {
                if villagers >= target_villagers {
                    break;
                }
                if *role != Role::Barkeep && *role != Role::Villager && !NON_VG_ROLES.contains(role)
                {
                    *role = Role::Villager;
                    villagers += 1;
                }
            }
        }

        // Make sure that we have at least two teams.
        let mut balanced = roles_to_assign
            .iter()
            .any(|role| !NON_VG_ROLES.contains(role))
            && roles_to_assign.iter().any(|role| {
                NON_VG_ROLES.contains(role)
                    && !matches!(role, Role::Sorcerer | Role::Tanner | Role::Thief)
            });

        // Also make sure that baddie count is lower than village count.
        let non_vg_count = roles_to_assign
            .iter()
            .filter(|role| NON_VG_ROLES.contains(role))
            .count();
        let vg_count = roles_to_assign.len() - non_vg_count;
        if non_vg_count >= vg_count {
            balanced = false;
        }

        if contains_role(&roles_to_assign, Role::SerialKiller)
            && contains_role(&roles_to_assign, Role::Arsonist)
        {
            balanced = balanced && burning_overkill;
        }

        // If it's not a chaos game, check whether the teams are balanced.
        if !chaos {
            let village_strength: i32 = roles_to_assign
                .iter()
                .filter(|role| !NON_VG_ROLES.contains(role))
                .map(|role| get_strength(*role, &roles_to_assign))
                .sum();
            let enemy_strength: i32 = roles_to_assign
                .iter()
                .filter(|role| NON_VG_ROLES.contains(role))
                .map(|role| get_strength(*role, &roles_to_assign))
                .sum();

            let variance_allowed = (player_count / 4) + 1;
            balanced =
                balanced && (village_strength - enemy_strength).abs() <= variance_allowed as i32;

            // Unbalanced if there's more than one revealed village role per 3 players.
            let revealed_vg_role_count = roles_to_assign
                .iter()
                .filter(|role| REVEALED_VG_ROLES.contains(role))
                .count();
            if revealed_vg_role_count * 3 > roles_to_assign.len() {
                balanced = false;
            }

            // Unbalanced if there's more than one role that can cause 2 lynches
            // in between a baddie act per 4 players.
            let only_wolf_baddies = !roles_to_assign
                .iter()
                .any(|role| matches!(role, Role::Arsonist | Role::SerialKiller | Role::Cultist));
            let kill_stopping_role_count = roles_to_assign
                .iter()
                .filter(|role| {
                    matches!(role, Role::Troublemaker | Role::Sandman)
                        || (only_wolf_baddies && **role == Role::Blacksmith)
                })
                .count();
            if kill_stopping_role_count * 4 > roles_to_assign.len() {
                balanced = false;
            }
        }

        if balanced {
            return Ok(BalanceResult {
                roles: roles_to_assign,
                possible_roles,
            });
        }
    }
}

/// Port of `GameBalancing.TryBalance`.
pub fn try_balance(
    disabled_roles: RoleSet,
    max_players: usize,
    rng: &mut dyn RandomSource,
    now: DateTime<Utc>,
) -> bool {
    for player_count in 5..=max_players {
        if balance(disabled_roles, player_count, false, true, true, rng, now).is_err() {
            return false;
        }
    }
    true
}

/// Port of `GameBalancing.GetRoleList`.
pub fn get_role_list(
    player_count: usize,
    disabled_roles: &[Role],
    rng: &mut dyn RandomSource,
    now: DateTime<Utc>,
) -> Result<Vec<Role>, BalanceError> {
    let mut roles_to_assign = Vec::new();

    // Need to set the max wolves so game doesn't end immediately - 25% max
    // wolf population; 25% was too much, max it at 5 wolves.
    let mut possible_wolves: Vec<Role> = [
        Role::Wolf,
        Role::AlphaWolf,
        Role::WolfCub,
        Role::Lycan,
        Role::SnowWolf,
    ]
    .into_iter()
    .filter(|role| !disabled_roles.contains(role))
    .collect();

    if possible_wolves.is_empty() {
        return Err(BalanceError::NoPossibleWolves);
    }
    let mut wolf_to_add = possible_wolves[rng.next_usize(possible_wolves.len())];

    let wolf_count = (player_count / 5).clamp(1, 5);
    for _ in 0..wolf_count {
        roles_to_assign.push(wolf_to_add);
        if wolf_to_add != Role::Wolf
            && let Some(pos) = possible_wolves.iter().position(|role| *role == wolf_to_add)
        {
            possible_wolves.remove(pos);
        }
        // The C# loop performs this selection after every iteration,
        // including the last one. Keep that behavior (and failure mode).
        if possible_wolves.is_empty() {
            return Err(BalanceError::NoPossibleWolves);
        }
        wolf_to_add = possible_wolves[rng.next_usize(possible_wolves.len())];
    }

    // Avoid lone snow wolves.
    if roles_to_assign.len() == 1 && roles_to_assign[0] == Role::SnowWolf {
        roles_to_assign[0] = Role::Wolf;
    }

    // Add remaining roles to the "card pile".
    for role in Role::ALL {
        match role {
            Role::Wolf | Role::Lycan | Role::WolfCub | Role::AlphaWolf | Role::SnowWolf => {}
            Role::CultistHunter | Role::Cultist => {
                if player_count > 10 {
                    roles_to_assign.push(role);
                }
            }
            Role::Spumpkin => {
                // Available for almost a week around Halloween every year.
                if is_date_anywhere(28, 10, None, now)
                    || is_date_anywhere(29, 10, None, now)
                    || is_date_anywhere(30, 10, None, now)
                    || is_date_anywhere(31, 10, None, now)
                {
                    roles_to_assign.push(role);
                }
            }
            _ => roles_to_assign.push(role),
        }
    }

    // Add a couple more masons.
    roles_to_assign.push(Role::Mason);
    roles_to_assign.push(Role::Mason);

    if roles_to_assign.contains(&Role::CultistHunter) {
        roles_to_assign.push(Role::Cultist);
        roles_to_assign.push(Role::Cultist);
    }

    // Fill the rest of the slots with villagers (for large games).
    for _ in 0..(player_count / 4) {
        roles_to_assign.push(Role::Villager);
    }

    roles_to_assign.retain(|role| !disabled_roles.contains(role));
    Ok(roles_to_assign)
}

/// Port of `GameBalancing.GetStrength`.
pub fn get_strength(role: Role, all_roles: &[Role]) -> i32 {
    let count = |wanted: Role| all_roles.iter().filter(|r| **r == wanted).count() as i32;

    match role {
        Role::Villager => 1,
        Role::Drunk => 3,
        Role::Harlot => 6,
        Role::Seer => 7 - count(Role::Lycan) - count(Role::WolfMan) * 2,
        Role::Traitor => 0,
        Role::GuardianAngel => 7 + i32::from(all_roles.contains(&Role::Arsonist)),
        Role::Detective => 6,
        Role::Wolf => 10,
        Role::Cursed => {
            let wolf_count = all_roles
                .iter()
                .filter(|r| WOLF_ROLES.contains(r) || **r == Role::SnowWolf)
                .count() as i32;
            1 - wolf_count / 2
        }
        Role::Gunner => 6,
        Role::Tanner => all_roles.len() as i32 / 2,
        Role::Fool => 3,
        Role::WildChild => 1,
        Role::Beholder => {
            1 + if all_roles.contains(&Role::Seer) {
                4
            } else {
                0
            } + if all_roles.contains(&Role::Fool) {
                1
            } else {
                0
            }
        }
        Role::ApprenticeSeer => 6,
        Role::Cultist => {
            10 + all_roles
                .iter()
                .filter(|r| !NON_CONVERTIBLE_ROLES.contains(r))
                .count() as i32
        }
        Role::CultistHunter => {
            if count(Role::Cultist) == 0 {
                1
            } else {
                7
            }
        }
        Role::Mason => {
            let masons = count(Role::Mason);
            if masons <= 1 { 1 } else { masons + 3 }
        }
        Role::Doppelganger => 2,
        Role::Cupid => 2,
        Role::Hunter => 6,
        Role::SerialKiller => 15,
        Role::Sorcerer => 2,
        Role::AlphaWolf => 12,
        Role::WolfCub => {
            let another_wolf_possible = [
                Role::AlphaWolf,
                Role::Wolf,
                Role::Lycan,
                Role::SnowWolf,
                Role::WildChild,
                Role::Doppelganger,
                Role::Cursed,
                Role::Traitor,
            ]
            .into_iter()
            .any(|role| all_roles.contains(&role));
            if another_wolf_possible { 12 } else { 10 }
        }
        Role::Blacksmith => 5,
        Role::ClumsyGuy => -1,
        Role::Mayor => 4,
        Role::Prince => 3,
        Role::WolfMan => 1,
        Role::Augur => 5,
        Role::Pacifist => 3,
        Role::WiseElder => 3,
        Role::Oracle => 4,
        Role::Sandman => 3,
        Role::Lycan => 10,
        Role::Thief => 0,
        Role::Troublemaker => 5,
        Role::Chemist => 0,
        Role::SnowWolf => 15,
        Role::GraveDigger => 5,
        Role::Arsonist => 8,
        Role::Spumpkin => 2,
        Role::Chef => 3,
        Role::Barkeep => 1 + count(Role::Villager),
    }
}

/// True if right now it's the specified date in any timezone on the world.
///
/// Port of `GameBalancing.IsDateAnywhere` using UTC now minus 11 hours, UTC
/// now, and UTC now plus 14 hours.
pub fn is_date_anywhere(day: u32, month: u32, year: Option<i32>, now: DateTime<Utc>) -> bool {
    let dates = [now - Duration::hours(11), now, now + Duration::hours(14)];
    dates.iter().any(|date| {
        date.day() == day
            && date.month() == month
            && year.is_none_or(|expected| date.year() == expected)
    })
}
