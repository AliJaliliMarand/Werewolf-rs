use crate::config::GameConfig;
use crate::effect::Effect;
use crate::engine::CallbackEvent;
use crate::engine::{Engine, new_game_id, next_phase_token};
use crate::menu::{self, role_description, role_info_text};
use crate::phases;
use crate::rng::{GameRng, seed_from_game};
use crate::state::{Game, is_wolf_role};
use crate::win;
use domain::{GameMode, GameState, GameTime, GroupConfig, KillMethod, Role};
use lang::to_bold;

pub(crate) fn create_lobby(
    chat_id: &i64,
    chat_title: &str,
    mode: GameMode,
    config: GameConfig,
    _creator_name: &str,
    now: i64,
) -> Game {
    let seed = seed_from_game(&format!("{chat_id}:{now}:lobby"), *chat_id, now);
    let id = new_game_id(*chat_id, now, 0x5eed);
    let mut game = Game::new(
        id,
        *chat_id,
        chat_title.to_owned(),
        mode,
        config,
        GameRng::new(seed),
        now,
    );
    game.phase_token = game.phase_token.wrapping_add(1);
    game
}

pub(crate) fn handle_join(
    engine: &Engine,
    game: &mut Game,
    game_id: &str,
    event: &CallbackEvent,
    now: i64,
) -> Vec<Effect> {
    let mut effects = Vec::new();
    engine.answer(&mut effects, &event.callback_id, None, false);

    if game.id != game_id || !game.is_joining() {
        if !game.is_joining() {
            let text = engine.say(game, "NoJoinGameRunning", &[]);
            effects.push(Effect::send(event.user_id, text));
        }
        return effects;
    }

    if game.players.iter().any(|player| player.id == event.user_id) {
        let text = engine.say(game, "AlreadyJoined", &[]);
        effects.push(Effect::send(event.user_id, text));
        return effects;
    }

    let name = event.user_name.trim().to_owned();
    let skip = engine.say(game, "Skip", &[]);
    let lower = name.to_lowercase();
    if name.is_empty() || name.starts_with('/') || lower == "skip" || lower == skip.to_lowercase() {
        let who = event
            .username
            .as_deref()
            .map(|username| format!("@{username}"))
            .unwrap_or_else(|| name.clone());
        let text = engine.say(game, "ChangeNameToJoin", &[&who]);
        effects.push(Effect::send(event.user_id, text));
        return effects;
    }

    if let Some(existing) = game.players.iter().find(|player| player.name == name) {
        let username = event.username.clone().unwrap_or_default();
        let existing_mention = existing.mention();
        let text = engine.say(game, "NameExists", &[&existing_mention, &username]);
        effects.push(Effect::send(event.user_id, text));
        return effects;
    }

    if game.players.len() >= game.config.max_players {
        let text = engine.say(game, "PlayerLimitReached", &[]);
        effects.push(Effect::send(event.user_id, text));
        return effects;
    }

    game.add_player(event.user_id, name.clone(), event.username.clone());

    let title = menu::html_name(&game.chat_title);
    let joined_pm = engine.say(game, "YouJoined", &[&title]);
    effects.push(Effect::send(event.user_id, joined_pm));

    let count = game.players.len().to_string();
    let min = game.config.min_players.to_string();
    let max = game.config.max_players.to_string();
    let show_ids = game.config.group().contains(GroupConfig::SHOW_IDS);
    let joined_mention = game.player_mention(event.user_id);
    let display_name = if show_ids {
        format!("{joined_mention} (ID: <code>{}</code>)", event.user_id)
    } else {
        joined_mention
    };
    let joined_group = engine.say(game, "PlayerJoined", &[&display_name, &count, &min, &max]);
    effects.push(Effect::send(game.chat_id, joined_group));

    // New joins give the lobby a little more breathing room, clamped to the
    // maximum join window.
    if let Some(deadline) = game.deadline {
        let upper = game.started_at + game.config.max_join_seconds;
        let new_deadline = (deadline + 30).min(upper);
        if new_deadline != deadline {
            let token = next_phase_token(game);
            game.deadline = Some(new_deadline);
            effects.push(Effect::SetAlarm { at: new_deadline });
            let _ = token;
        }
    }

    if game.players.len() >= game.config.max_players {
        effects.extend(start_game(engine, game, now));
    }

    effects
}

pub(crate) fn start_game(engine: &Engine, game: &mut Game, now: i64) -> Vec<Effect> {
    if !game.is_joining() {
        return Vec::new();
    }
    let mut effects = Vec::new();

    if game.players.len() < game.config.min_players {
        let text = engine.say(game, "NotEnoughPlayers", &[]);
        effects.push(Effect::send(game.chat_id, text));
        game.state = GameState::Dead;
        game.ended_at = Some(now);
        game.deadline = None;
        game.phase_token = game.phase_token.wrapping_add(1);
        effects.push(Effect::ClearAlarm);
        return effects;
    }

    let starting = engine.say(game, "StartingGameWait", &[]);
    effects.push(Effect::send(game.chat_id, starting));

    let timestamp = chrono::DateTime::from_timestamp(now, 0).unwrap_or_else(chrono::Utc::now);
    let balance_result = balance::balance(
        game.config.role_set(),
        game.players.len(),
        game.mode == GameMode::Chaos,
        game.config.burning_overkill(),
        false,
        &mut game.rng,
        timestamp,
    );

    let result = match balance_result {
        Ok(result) => result,
        Err(error) => {
            effects.push(Effect::send(game.chat_id, error.to_string()));
            game.state = GameState::Dead;
            game.ended_at = Some(now);
            game.deadline = None;
            game.phase_token = game.phase_token.wrapping_add(1);
            effects.push(Effect::ClearAlarm);
            return effects;
        }
    };

    {
        let Game {
            rng,
            players,
            possible_roles,
            ..
        } = game;
        for _ in 0..5 {
            rng.shuffle(players);
        }
        let mut roles = result.roles;
        for _ in 0..2 {
            rng.shuffle(&mut roles);
        }
        for (index, player) in players.iter_mut().enumerate() {
            if let Some(role) = roles.get(index) {
                player.role = *role;
            }
        }
        *possible_roles = result.possible_roles;
    }

    game.state = GameState::Running;
    game.time = GameTime::Night;
    game.day = 1;
    game.started_at = now;
    game.deadline = None;
    game.ended_at = None;
    game.winner = None;
    game.double_lynch = false;
    game.lynch_round = 0;
    game.pacifist_skip = false;
    game.sandman_sleep = false;
    game.silver_spread = false;
    game.pending_double_lynch = false;

    send_role_notifications(engine, game, &mut effects);
    phases::start_night(engine, game, now, &mut effects);
    effects
}

fn send_role_notifications(engine: &Engine, game: &mut Game, effects: &mut Vec<Effect>) {
    let ids: Vec<i64> = game.players.iter().map(|player| player.id).collect();
    for id in ids {
        let info = role_info_for_player(engine, game, id);
        if !info.is_empty() {
            effects.push(Effect::send(id, info));
        }
    }
}

pub(crate) fn role_info_for_player(engine: &Engine, game: &mut Game, player_id: i64) -> String {
    let Some(role) = game.player(player_id).map(|player| player.role) else {
        return String::new();
    };
    let thief_full = game.config.group().contains(GroupConfig::THIEF_FULL);
    let alive_names = |game: &Game, filter: &dyn Fn(Role) -> bool| -> Vec<String> {
        game.players
            .iter()
            .filter(|player| !player.is_dead && filter(player.role))
            .map(|player| player.mention())
            .collect()
    };

    match role {
        Role::Beholder => {
            let mut msg = engine.say(game, "RoleInfoBeholder", &[]);
            if let Some(seer) = game
                .players
                .iter()
                .find(|player| !player.is_dead && player.role == Role::Seer)
                .map(|player| player.mention())
            {
                msg.push_str(&engine.say(game, "BeholderSeer", &[&seer]));
            } else {
                msg.push_str("  ");
                msg.push_str(&engine.say(game, "NoSeer", &[]));
            }
            msg
        }
        Role::Mason => {
            let mut msg = engine.say(game, "RoleInfoMason", &[]);
            let masons = alive_names(game, &|r| r == Role::Mason);
            if masons.len() > 1 {
                let list = masons.join(", ");
                msg.push(' ');
                msg.push_str(engine.say(game, "MasonTeam", &[&list]).trim());
            }
            msg
        }
        Role::Doppelganger => role_info_text(&engine.locale, &mut game.rng, role),
        Role::Thief => {
            let key = if thief_full {
                "RoleInfoThiefFull"
            } else {
                "RoleInfoThief"
            };
            engine.say(game, key, &[])
        }
        Role::Wolf | Role::WolfCub | Role::AlphaWolf | Role::Lycan | Role::SnowWolf => {
            let key = format!("RoleInfo{}", role.as_str());
            let mut msg = engine.say(game, &key, &[]);
            let wolves = alive_names(game, &|r| is_wolf_role(r));
            if wolves.len() > 1 {
                let snow = game
                    .players
                    .iter()
                    .find(|player| !player.is_dead && player.role == Role::SnowWolf)
                    .map(|player| (player.id, player.mention()));
                if let Some((snow_id, snow_name)) = snow {
                    let pack: Vec<String> = game
                        .players
                        .iter()
                        .filter(|player| {
                            !player.is_dead && is_wolf_role(player.role) && player.id != snow_id
                        })
                        .map(|player| player.mention())
                        .collect();
                    if !pack.is_empty() {
                        let list = pack.join(", ");
                        msg.push(' ');
                        msg.push_str(&engine.say(game, "WolfPackSnowList", &[&list, &snow_name]));
                    }
                } else {
                    let list = wolves.join(", ");
                    msg.push(' ');
                    msg.push_str(&engine.say(game, "WolfPackList", &[&list]));
                }
            }
            msg
        }
        Role::Cultist => {
            let mut msg = engine.say(game, "RoleInfoCultist", &[]);
            let cultists = alive_names(game, &|r| r == Role::Cultist);
            if cultists.len() > 1 {
                let list = cultists.join(", ");
                msg.push(' ');
                msg.push_str(&engine.say(game, "CultistsList", &[&list]));
            }
            msg
        }
        _ => role_info_text(&engine.locale, &mut game.rng, role),
    }
}

pub(crate) fn send_player_list(engine: &Engine, game: &mut Game, effects: &mut Vec<Effect>) {
    let alive = game.alive_count();
    let total = game.players.len();
    let header = engine.say(game, "PlayersAlive", &[]);
    let mut msg = format!("{header}: {alive}/{total}");
    let show_roles = game.config.show_roles_death();
    let dead_label = engine.say(game, "Dead", &[]);
    let fled_label = engine.say(game, "RanAway", &[]);
    let alive_label = engine.say(game, "Alive", &[]);

    for player in game.players.iter().filter(|player| player.is_dead) {
        let status = if player.fled {
            fled_label.clone()
        } else {
            dead_label.clone()
        };
        let name = player.mention_or_bold();
        if show_roles {
            let desc = role_description(&engine.locale, &mut game.rng, player.role);
            msg.push_str(&format!("\n{name}: {status} - {desc}"));
        } else {
            msg.push_str(&format!("\n{name}: {status}"));
        }
    }
    for player in game.players.iter().filter(|player| !player.is_dead) {
        let name = player.mention_or_bold();
        msg.push_str(&format!("\n{name}: {alive_label}"));
    }
    effects.push(Effect::send(game.chat_id, msg));
}

pub(crate) fn flee_player(
    engine: &Engine,
    game: &mut Game,
    user_id: i64,
    _user_name: &str,
    now: i64,
    effects: &mut Vec<Effect>,
) {
    let Some(player) = game.player(user_id).cloned() else {
        let text = engine.say(game, "NotPlaying", &[]);
        effects.push(Effect::send(game.chat_id, text));
        return;
    };
    if player.is_dead {
        let text = engine.say(game, "DeadFlee", &[]);
        effects.push(Effect::send(game.chat_id, text));
        return;
    }
    if game.state == GameState::Running && !game.config.allow_flee() {
        let text = engine.say(game, "FleeDisabled", &[]);
        effects.push(Effect::send(game.chat_id, text));
        return;
    }

    let flee_text = engine.say(game, "Flee", &[&player.mention()]);
    effects.push(Effect::send(game.chat_id, flee_text));

    if game.is_joining() {
        game.players.retain(|candidate| candidate.id != user_id);
        let count = to_bold(&game.players.len().to_string());
        let text = engine.say(game, "CountPlayersRemain", &[&count]);
        effects.push(Effect::send(game.chat_id, text));
        return;
    }

    if game.state == GameState::Running {
        engine.kill_player(
            game,
            user_id,
            Some(KillMethod::Flee),
            &[user_id],
            false,
            false,
            false,
            None,
            false,
            &[],
            effects,
        );
        if let Some(fled) = game.player_mut(user_id) {
            fled.fled = true;
        }
        if game.config.show_roles_death() {
            let role = player.role;
            let desc = role_description(&engine.locale, &mut game.rng, role);
            let name = player.mention();
            let text = engine.say(game, "PlayerRoleWas", &[&name, &desc]);
            effects.push(Effect::send(game.chat_id, text));
        }
        engine.check_role_changes(game, false, effects);
        win::check_for_game_end(engine, game, false, now, effects);
    }
}

pub(crate) fn extend_time(
    engine: &Engine,
    game: &mut Game,
    user_id: i64,
    admin: bool,
    seconds: i64,
    now: i64,
    effects: &mut Vec<Effect>,
) {
    if !game.is_joining() {
        return;
    }
    if !admin && game.player(user_id).is_none() {
        let text = engine.say(game, "NotPlaying", &[]);
        effects.push(Effect::send(game.chat_id, text));
        return;
    }
    if !admin && !game.config.allow_extend() {
        let text = engine.say(game, "GroupAdminOnly", &[]);
        effects.push(Effect::send(game.chat_id, text));
        return;
    }
    if seconds < 0 && !admin {
        let text = engine.say(game, "GroupAdminOnly", &[]);
        effects.push(Effect::send(game.chat_id, text));
        return;
    }
    if !admin && game.have_extended.contains(&user_id) {
        let text = engine.say(game, "CantExtend", &[]);
        effects.push(Effect::send(game.chat_id, text));
        return;
    }
    if !admin {
        game.have_extended.push(user_id);
    }

    let max_extend = game.config.max_extend_seconds.max(0);
    let clamped = if seconds > max_extend {
        max_extend
    } else if seconds < -max_extend {
        -max_extend
    } else {
        seconds
    };
    let base = game
        .deadline
        .unwrap_or(game.started_at + game.config.join_seconds);
    let lower = game.started_at;
    let upper = game.started_at + game.config.max_join_seconds;
    let new_deadline = (base + clamped).clamp(lower, upper);
    let token = next_phase_token(game);
    game.deadline = Some(new_deadline);
    effects.push(Effect::SetAlarm { at: new_deadline });
    let _ = token;

    let remaining = (new_deadline - now).max(0);
    let time_string = format!("{:02}:{:02}", remaining / 60, remaining % 60);
    let amount = to_bold(&clamped.abs().to_string());
    let time_bold = to_bold(&time_string);
    let key = if clamped >= 0 {
        "SecondsAdded"
    } else {
        "SecondsRemoved"
    };
    let text = engine.say(game, key, &[&amount, &time_bold]);
    effects.push(Effect::send(game.chat_id, text));

    if new_deadline <= now {
        effects.extend(start_game(engine, game, now));
    }
}

/// Build localized text for messages that are not in the XML table but are
/// useful in tests/debug output.
#[allow(dead_code)]
pub(crate) fn debug_label(engine: &Engine, game: &mut Game, role: Role) -> String {
    role_description(&engine.locale, &mut game.rng, role)
}
