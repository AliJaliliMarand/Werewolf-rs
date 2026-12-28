use crate::config::GameConfig;
use crate::rng::GameRng;
use domain::{GameMode, GameState, GameTime, QuestionType, Role, Team};
use lang::{format_html, to_bold};
use serde::{Deserialize, Serialize};

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
pub struct Player {
    pub id: i64,
    pub name: String,
    pub username: Option<String>,
    pub role: Role,
    pub is_dead: bool,
    pub fled: bool,
    pub frozen: bool,
    pub drunk: bool,
    pub doused: bool,
    pub burning: bool,
    pub bitten: bool,
    pub bullet: u8,
    pub has_used_ability: bool,
    pub choice: i64,
    pub choice2: i64,
    pub votes: u32,
    pub voted_by: Vec<(i64, u32)>,
    pub revealed_mayor: bool,
    pub in_love: bool,
    pub lover_id: Option<i64>,
    pub first_lover: Option<i64>,
    pub role_model: Option<i64>,
    pub last_guarded: Option<i64>,
    pub non_vote: u32,
    pub won: bool,
    pub died_last_night: bool,
    pub killed_last_night: u32,
    pub current_question: Option<QuestionType>,
    pub correct_snooped: Vec<i64>,
    pub action_tracked: bool,
    pub day_cult: u32,
    pub dug_graves_last_night: u32,
    pub saw_roles: Vec<Role>,
    pub bar_visits: u32,
    pub buried_players: Vec<i64>,
    pub was_saved_last_night: bool,
    pub killed_by_role: Option<Role>,
    pub died_by_visiting_killer: bool,
    pub died_by_visiting_victim: bool,
    pub died_by_flee_or_idle: bool,
    pub hunter_shot_for_lynch: bool,
    pub visiting_same_night_count: u32,
    pub being_visited_same_night_count: u32,
    pub stumbled_grave: u32,
}

impl Player {
    pub fn new(id: i64, name: String, username: Option<String>) -> Self {
        Self {
            id,
            name,
            username,
            role: Role::Villager,
            is_dead: false,
            fled: false,
            frozen: false,
            drunk: false,
            doused: false,
            burning: false,
            bitten: false,
            bullet: 2,
            has_used_ability: false,
            choice: 0,
            choice2: 0,
            votes: 0,
            voted_by: Vec::new(),
            revealed_mayor: false,
            in_love: false,
            lover_id: None,
            first_lover: None,
            role_model: None,
            last_guarded: None,
            non_vote: 0,
            won: false,
            died_last_night: false,
            killed_last_night: 0,
            current_question: None,
            correct_snooped: Vec::new(),
            action_tracked: false,
            day_cult: 0,
            dug_graves_last_night: 0,
            saw_roles: Vec::new(),
            bar_visits: 0,
            buried_players: Vec::new(),
            was_saved_last_night: false,
            killed_by_role: None,
            died_by_visiting_killer: false,
            died_by_visiting_victim: false,
            died_by_flee_or_idle: false,
            hunter_shot_for_lynch: false,
            visiting_same_night_count: 0,
            being_visited_same_night_count: 0,
            stumbled_grave: 0,
        }
    }

    pub fn is_alive(&self) -> bool {
        !self.is_dead
    }

    /// Player name formatted as a clickable Telegram mention, matching C#
    /// `GetName()` (menu = false, dead = false).
    pub fn mention(&self) -> String {
        format!(
            "<a href=\"tg://user?id={}\">{}</a>",
            self.id,
            format_html(&self.name)
        )
    }

    /// Player name formatted like C# `GetName(dead: player.IsDead)`: alive
    /// players are mentions, dead players are bold.
    pub fn mention_or_bold(&self) -> String {
        if self.is_dead {
            to_bold(&self.name)
        } else {
            self.mention()
        }
    }

    pub fn is_wolf(&self) -> bool {
        is_wolf_role(self.role)
    }

    pub fn team(&self) -> Team {
        team_of_role(self.role)
    }
}

pub const WOLF_ROLES: [Role; 4] = [Role::Wolf, Role::AlphaWolf, Role::WolfCub, Role::Lycan];

pub fn is_wolf_role(role: Role) -> bool {
    matches!(
        role,
        Role::Wolf | Role::AlphaWolf | Role::WolfCub | Role::Lycan | Role::SnowWolf
    )
}

/// The four roles that act as the regular wolf pack (Snow Wolf acts separately).
pub fn is_pack_role(role: Role) -> bool {
    WOLF_ROLES.contains(&role)
}

pub fn team_of_role(role: Role) -> Team {
    match role {
        Role::Villager
        | Role::Cursed
        | Role::Drunk
        | Role::Beholder
        | Role::ApprenticeSeer
        | Role::Traitor
        | Role::Mason
        | Role::Hunter
        | Role::Mayor
        | Role::ClumsyGuy
        | Role::Prince
        | Role::WolfMan
        | Role::Pacifist
        | Role::WiseElder
        | Role::Blacksmith
        | Role::Troublemaker
        | Role::Fool
        | Role::Harlot
        | Role::CultistHunter
        | Role::Seer
        | Role::GuardianAngel
        | Role::WildChild
        | Role::Cupid
        | Role::Sandman
        | Role::Oracle
        | Role::Chemist
        | Role::Detective
        | Role::Gunner
        | Role::Spumpkin
        | Role::Augur
        | Role::GraveDigger
        | Role::Chef
        | Role::Barkeep => Team::Village,
        Role::Doppelganger | Role::Thief => Team::Thief,
        Role::Sorcerer
        | Role::Wolf
        | Role::AlphaWolf
        | Role::WolfCub
        | Role::Lycan
        | Role::SnowWolf => Team::Wolf,
        Role::Tanner => Team::Tanner,
        Role::Cultist => Team::Cult,
        Role::SerialKiller => Team::SerialKiller,
        Role::Arsonist => Team::Arsonist,
    }
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
pub struct Game {
    pub id: String,
    pub chat_id: i64,
    pub chat_title: String,
    pub mode: GameMode,
    pub state: GameState,
    pub time: GameTime,
    pub day: u32,
    pub players: Vec<Player>,
    pub config: GameConfig,
    pub rng: GameRng,
    /// Unix seconds at which the current stage expires.
    pub deadline: Option<i64>,
    pub started_at: i64,
    pub ended_at: Option<i64>,
    pub winner: Option<Team>,
    /// Pending double lynch from the Troublemaker.
    pub double_lynch: bool,
    /// 0 = no lynch running, 1 = first round, 2 = Troublemaker's second round.
    pub lynch_round: u8,
    /// The Pacifist has skipped the upcoming lynch.
    pub pacifist_skip: bool,
    /// The Sandman made everyone sleep through the upcoming night.
    pub sandman_sleep: bool,
    /// The Blacksmith disabled the wolves for the upcoming night.
    pub silver_spread: bool,
    /// A second Troublemaker lynch round is still owed for this day.
    pub pending_double_lynch: bool,
    /// Players that already extended the lobby timer.
    pub have_extended: Vec<i64>,
    /// Full role pool from `balance::balance` (used by the Augur).
    pub possible_roles: Vec<Role>,
    /// Monotonic phase token, useful for tracing alarms.
    pub phase_token: u64,
    /// The Wolf Cub died since the last night, giving the pack a second kill.
    pub wolf_cub_killed: bool,
    /// Timestamps used by the Grave Digger.
    pub last_grave: i64,
    pub second_last_grave: i64,
    /// Dead Hunters who still owe the village a final shot.
    pub hunter_shots: Vec<i64>,
    /// Dead players already dug up by the Grave Digger.
    pub dug_players: Vec<i64>,
    /// True while a phase is paused waiting for a dead Hunter's final shot.
    pub awaiting_hunter: bool,
}

impl Game {
    #[allow(clippy::too_many_arguments)]
    pub fn new(
        id: String,
        chat_id: i64,
        chat_title: String,
        mode: GameMode,
        config: GameConfig,
        rng: GameRng,
        now: i64,
    ) -> Self {
        let deadline = now + config.join_seconds;
        Self {
            id,
            chat_id,
            chat_title,
            mode,
            state: GameState::Joining,
            time: GameTime::Night,
            day: 0,
            players: Vec::new(),
            config,
            rng,
            deadline: Some(deadline),
            started_at: now,
            ended_at: None,
            winner: None,
            double_lynch: false,
            lynch_round: 0,
            pacifist_skip: false,
            sandman_sleep: false,
            silver_spread: false,
            pending_double_lynch: false,
            have_extended: Vec::new(),
            possible_roles: Vec::new(),
            phase_token: 0,
            wolf_cub_killed: false,
            last_grave: now,
            second_last_grave: now,
            hunter_shots: Vec::new(),
            dug_players: Vec::new(),
            awaiting_hunter: false,
        }
    }

    pub fn is_active(&self) -> bool {
        self.state != GameState::Dead
    }

    pub fn is_joining(&self) -> bool {
        self.state == GameState::Joining
    }

    pub fn player(&self, id: i64) -> Option<&Player> {
        self.players.iter().find(|player| player.id == id)
    }

    pub fn player_mut(&mut self, id: i64) -> Option<&mut Player> {
        self.players.iter_mut().find(|player| player.id == id)
    }

    pub fn alive_ids(&self) -> Vec<i64> {
        self.players
            .iter()
            .filter(|player| !player.is_dead)
            .map(|player| player.id)
            .collect()
    }

    pub fn alive_count(&self) -> usize {
        self.players.iter().filter(|player| !player.is_dead).count()
    }

    pub fn alive_wolves(&self) -> usize {
        self.players
            .iter()
            .filter(|player| !player.is_dead && player.is_wolf())
            .count()
    }

    pub fn alive_players_by_role(&self, role: Role) -> Vec<i64> {
        self.players
            .iter()
            .filter(|player| !player.is_dead && player.role == role)
            .map(|player| player.id)
            .collect()
    }

    pub fn player_name(&self, id: i64) -> String {
        self.player(id)
            .map(|player| player.name.clone())
            .unwrap_or_else(|| format!("Player {id}"))
    }

    /// Clickable mention for a player id, matching C# `GetName()`.
    pub fn player_mention(&self, id: i64) -> String {
        self.player(id)
            .map(Player::mention)
            .unwrap_or_else(|| format_html(&format!("Player {id}")))
    }

    /// Mention for living players, bold for dead players (C# player list).
    pub fn player_mention_or_bold(&self, id: i64) -> String {
        self.player(id)
            .map(Player::mention_or_bold)
            .unwrap_or_else(|| format_html(&format!("Player {id}")))
    }

    pub fn add_player(&mut self, id: i64, name: String, username: Option<String>) {
        if !self.players.iter().any(|player| player.id == id) {
            self.players.push(Player::new(id, name, username));
        }
    }

    pub fn has_living_role(&self, role: Role) -> bool {
        self.players
            .iter()
            .any(|player| !player.is_dead && player.role == role)
    }

    pub fn living_role_ids(&self, role: Role) -> Vec<i64> {
        self.players
            .iter()
            .filter(|player| !player.is_dead && player.role == role)
            .map(|player| player.id)
            .collect()
    }

    pub fn alive_idle_targets(&self) -> Vec<i64> {
        self.players
            .iter()
            .filter(|player| !player.is_dead && !player.fled)
            .map(|player| player.id)
            .collect()
    }

    pub fn dead_wolf_cub(&self) -> bool {
        self.players
            .iter()
            .any(|player| player.is_dead && player.role == Role::WolfCub)
    }
}
