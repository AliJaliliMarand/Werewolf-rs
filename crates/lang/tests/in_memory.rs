use lang::{LanguageCatalog, LanguageFile};

fn fixed_rng() -> impl FnMut(usize) -> usize {
    |_| 0
}

#[test]
fn parses_english_from_memory() {
    let file = LanguageFile::embedded_english().expect("embedded English.xml parses");
    assert_eq!(file.file_name, "English");
    assert_eq!(file.base.as_deref(), Some("English"));
    assert_eq!(file.string_count(), 685);
    assert_eq!(file.values("DayTime").map(<[String]>::len), Some(1));
}

#[test]
fn english_only_catalog_formats_strings() {
    let catalog = LanguageCatalog::english_only().expect("embedded English catalog loads");
    assert_eq!(catalog.len(), 1);
    assert!(catalog.get("English").is_some());
    assert!(catalog.get("German").is_none());

    let mut rng = fixed_rng();
    let locale = catalog
        .load_locale("German", false, &mut rng)
        .expect("missing languages fall back to English");
    assert_eq!(locale.language, "English");

    let mut rng = fixed_rng();
    assert_eq!(
        locale
            .get_locale_string("SecondsLeftToJoin", &["30"], &mut rng)
            .expect("string formats"),
        "30 seconds left to Join"
    );
}

#[test]
fn insert_xml_adds_language_variant_fallbacks() {
    let mut catalog = LanguageCatalog::english_only().expect("embedded English catalog loads");
    let xml = r#"<?xml version="1.0" encoding="utf-8"?>
<strings>
  <language name="Test" base="English" variant="Normal" isDefault="true" code="xx" />
  <string key="DayTime"><value>Tag {0}</value></string>
</strings>"#;
    catalog
        .insert_xml("Test", xml)
        .expect("in-memory language parses");

    let mut rng = fixed_rng();
    let locale = catalog
        .load_locale("Test", false, &mut rng)
        .expect("test locale selected");
    assert_eq!(
        locale
            .get_locale_string("DayTime", &["7"], &mut rng)
            .expect("localized string"),
        "Tag 7"
    );
    assert_eq!(
        locale
            .get_locale_string("SecondsLeftToJoin", &["30"], &mut rng)
            .expect("master fallback"),
        "30 seconds left to Join"
    );
}

#[test]
fn parses_xml_with_utf8_bom() {
    let xml = "\u{feff}<?xml version=\"1.0\" encoding=\"utf-8\"?>
<strings>
  <language name=\"Bom\" base=\"English\" isDefault=\"true\" />
  <string key=\"DayTime\"><value>Bom {0}</value></string>
</strings>";
    let file = LanguageFile::from_xml(xml, "Bom").expect("BOM-prefixed XML parses");
    assert_eq!(
        file.values("DayTime").map(|values| values.join("")),
        Some("Bom {0}".to_owned())
    );
}
