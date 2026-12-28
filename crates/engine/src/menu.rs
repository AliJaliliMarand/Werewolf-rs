use crate::config::{MediaKind, MediaSituation};
use crate::effect::{VoteChoice, vote_callback_data};
use crate::rng::GameRng;
use crate::state::Game;
use domain::{ConfigGroup, GroupConfig, QuestionType, Role, SettingQuestion};
use lang::{Locale, format_html, to_bold};
use telegram::{InlineKeyboardButton, InlineKeyboardMarkup};

/// Look up a localized string, returning safe English fallback text if the
/// string is missing or malformed instead of panicking.
pub fn t(locale: &Locale, rng: &mut GameRng, key: &str, args: &[&str]) -> String {
    match locale.get_locale_string(key, args, rng) {
        Ok(value) => value,
        Err(_) => fallback_text(key, args),
    }
}

pub fn t_bold(locale: &Locale, rng: &mut GameRng, key: &str, args: &[&str]) -> String {
    to_bold(&t(locale, rng, key, args))
}

pub fn media_situation_label(
    locale: &Locale,
    rng: &mut GameRng,
    situation: MediaSituation,
) -> String {
    t(locale, rng, situation.label_key(), &[])
}

pub fn media_kind_label(locale: &Locale, rng: &mut GameRng, kind: MediaKind) -> String {
    t(locale, rng, kind.label_key(), &[])
}

/// Display name for a role, used in `RoleInfo...` keys and descriptions.
pub const fn role_locale_name(role: Role) -> &'static str {
    match role {
        Role::Doppelganger => "Doppelgänger",
        other => other.as_str(),
    }
}

/// Short role description as used by C# `GetDescription`
/// (`GetLocaleString(role.ToString()).ToBold()`).
pub fn role_description(locale: &Locale, rng: &mut GameRng, role: Role) -> String {
    let key = role_locale_name(role);
    to_bold(&t(locale, rng, key, &[]))
}

/// Message text for `RoleInfo<Role>`.
pub fn role_info_text(locale: &Locale, rng: &mut GameRng, role: Role) -> String {
    let key = match role {
        Role::Fool => "RoleInfoSeer".to_owned(),
        Role::Doppelganger => "RoleInfoDoppelganger".to_owned(),
        other => format!("RoleInfo{}", other.as_str()),
    };
    t(locale, rng, &key, &[])
}

pub fn join_markup(locale: &Locale, rng: &mut GameRng, game_id: &str) -> InlineKeyboardMarkup {
    let label = t(locale, rng, "JoinButton", &[]);
    InlineKeyboardMarkup::new().row(vec![InlineKeyboardButton::callback(
        label,
        crate::effect::join_callback_data(game_id),
    )])
}

pub fn build_vote_markup(
    chat_id: i64,
    game_id: &str,
    qtype: QuestionType,
    options: &[(String, VoteChoice)],
    add_skip: bool,
) -> InlineKeyboardMarkup {
    let mut markup = InlineKeyboardMarkup::new();
    for (label, choice) in options {
        markup.push_row(vec![InlineKeyboardButton::callback(
            label.clone(),
            vote_callback_data(chat_id, game_id, qtype, *choice),
        )]);
    }
    if add_skip {
        markup.push_row(vec![InlineKeyboardButton::callback(
            "Skip",
            vote_callback_data(chat_id, game_id, qtype, VoteChoice::Skip),
        )]);
    }
    markup
}

/// Send a private menu to a player and store the pending question on them.
pub fn send_menu(
    game: &mut Game,
    player_id: i64,
    qtype: QuestionType,
    text: String,
    options: Vec<(String, VoteChoice)>,
    add_skip: bool,
    skip_label: &str,
) -> Vec<crate::effect::Effect> {
    let mut markup = InlineKeyboardMarkup::new();
    for (label, choice) in &options {
        markup.push_row(vec![InlineKeyboardButton::callback(
            label.clone(),
            vote_callback_data(game.chat_id, &game.id, qtype, *choice),
        )]);
    }
    if add_skip {
        markup.push_row(vec![InlineKeyboardButton::callback(
            skip_label.to_owned(),
            vote_callback_data(game.chat_id, &game.id, qtype, VoteChoice::Skip),
        )]);
    }
    if let Some(player) = game.player_mut(player_id) {
        player.current_question = Some(qtype);
        if qtype == QuestionType::Kill2 {
            player.choice2 = 0;
        } else if qtype != QuestionType::Lover2 {
            player.choice = 0;
        }
    }
    vec![crate::effect::Effect::send_with_markup(
        player_id, text, markup,
    )]
}

/// Player choices as `(label, VoteChoice::Player(id))`.
pub fn player_choice_options(game: &Game, exclude: i64) -> Vec<(String, VoteChoice)> {
    game.players
        .iter()
        .filter(|player| !player.is_dead && player.id != exclude)
        .map(|player| (player.name.clone(), VoteChoice::Player(player.id)))
        .collect()
}

/// Escape a player-provided display name for insertion into HTML text.
pub fn html_name(name: &str) -> String {
    format_html(name)
}

/// Fallback text for strings known to be missing from `English.xml`, plus a
/// generic formatter for any other unexpectedly missing key.
pub fn fallback_text(key: &str, args: &[&str]) -> String {
    let template = match key {
        "AskDetonate" => "Who do you want to detonate?",
        "Detonation" => "The Spumpkin detonated {1}, who was {2}. {0} goes down with them.",
        "DetonatedWiseElder" => {
            "The Spumpkin detonated the Wise Elder, {1}. {0} loses their powers."
        }
        "SpumpkinFailDetonate" => "The Spumpkin tried to detonate {0}, but nothing happened!",
        "Doppelganger" => "the Doppelgänger 🎭",
        "LoversTeamEnd" => "Lovers Team",
        "NoOneTeamEnd" => "No One",
        "SKHunterTeamEnd" => "SK Hunter Team",
        "AskVoteLynch" => "Who do you want to lynch?",
        "AskDetective" => "Who do you want to investigate?",
        "Spotted" => "{0} was spotted sneaking away from a fresh grave!",
        "NoLynches" => "No one was lynched today.",
        other => return fallback_with_args(other, args),
    };
    fallback_with_args(template, args)
}

fn fallback_with_args(template: &str, args: &[&str]) -> String {
    let mut result = String::with_capacity(template.len());
    let chars: Vec<char> = template.chars().collect();
    let mut index = 0;
    while index < chars.len() {
        if chars[index] == '\\' && index + 1 < chars.len() && chars[index + 1] == 'n' {
            result.push('\n');
            index += 2;
            continue;
        }
        if chars[index] == '{' {
            let mut end = index + 1;
            while end < chars.len() && chars[end].is_ascii_digit() {
                end += 1;
            }
            if end > index + 1 && end < chars.len() && chars[end] == '}' {
                let number: usize = chars[index + 1..end]
                    .iter()
                    .collect::<String>()
                    .parse()
                    .unwrap_or(usize::MAX);
                if let Some(value) = args.get(number) {
                    result.push_str(value);
                }
                index = end + 1;
                continue;
            }
        }
        result.push(chars[index]);
        index += 1;
    }
    result
}

fn config_text(locale: &Locale, key: &str, args: &[&str]) -> String {
    t(locale, &mut GameRng::new(0), key, args)
}

fn pack_buttons(buttons: Vec<InlineKeyboardButton>, per_row: usize) -> InlineKeyboardMarkup {
    let mut markup = InlineKeyboardMarkup::new();
    for chunk in buttons.chunks(per_row) {
        markup.push_row(chunk.to_vec());
    }
    markup
}

/// Top-level `/config` menu. Two buttons per row, matching C#.
pub fn config_main_markup(locale: &Locale, chat_id: i64) -> InlineKeyboardMarkup {
    let groups = [
        ConfigGroup::Timers,
        ConfigGroup::RoleConfig,
        ConfigGroup::Mechanics,
        ConfigGroup::GroupSettings,
        ConfigGroup::Media,
    ];
    let mut buttons: Vec<InlineKeyboardButton> = groups
        .iter()
        .map(|group| {
            InlineKeyboardButton::callback(
                config_text(locale, &group.to_string(), &[]),
                format!("{group}|{chat_id}"),
            )
        })
        .collect();
    buttons.push(InlineKeyboardButton::callback(
        config_text(locale, "Done", &[]),
        "done",
    ));
    pack_buttons(buttons, 2)
}

/// Submenu for a config group, including the editable boolean flags in
/// `GroupConfig` declaration order.
pub fn config_submenu_markup(
    locale: &Locale,
    chat_id: i64,
    group: ConfigGroup,
    settings: &crate::config::GroupSettings,
) -> InlineKeyboardMarkup {
    if group == ConfigGroup::RoleConfig {
        return role_config_markup(locale, chat_id, settings);
    }
    if group == ConfigGroup::Media {
        let mut rng = GameRng::new(0);
        let mut buttons = MediaSituation::ALL
            .into_iter()
            .map(|situation| {
                let label = media_situation_label(locale, &mut rng, situation);
                let mark = if settings.media.get(situation).is_some() {
                    "✅"
                } else {
                    "❌"
                };
                InlineKeyboardButton::callback(
                    format!("{label} {mark}"),
                    format!("mediainfo|{chat_id}|{}", situation.key()),
                )
            })
            .collect::<Vec<_>>();
        buttons.push(InlineKeyboardButton::callback(
            config_text(locale, "Back", &[]),
            format!("Media|{chat_id}|back"),
        ));
        return pack_buttons(buttons, 2);
    }

    let mut buttons = Vec::new();
    let hardcoded: &[&str] = match group {
        ConfigGroup::Timers => &["MaxExtend", "DayTimer", "LynchTimer", "NightTimer"],
        ConfigGroup::Mechanics => &["EndRoles"],
        ConfigGroup::GroupSettings => &["Lang", "Mode", "MaxPlayer"],
        ConfigGroup::RoleConfig | ConfigGroup::Media => &[],
    };
    for option in hardcoded {
        buttons.push(InlineKeyboardButton::callback(
            config_text(locale, option, &[]),
            format!("{}|{chat_id}", option.to_ascii_lowercase()),
        ));
    }
    for spec in GroupConfig::SPECS.iter() {
        if !spec.editable || spec.config_group != Some(group) {
            continue;
        }
        let Some(question) = spec.question else {
            continue;
        };
        buttons.push(InlineKeyboardButton::callback(
            config_text(locale, spec.enum_name, &[]),
            format!("{}|{chat_id}", question.short_name),
        ));
    }
    buttons.push(InlineKeyboardButton::callback(
        config_text(locale, "Back", &[]),
        format!("{group}|{chat_id}|back"),
    ));
    pack_buttons(buttons, 2)
}

/// Role configuration menu: three role buttons per row plus the bulk
/// enable/disable row and validate/back row.
pub fn role_config_markup(
    locale: &Locale,
    chat_id: i64,
    settings: &crate::config::GroupSettings,
) -> InlineKeyboardMarkup {
    let disabled_roles = settings.role_set();
    let mut role_buttons = Vec::new();
    for role in Role::ALL {
        let info = role.info();
        if !info.can_be_disabled {
            continue;
        }
        let mark = if disabled_roles.contains(role) {
            "❌"
        } else {
            "✅"
        };
        role_buttons.push(InlineKeyboardButton::callback(
            format!("{} {mark}", info.emoji),
            format!("togglerole|{chat_id}|{}", role.bit()),
        ));
    }
    let mut markup = InlineKeyboardMarkup::new();
    for chunk in role_buttons.chunks(3) {
        markup.push_row(chunk.to_vec());
    }
    markup.push_row(vec![
        InlineKeyboardButton::callback(
            config_text(locale, "EnableAllRoles", &[]),
            format!("togglerole|{chat_id}|enableall"),
        ),
        InlineKeyboardButton::callback(
            config_text(locale, "DisableAllRoles", &[]),
            format!("togglerole|{chat_id}|disableall"),
        ),
    ]);
    let validate = if disabled_roles.has_valid_flag() {
        InlineKeyboardButton::callback(config_text(locale, "Valid", &[]), "dummmy")
    } else {
        InlineKeyboardButton::callback(
            config_text(locale, "Validate", &[]),
            format!("validateroles|{chat_id}"),
        )
    };
    markup.push_row(vec![
        validate,
        InlineKeyboardButton::callback(
            config_text(locale, "Back", &[]),
            format!("{}|{chat_id}|back", ConfigGroup::RoleConfig),
        ),
    ]);
    markup
}

/// One button per row option menu used by `/config` prompts.
pub fn config_options_markup(buttons: Vec<(String, String)>) -> InlineKeyboardMarkup {
    config_options_grid_markup(buttons, 1)
}

/// Option menu packed into rows of `columns` buttons (used by the language
/// picker, matching the C# two-per-row layout).
pub fn config_options_grid_markup(
    buttons: Vec<(String, String)>,
    columns: usize,
) -> InlineKeyboardMarkup {
    let columns = columns.max(1);
    let mut markup = InlineKeyboardMarkup::new();
    for chunk in buttons.chunks(columns) {
        markup.push_row(
            chunk
                .iter()
                .map(|(label, data)| InlineKeyboardButton::callback(label.clone(), data.clone()))
                .collect(),
        );
    }
    markup
}

/// Labels for the positive and negative answers to a boolean setting.
pub const fn question_labels(question: SettingQuestion) -> (&'static str, &'static str) {
    match question {
        SettingQuestion::AllowDisallow => ("Allow", "Disallow"),
        SettingQuestion::YesNo => ("Yes", "No"),
        SettingQuestion::ShowHide => ("Show", "Hide"),
    }
}
