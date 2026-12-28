use std::sync::OnceLock;

/// Metadata for one language XML file shipped in `data/languages`.
///
/// The manifest is generated at build time; the XML itself can be loaded from
/// disk by native hosts or from Cloudflare static assets by the Worker.
#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub struct LanguageDescriptor {
    /// File stem, matching `LanguageFile::file_name` and C# `LangFile.FileName`.
    pub file_name: &'static str,
    pub name: Option<&'static str>,
    pub base: Option<&'static str>,
    pub variant: Option<&'static str>,
    pub is_default: bool,
    /// Number of unique string keys defined in the file.
    pub string_count: usize,
    pub lang_code: Option<&'static str>,
}

impl LanguageDescriptor {
    pub fn base_name(&self) -> &'static str {
        self.base.unwrap_or(self.file_name)
    }

    pub fn variant_name(&self) -> &'static str {
        self.variant.unwrap_or("")
    }

    /// Display label used by C# `LangSet`:
    /// `Base` or `Base: Variant`.
    pub fn display_label(&self) -> String {
        let base = self.base_name();
        match self.variant {
            Some(variant) if !variant.trim().is_empty() => format!("{base}: {variant}"),
            _ => base.to_owned(),
        }
    }
}

include!(concat!(env!("OUT_DIR"), "/builtin_languages.rs"));

/// All bundled language files sorted by file name.
pub fn builtin_languages() -> &'static [LanguageDescriptor] {
    BUILTIN_LANGUAGES
}

/// Find a bundled language by its exact file stem.
pub fn builtin_language(file_name: &str) -> Option<&'static LanguageDescriptor> {
    BUILTIN_LANGUAGES
        .iter()
        .find(|descriptor| descriptor.file_name == file_name)
}

/// Find a bundled language by its generated manifest index.
pub fn builtin_language_by_index(index: usize) -> Option<&'static LanguageDescriptor> {
    BUILTIN_LANGUAGES.get(index)
}

/// Generated manifest index for a language file stem.
pub fn builtin_language_index(file_name: &str) -> Option<usize> {
    BUILTIN_LANGUAGES
        .iter()
        .position(|descriptor| descriptor.file_name == file_name)
}

/// Unique language base names in sorted order, as shown by the `/config`
/// language picker.
pub fn builtin_base_names() -> &'static [&'static str] {
    static BASE_NAMES: OnceLock<Vec<&'static str>> = OnceLock::new();
    BASE_NAMES
        .get_or_init(|| {
            let mut names: Vec<&'static str> = BUILTIN_LANGUAGES
                .iter()
                .map(LanguageDescriptor::base_name)
                .collect();
            names.sort_unstable();
            names.dedup();
            names
        })
        .as_slice()
}

/// Variants for one base in C# `SelectLanguage` order:
/// default first, then by variant name.
pub fn builtin_variants(base: &str) -> Vec<&'static LanguageDescriptor> {
    let mut variants: Vec<&'static LanguageDescriptor> = BUILTIN_LANGUAGES
        .iter()
        .filter(|descriptor| descriptor.base_name() == base)
        .collect();
    variants.sort_by(|left, right| {
        (!left.is_default, left.variant_name()).cmp(&(!right.is_default, right.variant_name()))
    });
    variants
}

/// True when a language file looks like the primary "normal" variant of its
/// base language rather than a themed variant.
pub(crate) fn is_primary_variant(
    file_name: &str,
    name: Option<&str>,
    variant: Option<&str>,
) -> bool {
    let mut text = file_name.to_lowercase();
    text.push(' ');
    if let Some(name) = name {
        text.push_str(&name.to_lowercase());
    }
    text.push(' ');
    if let Some(variant) = variant {
        text.push_str(&variant.to_lowercase());
    }
    ["normal", "standard", "default"]
        .iter()
        .any(|word| text.contains(word))
}

/// Ordering for fallback candidates: primary variants first, then the most
/// complete translation, then file name for determinism.
pub(crate) fn fallback_candidate_cmp(
    left_primary: bool,
    left_count: usize,
    left_file: &str,
    right_primary: bool,
    right_count: usize,
    right_file: &str,
) -> std::cmp::Ordering {
    right_primary
        .cmp(&left_primary)
        .then_with(|| right_count.cmp(&left_count))
        .then_with(|| left_file.cmp(right_file))
}

/// The default fallback file for a language base, matching C#
/// `Base == Locale.Base && FileName != language && IsDefault`.
///
/// Several language families ship more than one file marked `isDefault`;
/// prefer the primary normal variant and then the most complete file.
pub fn builtin_fallback_for(language: &str) -> Option<&'static LanguageDescriptor> {
    let target = builtin_language(language)?;
    BUILTIN_LANGUAGES
        .iter()
        .filter(|candidate| {
            candidate.base == target.base && candidate.file_name != language && candidate.is_default
        })
        .min_by(|left, right| {
            fallback_candidate_cmp(
                is_primary_variant(left.file_name, left.name, left.variant),
                left.string_count,
                left.file_name,
                is_primary_variant(right.file_name, right.name, right.variant),
                right.string_count,
                right.file_name,
            )
        })
}
