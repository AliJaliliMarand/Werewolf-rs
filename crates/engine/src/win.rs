use crate::combat::TransformMethod;
use crate::config::MediaSituation;
use crate::effect::Effect;
use crate::engine::Engine;
use crate::state::{Game, is_wolf_role, team_of_role};
use domain::{Role, Team};

const HUNTER_KILL_WOLF_CHANCE: u32 = 30;

impl Engine {
    /// Port of `Werewolf.CheckForGameEnd`. Returns `true` when the game ended
    /// (state is now `Dead` and all end messages have been pushed).
    pub(crate) fn check_for_game_end(
        &self,
        game: &mut Game,
        check_bitten: bool,
        now: i64,
        effects: &mut Vec<Effect>,
    ) -> bool {
        if game.state != domain::GameState::Running {
            return true;
        }
        if game.players.iter().all(|player| player.is_dead) && game.players.is_empty() {
            return self.end_game(game, Team::NoOne, now, effects);
        }

        let alive: Vec<i64> = game.alive_ids();

        // Promote a lone Snow Wolf or Traitor when no regular wolf remains.
        let any_wolf = alive
            .iter()
            .any(|id| game.player(*id).is_some_and(|p| is_pack_role_check(p.role)));
        if !any_wolf {
            let snowwolf = alive
                .iter()
                .copied()
                .find(|id| game.player(*id).is_some_and(|p| p.role == Role::SnowWolf));
            if let Some(id) = snowwolf {
                if !check_bitten
                    || alive
                        .iter()
                        .all(|id| !game.player(*id).is_some_and(|p| p.bitten))
                {
                    if let Some(player) = game.player_mut(id) {
                        player.role = Role::Wolf;
                    }
                    let text = self.say(game, "SnowWolfTurnWolf", &[]);
                    effects.push(Effect::send(id, text));
                } else {
                    return false;
                }
            } else {
                let traitor = alive
                    .iter()
                    .copied()
                    .find(|id| game.player(*id).is_some_and(|p| p.role == Role::Traitor));
                if let Some(id) = traitor {
                    if !check_bitten
                        || alive
                            .iter()
                            .all(|id| !game.player(*id).is_some_and(|p| p.bitten))
                    {
                        self.transform(
                            game,
                            id,
                            Role::Wolf,
                            TransformMethod::Traitor,
                            None,
                            None,
                            None,
                            None,
                            effects,
                        );
                    } else {
                        return false;
                    }
                }
            }
        }

        let alive: Vec<i64> = game.alive_ids();
        match alive.len() {
            0 => return self.end_game(game, Team::NoOne, now, effects),
            1 => {
                let role = game
                    .player(alive[0])
                    .map(|p| p.role)
                    .unwrap_or(Role::Villager);
                let team = if matches!(
                    role,
                    Role::Tanner | Role::Sorcerer | Role::Thief | Role::Doppelganger
                ) {
                    Team::NoOne
                } else {
                    team_of_role(role)
                };
                return self.end_game(game, team, now, effects);
            }
            2 => {
                let players: Vec<_> = alive
                    .iter()
                    .filter_map(|id| game.player(*id).cloned())
                    .collect();
                if players.iter().all(|p| p.in_love) {
                    return self.end_game(game, Team::Lovers, now, effects);
                }
                if players.iter().all(|p| {
                    matches!(
                        p.role,
                        Role::Sorcerer | Role::Tanner | Role::Thief | Role::Doppelganger
                    )
                }) {
                    return self.end_game(game, Team::NoOne, now, effects);
                }
                if players.iter().any(|p| p.role == Role::Hunter) {
                    let hunter = players.iter().find(|p| p.role == Role::Hunter);
                    let other = players.iter().find(|p| p.role != Role::Hunter);
                    if let (Some(hunter), Some(other)) = (hunter, other) {
                        if other.role == Role::SerialKiller {
                            return self.end_game(game, Team::SKHunter, now, effects);
                        }
                        if is_wolf_role(other.role) {
                            if game.rng.chance(HUNTER_KILL_WOLF_CHANCE) {
                                let hunter_name = hunter.mention();
                                let other_name = other.mention();
                                let text = self.say(
                                    game,
                                    "HunterKillsWolfEnd",
                                    &[&hunter_name, &other_name],
                                );
                                effects.push(Effect::send(game.chat_id, text));
                                self.kill_player(
                                    game,
                                    other.id,
                                    Some(domain::KillMethod::HunterShot),
                                    &[hunter.id],
                                    false,
                                    false,
                                    false,
                                    Some(Role::Hunter),
                                    true,
                                    &[],
                                    effects,
                                );
                                return self.end_game(game, Team::Village, now, effects);
                            } else {
                                let hunter_name = hunter.mention();
                                let other_name = other.mention();
                                let text = self.say(
                                    game,
                                    "WolfKillsHunterEnd",
                                    &[&hunter_name, &other_name],
                                );
                                effects.push(Effect::send(game.chat_id, text));
                                self.kill_player(
                                    game,
                                    hunter.id,
                                    Some(domain::KillMethod::Eat),
                                    &[other.id],
                                    false,
                                    false,
                                    false,
                                    Some(other.role),
                                    false,
                                    &[],
                                    effects,
                                );
                                return self.end_game(game, Team::Wolf, now, effects);
                            }
                        }
                    }
                }
                if players.iter().any(|p| p.role == Role::SerialKiller) {
                    return self.end_game(game, Team::SerialKiller, now, effects);
                }
                if players.iter().any(|p| p.role == Role::Arsonist)
                    && !players
                        .iter()
                        .any(|p| p.role == Role::Gunner && p.bullet > 0)
                {
                    return self.end_game(game, Team::Arsonist, now, effects);
                }
                if players.iter().any(|p| p.role == Role::Cultist) {
                    let cultist = players.iter().find(|p| p.role == Role::Cultist);
                    let other = players.iter().find(|p| p.role != Role::Cultist);
                    if let (Some(cultist), Some(other)) = (cultist, other) {
                        if matches!(
                            other.role,
                            Role::Wolf
                                | Role::WolfCub
                                | Role::AlphaWolf
                                | Role::Lycan
                                | Role::SnowWolf
                        ) {
                            return self.end_game(game, Team::Wolf, now, effects);
                        }
                        if other.role == Role::CultistHunter {
                            let cultist_name = cultist.mention();
                            let other_name = other.mention();
                            let text =
                                self.say(game, "CHKillsCultistEnd", &[&cultist_name, &other_name]);
                            effects.push(Effect::send(game.chat_id, text));
                            return self.end_game(game, Team::Village, now, effects);
                        }
                        if !matches!(other.role, Role::Doppelganger | Role::Thief) {
                            let other_id = other.id;
                            self.transform(
                                game,
                                other_id,
                                Role::Cultist,
                                TransformMethod::AutoConvertToCult,
                                None,
                                None,
                                None,
                                None,
                                effects,
                            );
                        }
                        return self.end_game(game, Team::Cult, now, effects);
                    }
                }
            }
            3 => {
                let all_no_one = alive.iter().all(|id| {
                    game.player(*id).is_some_and(|p| {
                        matches!(p.role, Role::Sorcerer | Role::Thief | Role::Doppelganger)
                    })
                });
                if all_no_one {
                    return self.end_game(game, Team::NoOne, now, effects);
                }
            }
            _ => {}
        }

        let alive: Vec<_> = alive
            .iter()
            .filter_map(|id| game.player(*id).cloned())
            .collect();
        if alive
            .iter()
            .any(|p| team_of_role(p.role) == Team::SerialKiller)
        {
            return false;
        }
        if alive.iter().any(|p| team_of_role(p.role) == Team::Arsonist) {
            return false;
        }
        if alive.iter().all(|p| team_of_role(p.role) == Team::Cult) {
            return self.end_game(game, Team::Cult, now, effects);
        }

        let wolves: Vec<_> = alive.iter().filter(|p| is_wolf_role(p.role)).collect();
        let others: Vec<_> = alive.iter().filter(|p| !is_wolf_role(p.role)).collect();
        if wolves.len() >= others.len() {
            if alive.iter().any(|p| p.role == Role::Gunner && p.bullet > 0) {
                let gunnermakesdifference = wolves.len() == others.len()
                    || (wolves.len() == others.len() + 1
                        && wolves.iter().filter(|p| p.in_love).count() == 2);
                if gunnermakesdifference {
                    return false;
                }
            }
            return self.end_game(game, Team::Wolf, now, effects);
        }

        let villagers_only = alive.iter().all(|p| {
            !is_wolf_role(p.role)
                && !matches!(p.role, Role::Cultist | Role::SerialKiller | Role::Arsonist)
        });
        if villagers_only && (!check_bitten || alive.iter().all(|p| !p.bitten)) {
            return self.end_game(game, Team::Village, now, effects);
        }
        false
    }

    /// Simplified port of `DoGameEnd`: determines winners, closes the game and
    /// queues the result messages and scoreboard.
    pub(crate) fn end_game(
        &self,
        game: &mut Game,
        team: Team,
        now: i64,
        effects: &mut Vec<Effect>,
    ) -> bool {
        if game.state != domain::GameState::Running {
            return true;
        }
        game.state = domain::GameState::Dead;
        game.ended_at = Some(now);
        game.winner = Some(team);
        game.deadline = None;
        game.phase_token = game.phase_token.wrapping_add(1);
        effects.push(Effect::ClearAlarm);

        let players_snapshot = game.players.clone();
        if team == Team::Lovers {
            for player in players_snapshot.iter().filter(|p| p.in_love) {
                if let Some(target) = game.player_mut(player.id) {
                    target.won = true;
                }
            }
        } else {
            let mut winner_ids: Vec<i64> = Vec::new();
            for player in &players_snapshot {
                if team_of_role(player.role) != team {
                    continue;
                }
                if matches!(team, Team::SerialKiller | Team::Arsonist) && player.is_dead {
                    continue;
                }
                if team == Team::Tanner && !player.died_last_night {
                    continue;
                }
                winner_ids.push(player.id);
            }
            // Lovers of winners also win.
            let extra: Vec<i64> = winner_ids
                .iter()
                .filter_map(|id| {
                    game.player(*id)
                        .and_then(|player| player.in_love.then_some(player.lover_id).flatten())
                })
                .collect();
            winner_ids.extend(extra);
            winner_ids.sort_unstable();
            winner_ids.dedup();
            for id in winner_ids {
                if let Some(player) = game.player_mut(id) {
                    player.won = true;
                }
            }
        }

        // Special death messages for the NoOne ending.
        let mut death_message = String::new();
        if team == Team::NoOne {
            let alive: Vec<_> = players_snapshot
                .iter()
                .filter(|player| !player.is_dead)
                .cloned()
                .collect();
            match alive.len() {
                3 => {
                    let roles: Vec<Role> = alive.iter().map(|p| p.role).collect();
                    if roles.contains(&Role::Sorcerer)
                        && roles.contains(&Role::Thief)
                        && roles.contains(&Role::Doppelganger)
                    {
                        let sorc = alive.iter().find(|p| p.role == Role::Sorcerer).unwrap();
                        let dg = alive.iter().find(|p| p.role == Role::Doppelganger).unwrap();
                        let thief = alive.iter().find(|p| p.role == Role::Thief).unwrap();
                        death_message.push_str(&self.say(game, "SorcererEnd", &[&sorc.mention()]));
                        death_message.push_str("\n\n");
                        death_message.push_str(&self.say(
                            game,
                            "DoppelgangerEnd",
                            &[&dg.mention()],
                        ));
                        death_message.push_str("\n\n");
                        death_message.push_str(&self.say(game, "ThiefEnd", &[&thief.mention()]));
                    }
                }
                2 => {
                    let tanner = alive.iter().find(|p| p.role == Role::Tanner);
                    let other = alive.iter().find(|p| p.role != Role::Tanner);
                    if let (Some(tanner), Some(other)) = (tanner, other)
                        && matches!(
                            other.role,
                            Role::Sorcerer | Role::Thief | Role::Doppelganger
                        )
                    {
                        death_message.push_str(&self.say(game, "TannerEnd", &[&tanner.mention()]));
                        let key = format!("{}End", other.role.as_str());
                        death_message.push('\n');
                        death_message.push_str(&self.say(game, &key, &[&other.mention()]));
                    }
                }
                1 => {
                    let last = &alive[0];
                    let key = if last.role == Role::Tanner {
                        "TannerEnd"
                    } else {
                        match last.role {
                            Role::Sorcerer => "SorcererEnd",
                            Role::Thief => "ThiefEnd",
                            Role::Doppelganger => "DoppelgangerEnd",
                            _ => "",
                        }
                    };
                    if !key.is_empty() {
                        death_message.push_str(&self.say(game, key, &[&last.mention()]));
                    }
                }
                _ => {}
            }
        }
        if !death_message.is_empty() {
            effects.push(Effect::send(game.chat_id, death_message));
        }

        let mut main_message = String::new();
        let win_situation;
        match team {
            Team::NoOne => {
                win_situation = MediaSituation::NoWinner;
                main_message.push_str(&self.say(game, "NoWinner", &[]));
            }
            Team::Wolf => {
                win_situation = MediaSituation::WinWolves;
                let wolf_count = players_snapshot
                    .iter()
                    .filter(|player| !player.is_dead && is_wolf_role(player.role))
                    .count();
                let key = if wolf_count > 1 {
                    "WolvesWin"
                } else {
                    "WolfWins"
                };
                main_message.push_str(&self.say(game, key, &[]));
            }
            Team::Tanner => {
                win_situation = MediaSituation::WinTanner;
                main_message.push_str(&self.say(game, "TannerWins", &[]));
            }
            Team::Arsonist => {
                win_situation = MediaSituation::WinArsonist;
                let alive: Vec<_> = players_snapshot
                    .iter()
                    .filter(|player| !player.is_dead)
                    .cloned()
                    .collect();
                if alive.len() > 1
                    && let (Some(arsonist), Some(other)) = (
                        alive.iter().find(|p| p.role == Role::Arsonist),
                        alive.iter().find(|p| p.role != Role::Arsonist),
                    )
                {
                    let text = self.say(
                        game,
                        "ArsonistWinsOverpower",
                        &[&arsonist.mention(), &other.mention()],
                    );
                    effects.push(Effect::send(game.chat_id, text));
                    let arsonist_id = arsonist.id;
                    let other_id = other.id;
                    self.kill_player(
                        game,
                        other_id,
                        Some(domain::KillMethod::Burn),
                        &[arsonist_id],
                        false,
                        false,
                        false,
                        Some(Role::Arsonist),
                        false,
                        &[],
                        effects,
                    );
                }
                main_message.push_str(&self.say(game, "ArsonistWins", &[]));
            }
            Team::Cult => {
                win_situation = MediaSituation::WinCult;
                main_message.push_str(&self.say(game, "CultWins", &[]));
            }
            Team::SerialKiller => {
                win_situation = MediaSituation::WinSerialKiller;
                let alive: Vec<_> = players_snapshot
                    .iter()
                    .filter(|player| !player.is_dead)
                    .cloned()
                    .collect();
                if alive.len() > 1
                    && let (Some(sk), Some(other)) = (
                        alive.iter().find(|p| p.role == Role::SerialKiller),
                        alive.iter().find(|p| p.role != Role::SerialKiller),
                    )
                {
                    let text = self.say(
                        game,
                        "SerialKillerWinsOverpower",
                        &[&sk.mention(), &other.mention()],
                    );
                    effects.push(Effect::send(game.chat_id, text));
                    let sk_id = sk.id;
                    let other_id = other.id;
                    self.kill_player(
                        game,
                        other_id,
                        Some(domain::KillMethod::SerialKilled),
                        &[sk_id],
                        false,
                        false,
                        false,
                        Some(Role::SerialKiller),
                        false,
                        &[],
                        effects,
                    );
                }
                main_message.push_str(&self.say(game, "SerialKillerWins", &[]));
            }
            Team::Lovers => {
                win_situation = MediaSituation::WinLovers;
                main_message.push_str(&self.say(game, "LoversWin", &[]));
            }
            Team::SKHunter => {
                win_situation = MediaSituation::NoWinner;
                let hunter = players_snapshot
                    .iter()
                    .find(|p| !p.is_dead && p.role != Role::SerialKiller);
                let sk = players_snapshot
                    .iter()
                    .find(|p| !p.is_dead && p.role == Role::SerialKiller);
                if let (Some(hunter), Some(sk)) = (hunter, sk) {
                    let text = self.say(game, "SKHunterEnd", &[&sk.mention(), &hunter.mention()]);
                    effects.push(Effect::send(game.chat_id, text));
                }
                main_message.push_str(&self.say(game, "NoWinner", &[]));
            }
            Team::Village | Team::Neutral | Team::Thief => {
                win_situation = MediaSituation::WinVillage;
                main_message.push_str(&self.say(game, "VillageWins", &[]));
            }
        }
        let chat_id = game.chat_id;
        self.send_with_situation(game, effects, chat_id, win_situation, main_message);

        let won_label = self.say(game, "Won", &[]);
        let lost_label = self.say(game, "Lost", &[]);
        let display_roles = game.config.show_roles_end;
        let mut summary = match display_roles {
            crate::config::ShowRolesEnd::None | crate::config::ShowRolesEnd::All => {
                let alive = game.alive_count();
                let total = game.players.len();
                let alive_label = self.say(game, "PlayersAlive", &[]);
                format!("{alive_label}: {alive} / {total}")
            }
            crate::config::ShowRolesEnd::Living => self.say(game, "RemainingPlayersEnd", &[]),
        };
        match display_roles {
            crate::config::ShowRolesEnd::None => {
                for player in &game.players {
                    summary.push('\n');
                    summary.push_str(&player.mention());
                }
            }
            crate::config::ShowRolesEnd::Living => {
                let summary_players: Vec<_> = game
                    .players
                    .iter()
                    .filter(|player| !player.is_dead)
                    .cloned()
                    .collect();
                for player in &summary_players {
                    let role_desc =
                        crate::menu::role_description(&self.locale, &mut game.rng, player.role);
                    let team_key = format!("{}TeamEnd", team_of_role(player.role).as_str());
                    let team_label = self.say(game, &team_key, &[]);
                    let heart = if player.in_love { "❤️" } else { "" };
                    let status = if player.won { &won_label } else { &lost_label };
                    summary.push_str(&format!(
                        "\n{}: {} {} {} {}",
                        player.mention(),
                        role_desc,
                        team_label,
                        heart,
                        status
                    ));
                }
            }
            crate::config::ShowRolesEnd::All => {
                let ran_away = self.say(game, "RanAway", &[]);
                let dead = self.say(game, "Dead", &[]);
                let alive = self.say(game, "Alive", &[]);
                for player in &game.players {
                    let role_desc =
                        crate::menu::role_description(&self.locale, &mut game.rng, player.role);
                    let status = if player.is_dead {
                        if player.fled { &ran_away } else { &dead }
                    } else {
                        &alive
                    };
                    let heart = if player.in_love { "❤️" } else { "" };
                    let result = if player.won { &won_label } else { &lost_label };
                    summary.push_str(&format!(
                        "\n{}: {} - {} {} {}",
                        player.mention(),
                        status,
                        role_desc,
                        heart,
                        result
                    ));
                }
            }
        }
        if let Some(ended_at) = game.ended_at {
            let elapsed = (ended_at - game.started_at).max(0);
            let time = format!(
                "{:02}:{:02}:{:02}",
                elapsed / 3600,
                (elapsed % 3600) / 60,
                elapsed % 60
            );
            let end_time = self.say(game, "EndTime", &[&time]);
            summary.push('\n');
            summary.push_str(&end_time);
        }
        effects.push(Effect::send(game.chat_id, summary));
        true
    }
}

fn is_pack_role_check(role: Role) -> bool {
    matches!(
        role,
        Role::Wolf | Role::AlphaWolf | Role::WolfCub | Role::Lycan
    )
}

pub(crate) fn check_for_game_end(
    engine: &Engine,
    game: &mut Game,
    check_bitten: bool,
    now: i64,
    effects: &mut Vec<Effect>,
) -> bool {
    engine.check_for_game_end(game, check_bitten, now, effects)
}

pub(crate) fn end_game(
    engine: &Engine,
    game: &mut Game,
    team: Team,
    now: i64,
    effects: &mut Vec<Effect>,
) -> bool {
    engine.end_game(game, team, now, effects)
}
