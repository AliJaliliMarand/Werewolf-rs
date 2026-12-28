//! Language file loading, locale fallback, and C#-compatible string formatting.

pub mod builtin;
pub mod catalog;
pub mod format;
pub mod lang_file;
pub mod special;

pub use builtin::{
    LanguageDescriptor, builtin_base_names, builtin_fallback_for, builtin_language,
    builtin_language_by_index, builtin_language_index, builtin_languages, builtin_variants,
};
pub use catalog::{LanguageCatalog, Locale, RandomIndex};
pub use format::{FormatError, format_composite, format_html, to_bold, to_italic};
pub use lang_file::LanguageFile;
pub use special::{SPECIAL_STRINGS, special_string};

use std::path::PathBuf;

#[derive(Debug, thiserror::Error)]
pub enum LangError {
    #[error("failed to access {path}: {source}")]
    Io {
        path: PathBuf,
        #[source]
        source: std::io::Error,
    },

    #[error("failed to parse {path}: {message}")]
    Xml { path: PathBuf, message: String },

    #[error("missing <language> element in {path}")]
    MissingLanguage { path: PathBuf },

    #[error("language directory contains no English.xml")]
    MissingEnglish,

    #[error("language file not found: {language}")]
    MissingLanguageFile { language: String },

    #[error("string '{key}' was not found")]
    MissingString { key: String },

    #[error("string '{key}' has no values")]
    NoValues { key: String },

    #[error("string '{key}' contains disallowed /join text")]
    DisallowedJoin { key: String },

    #[error("formatting string '{key}' failed: {source}")]
    Format {
        key: String,
        #[source]
        source: FormatError,
    },
}
