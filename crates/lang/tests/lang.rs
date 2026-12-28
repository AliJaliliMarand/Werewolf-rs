use lang::{
    LanguageCatalog, LanguageFile, builtin_base_names, builtin_fallback_for, builtin_language,
    builtin_language_by_index, builtin_language_index, builtin_languages, builtin_variants,
    format_composite, format_html, special_string, to_bold, to_italic,
};
use std::path::{Path, PathBuf};
use std::sync::OnceLock;

fn data_dir() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../data/languages")
}

fn catalog() -> &'static LanguageCatalog {
    static CATALOG: OnceLock<LanguageCatalog> = OnceLock::new();
    CATALOG
        .get_or_init(|| LanguageCatalog::load_dir(data_dir()).expect("language data should load"))
}

fn newline() -> &'static str {
    if cfg!(windows) { "\r\n" } else { "\n" }
}

#[test]
fn loads_all_language_files_and_metadata() {
    let catalog = catalog();
    assert_eq!(catalog.len(), 212);
    assert!(!catalog.is_empty());

    let english = catalog.get("English").expect("English.xml");
    assert_eq!(english.name.as_deref(), Some("English"));
    assert_eq!(english.base.as_deref(), Some("English"));
    assert_eq!(english.variant.as_deref(), Some("Normal"));
    assert!(english.is_default);
    assert_eq!(english.lang_code.as_deref(), Some("en"));
    assert_eq!(english.file_name, "English");
    assert!(english.file_path.ends_with("English.xml"));
    assert_eq!(english.string_count(), 685);
    assert!(english.contains_key("PlayerStartedGame"));
    assert_eq!(
        english.values("PlayerStartedGame").unwrap(),
        [
            "{0} has started a game! Join to get in on the fun... and probably die :P",
            "A new game has been started by {0}! Join to get eaten!",
        ]
    );
    assert_eq!(
        english.values("EnableSecretLynchQ").unwrap(),
        ["Enable Secret Lynch?\\nCurrent: {0}"]
    );

    let anhqv = catalog.get("ANHQV").expect("ANHQV.xml");
    assert_eq!(anhqv.base.as_deref(), Some("Español"));
    assert_eq!(anhqv.variant.as_deref(), Some("ANHQV"));
    assert!(anhqv.is_default);

    let amnesia = catalog.get("Arabic Amnesia").expect("Arabic Amnesia.xml");
    assert_eq!(amnesia.name.as_deref(), Some("Arabic Amnesia"));
    assert_eq!(amnesia.base.as_deref(), Some("عربي"));
    assert!(!amnesia.is_default);

    assert!(catalog.get("Does Not Exist").is_none());
    assert_eq!(catalog.iter().count(), 212);
}

#[test]
fn builtin_manifest_matches_language_directory() {
    let catalog = catalog();
    let manifest = builtin_languages();
    assert_eq!(manifest.len(), catalog.len());
    assert_eq!(manifest.len(), 212);

    for (index, descriptor) in manifest.iter().enumerate() {
        assert_eq!(builtin_language_index(descriptor.file_name), Some(index));
        let by_index = builtin_language_by_index(index).expect("manifest index");
        assert_eq!(by_index, descriptor);
        let by_name = builtin_language(descriptor.file_name).expect("manifest name");
        assert_eq!(by_name, descriptor);

        let file = catalog.get(descriptor.file_name).expect("language file");
        assert_eq!(descriptor.name, file.name.as_deref());
        assert_eq!(descriptor.base, file.base.as_deref());
        assert_eq!(descriptor.variant, file.variant.as_deref());
        assert_eq!(descriptor.is_default, file.is_default);
        assert_eq!(descriptor.string_count, file.string_count());
        assert_eq!(descriptor.lang_code, file.lang_code.as_deref());
    }

    let bases = builtin_base_names();
    let mut expected: Vec<&str> = manifest
        .iter()
        .map(|descriptor| descriptor.base.unwrap_or(descriptor.file_name))
        .collect();
    expected.sort_unstable();
    expected.dedup();
    assert_eq!(bases, expected.as_slice());

    let english = builtin_variants("English");
    assert_eq!(english[0].file_name, "English");
    let french = builtin_variants("Français");
    assert_eq!(french[0].file_name, "French");
    assert_eq!(french[1].file_name, "FrenchAmnesia");
    let esperanto = builtin_variants("Esperanto");
    assert_eq!(esperanto.len(), 2);
    assert!(esperanto.iter().all(|descriptor| !descriptor.is_default));

    let fallback = builtin_fallback_for("FrenchAmnesia").expect("fallback");
    assert_eq!(fallback.file_name, "French");
    assert_eq!(
        builtin_fallback_for("English Backwards")
            .expect("English fallback")
            .file_name,
        "English"
    );
    assert_eq!(
        builtin_fallback_for("persian NSFW")
            .expect("Persian fallback")
            .file_name,
        "Persian Normal"
    );
    assert!(builtin_fallback_for("Does Not Exist").is_none());
}

#[test]
fn persian_nsfw_falls_back_to_translated_persian_normal() {
    let catalog = catalog();
    let mut rng = |_: usize| 0;
    let locale = catalog
        .select_locale("persian NSFW", false, &mut rng)
        .unwrap();
    assert_eq!(locale.language, "persian NSFW");
    assert_eq!(
        locale.fallback.as_ref().map(|file| file.file_name.as_str()),
        Some("Persian Normal")
    );

    // Keys absent from the NSFW file resolve through Persian Normal instead of
    // falling back to English.
    for (key, expected) in [
        ("Chef", "آشپز 🍚"),
        ("Barkeep", "میخانه‌دار 🍸"),
        (
            "AskChef",
            "امروز می‌خواهی برنج را در آستانه خانه چه کسی بپاشی؟",
        ),
        (
            "VillagerVisitBarTurns",
            "امشب که به خانه برمی‌گردی، میخانه با آن آبجوی خوب را به یاد می‌آوری. اه، بی‌خیال، اصلاً همین می‌تواند سبک زندگی جدیدت شود. وارد میخانه می‌شوی و به {0}، میخانه‌دار، سلام می‌کنی. بعد یکی‌یکی آبجوها را سر می‌کشی تا کاملاً مست شوی. حالا مست هستی. 🍻",
        ),
        ("Skip", "رد کردن"),
        ("AllowThief", "فعال کردن دزد"),
        ("ThiefFull", "حالت کامل دزد"),
    ] {
        let mut rng = |_: usize| 0;
        let args: &[&str] = if expected.contains("{0}") {
            &["X"]
        } else {
            &[]
        };
        let expected = expected.replace("{0}", "X");
        assert_eq!(
            locale
                .get_locale_string(key, args, &mut rng)
                .unwrap_or_else(|error| panic!("{key}: {error}")),
            expected,
            "{key}"
        );
    }

    // The NSFW file's own entries must also be translated, not English.
    for key in [
        "AllowExtendQ",
        "MaxExtendQ",
        "EnableSecretLynchQ",
        "EnableSecretLynchA",
        "AllowNSFW",
        "AllowNSFWQ",
        "AllowNSFWA",
    ] {
        let mut rng = |_: usize| 0;
        let value = locale
            .get_locale_string(key, &["10", "20"], &mut rng)
            .unwrap();
        assert!(
            value
                .chars()
                .any(|c| ('\u{0600}'..='\u{06FF}').contains(&c)),
            "{key} should be Persian, got {value:?}"
        );
    }
}

#[test]
fn parser_matches_linq_to_xml_quirks() {
    let catalog = catalog();

    // Duplicate keys: FirstOrDefault picks the first element only.
    let english = catalog.get("English").unwrap();
    assert_eq!(english.values("CultTeam").unwrap(), ["Cultists: {0}"]);

    // Nested <string> is also a descendant, and the outer string's
    // Descendants("value") includes values from the nested string.
    let cantonese = catalog.get("Cantonese - TRPG").unwrap();
    let outer = cantonese.values("HarlotFuckKiller").unwrap();
    assert_eq!(outer.len(), 2);
    assert!(outer[0].starts_with("你入左"));
    assert!(outer[1].starts_with("一大朝"));
    assert_eq!(
        cantonese.values("HarlotFuckKillerPublic").unwrap(),
        [outer[1].as_str()]
    );

    // XElement.Value drops child element tags such as <b>.
    let malay = catalog.get("Bahasa Melayu Dunia Zi bun").unwrap();
    let values = malay.values("PlayerStartedGame").unwrap();
    assert_eq!(values.len(), 2);
    assert!(values[0].contains("klik butang MASUK. Baca"));
    assert!(!values[0].contains("<b>"));
    assert!(values[1].contains("tekan butang MASUK untuk"));
    assert!(!values[1].contains("<b>"));

    // Strings with no values are present, but with an empty value list.
    let anhqv = catalog.get("ANHQV").unwrap();
    assert!(anhqv.contains_key("AboutDrunk"));
    assert!(anhqv.values("AboutDrunk").unwrap().is_empty());

    // XML entities are decoded (XElement.Value returns unescaped text).
    let persian = catalog.get("Persian Hotel Transylvania").unwrap();
    assert!(
        persian.values("AllowFoolQ").unwrap()[0].starts_with(">نقش احمق"),
        "leading &gt; should decode to >"
    );
}

#[test]
fn format_html_matches_extensions() {
    assert_eq!(
        format_html("A & B <tag> \"quoted\""),
        "A &amp; B &lt;tag&gt; &quot;quoted&quot;"
    );
    assert_eq!(format_html("'apostrophe' stays"), "'apostrophe' stays");
    assert_eq!(to_bold("A & B <tag>"), "<b>A &amp; B &lt;tag&gt;</b>");
    assert_eq!(to_italic("A & B <tag>"), "<i>A &amp; B &lt;tag&gt;</i>");
}

#[test]
fn format_composite_matches_dotnet_subset() {
    assert_eq!(
        format_composite("{0} and {1}", &["A", "B"]).unwrap(),
        "A and B"
    );
    assert_eq!(format_composite("{0}{0}", &["x"]).unwrap(), "xx");
    assert_eq!(format_composite("{{ }}", &[]).unwrap(), "{ }");
    assert_eq!(format_composite("{{{0}}}", &["x"]).unwrap(), "{x}");
    assert_eq!(format_composite("{0 }", &["x"]).unwrap(), "x");
    assert_eq!(format_composite("{0 , 5}", &["x"]).unwrap(), "    x");
    assert_eq!(format_composite("{0,5 }", &["x"]).unwrap(), "    x");
    assert_eq!(format_composite("{0,-5}", &["x"]).unwrap(), "x    ");
    assert_eq!(format_composite("{0:foo}", &["x"]).unwrap(), "x");
    assert_eq!(format_composite("{00}", &["x"]).unwrap(), "x");

    for bad in [
        "{ 0}", "{o}", "{{0}", "a}b", "{1}", "{0,}", "{0,- 5}", "{0:{0}}", "{0:}}", "{0",
    ] {
        assert!(
            format_composite(bad, &["x"]).is_err(),
            "{bad:?} should fail like String.Format"
        );
    }
    assert!(format_composite("{0,2000000}", &["x"]).is_err());
}

#[test]
fn locale_string_selection_formatting_and_escaping() {
    let catalog = catalog();
    let mut rng = |_: usize| 0;
    let locale = catalog.select_locale("English", false, &mut rng).unwrap();
    assert_eq!(locale.language, "English");
    assert_eq!(locale.base.as_deref(), Some("English"));
    assert!(locale.fallback.is_none());

    let mut first = |_: usize| 0;
    assert_eq!(
        locale
            .get_locale_string("PlayerStartedGame", &["Bob"], &mut first)
            .unwrap(),
        "Bob has started a game! Join to get in on the fun... and probably die :P"
    );

    let mut second = |_: usize| 1;
    assert_eq!(
        locale
            .get_locale_string("PlayerStartedGame", &["Bob"], &mut second)
            .unwrap(),
        "A new game has been started by Bob! Join to get eaten!"
    );

    let mut rng = |_: usize| 0;
    assert_eq!(
        locale
            .get_locale_string("EnableSecretLynchQ", &["Disabled"], &mut rng)
            .unwrap(),
        format!("Enable Secret Lynch?{}Current: Disabled", newline())
    );
    assert_eq!(
        locale.get_locale_string("AskMayor", &[], &mut rng).unwrap(),
        "Click &quot;Reveal&quot; whenever you are ready to reveal yourself as the Mayor."
    );

    // Arguments are inserted after the template is HTML-escaped, so they are
    // not escaped by this layer (callers pass Telegram HTML).
    assert_eq!(
        locale
            .get_locale_string("SecondsLeftToJoin", &["<b>10</b>"], &mut rng)
            .unwrap(),
        "<b>10</b> seconds left to Join"
    );

    assert!(
        locale
            .get_locale_string("NoSuchKey", &[], &mut rng)
            .is_err()
    );
}

#[test]
fn special_strings_match_csharp_and_win_before_locale() {
    assert_eq!(special_string("missing"), None);
    let catalog = catalog();
    let mut rng = |_: usize| 0;
    let locale = catalog.select_locale("Deutsch", false, &mut rng).unwrap();

    let mut rng = |_: usize| 0;
    assert_eq!(
        locale
            .get_locale_string("Detonation", &["Ann", "Bob", "Cal"], &mut rng)
            .unwrap(),
        "Ann's pumpkin detonated! Bob was in the way and they were impaled by pumpkin bits! Bob is dead. Cal"
    );
    assert_eq!(
        locale.get_locale_string("Spumpkin", &[], &mut rng).unwrap(),
        "the Spumpkin 🎃"
    );
    assert_eq!(
        locale
            .get_locale_string("BlackDeathKilledAll", &["Spumpkin"], &mut rng)
            .unwrap(),
        "Everybody in the village was killed by the Spumpkin and only corpses are lying around! Happy April Fool's!"
    );
}

#[test]
fn fallback_order_is_locale_then_fallback_file_then_english() {
    let catalog = catalog();
    let mut rng = |_: usize| 0;
    let locale = catalog.select_locale("ANHQV", false, &mut rng).unwrap();
    let fallback = locale.fallback.as_ref().expect("Spanish default fallback");
    assert_eq!(fallback.file_name, "Spanish");

    // Present only in the fallback file.
    let expected_spanish = fallback.values("AboutArsonist").unwrap()[0].clone();
    let mut rng = |_: usize| 0;
    assert_eq!(
        locale
            .get_locale_string("AboutArsonist", &[], &mut rng)
            .unwrap(),
        format_html(&expected_spanish)
    );

    // Missing from locale and fallback: master English.
    let english = catalog.english();
    let expected_english = english.values("AboutBarkeep").unwrap()[0].clone();
    let mut rng = |_: usize| 0;
    assert_eq!(
        locale
            .get_locale_string("AboutBarkeep", &[], &mut rng)
            .unwrap(),
        format_html(&expected_english)
    );
}

#[test]
fn join_blank_and_malformed_translations_fall_back_to_english() {
    let catalog = catalog();

    // /join in localized text is rejected and retries master English.
    let mut rng = |_: usize| 0;
    let arabic_horror = catalog
        .select_locale("ArabicHorror", false, &mut rng)
        .unwrap();
    let mut rng = |_: usize| 0;
    assert_eq!(
        arabic_horror
            .get_locale_string("PlayerStartedGame", &["Bob"], &mut rng)
            .unwrap(),
        "Bob has started a game! Join to get in on the fun... and probably die :P"
    );

    // Blank localized value retries master English.
    let mut rng = |_: usize| 0;
    let amnesia = catalog
        .select_locale("Arabic Amnesia", false, &mut rng)
        .unwrap();
    let mut rng = |_: usize| 0;
    assert_eq!(
        amnesia
            .get_locale_string("AskVisit", &[], &mut rng)
            .unwrap(),
        "Who do you want to visit?"
    );

    // Malformed {o} in the localized value fails formatting and falls back.
    let mut rng = |_: usize| 0;
    let kpop = catalog
        .select_locale("KPop (Bahasa Melayu)", false, &mut rng)
        .unwrap();
    let mut rng = |_: usize| 0;
    assert_eq!(
        kpop.get_locale_string("DefaultEaten", &["Alice", "Bob"], &mut rng)
            .unwrap(),
        format!(
            "As everyone rises in the morning, they smell a terrible stink. They follow the smell to find Alice shredded apart in the pig pen, head missing. NOMNOMNOMNOM{}Bob",
            newline()
        )
    );

    // Valid {0 } spacing in Traditional is preserved.
    let mut rng = |_: usize| 0;
    let traditional = catalog
        .select_locale("Traditional", false, &mut rng)
        .unwrap();
    let mut rng = |_: usize| 0;
    let formatted = traditional
        .get_locale_string("WolfFellPublic", &["Alice", "Bob"], &mut rng)
        .unwrap();
    assert!(formatted.contains("Alice"));
    assert!(formatted.contains("Bob"));
    assert!(formatted.contains(newline()));
    assert!(!formatted.contains('{'));
}

#[test]
fn random_variant_selection_and_fallback_to_english() {
    let catalog = catalog();

    let mut rng = |_: usize| 0;
    let chosen = catalog.choose_random_variant("English", &mut rng).unwrap();
    assert_eq!(chosen.base.as_deref(), Some("English"));
    assert!(!chosen.file_name.to_lowercase().contains("nsfw"));

    let mut rng = |_: usize| 999;
    let chosen = catalog.choose_random_variant("ANHQV", &mut rng).unwrap();
    assert_eq!(chosen.base.as_deref(), Some("Español"));
    assert!(!chosen.file_name.to_lowercase().contains("nsfw"));

    assert!(catalog.choose_random_variant("Missing", &mut rng).is_err());

    let mut rng = |_: usize| 0;
    let locale = catalog
        .load_locale("Missing Language", false, &mut rng)
        .unwrap();
    assert_eq!(locale.language, "English");
    assert_eq!(locale.file.file_name, "English");

    // Random-variant load records the chosen filename.
    let mut rng = |_: usize| 0;
    let locale = catalog.load_locale("English", true, &mut rng).unwrap();
    assert_eq!(locale.language, locale.file.file_name);
}

#[test]
fn language_file_loads_directly_and_reports_missing_language_element() {
    let path = data_dir().join("English.xml");
    let file = LanguageFile::from_path(&path).unwrap();
    assert_eq!(file.file_name, "English");
    assert_eq!(file.string_count(), 685);

    let unique = format!(
        "werewolf-lang-test-{}-{}.xml",
        std::process::id(),
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_nanos()
    );
    let temp = std::env::temp_dir().join(unique);
    std::fs::write(
        &temp,
        "<strings><string key=\"x\"><value>y</value></string></strings>",
    )
    .unwrap();
    let error = LanguageFile::from_path(&temp).unwrap_err();
    assert!(matches!(error, lang::LangError::MissingLanguage { .. }));
    let _ = std::fs::remove_file(temp);
}
