use crate::LangError;
use quick_xml::Reader;
use quick_xml::events::{BytesStart, Event};
use std::collections::HashMap;
use std::fs;
use std::path::{Path, PathBuf};
use std::time::SystemTime;

const EMBEDDED_ENGLISH_XML: &str = include_str!("../../../data/languages/English.xml");

/// Loaded language XML file, analogous to the Node project's `LangFile`.
#[derive(Clone, Debug)]
pub struct LanguageFile {
    pub name: Option<String>,
    pub base: Option<String>,
    pub variant: Option<String>,
    pub is_default: bool,
    pub lang_code: Option<String>,
    pub file_name: String,
    pub file_path: PathBuf,
    pub latest_update: SystemTime,
    strings: HashMap<String, Vec<String>>,
}

impl LanguageFile {
    /// Parse language XML already held in memory (for example embedded
    /// `English.xml` in a WASM isolate).
    pub fn from_xml(xml: &str, file_name: impl Into<String>) -> Result<Self, LangError> {
        let file_name = file_name.into();
        let path = PathBuf::from(format!("{file_name}.xml"));
        let xml = xml.strip_prefix('\u{feff}').unwrap_or(xml);
        parse_language_file(xml, &path, file_name, SystemTime::UNIX_EPOCH)
    }

    /// The master fallback language bundled into the binary.
    pub fn embedded_english() -> Result<Self, LangError> {
        Self::from_xml(EMBEDDED_ENGLISH_XML, "English")
    }

    pub fn from_path(path: impl AsRef<Path>) -> Result<Self, LangError> {
        let path = path.as_ref();
        let bytes = fs::read(path).map_err(|source| LangError::Io {
            path: path.to_path_buf(),
            source,
        })?;
        let bytes = bytes.strip_prefix(&[0xEF, 0xBB, 0xBF]).unwrap_or(&bytes);
        let xml = std::str::from_utf8(bytes).map_err(|error| LangError::Xml {
            path: path.to_path_buf(),
            message: format!("invalid UTF-8: {error}"),
        })?;
        let latest_update = fs::metadata(path)
            .map_err(|source| LangError::Io {
                path: path.to_path_buf(),
                source,
            })?
            .modified()
            .unwrap_or(SystemTime::UNIX_EPOCH);
        let file_name = path
            .file_stem()
            .and_then(|stem| stem.to_str())
            .unwrap_or_default()
            .to_owned();

        parse_language_file(xml, path, file_name, latest_update)
    }

    /// First `<string key="...">` values in document order, matching
    /// `Doc.Descendants("string").FirstOrDefault(...)`.
    pub fn values(&self, key: &str) -> Option<&[String]> {
        self.strings.get(key).map(Vec::as_slice)
    }

    pub fn contains_key(&self, key: &str) -> bool {
        self.strings.contains_key(key)
    }

    pub fn string_count(&self) -> usize {
        self.strings.len()
    }
}

fn parse_language_file(
    xml: &str,
    path: &Path,
    file_name: String,
    latest_update: SystemTime,
) -> Result<LanguageFile, LangError> {
    let root = parse_document(xml, path)?;
    let language =
        first_descendant(&root, "language").ok_or_else(|| LangError::MissingLanguage {
            path: path.to_path_buf(),
        })?;

    let name = language.attr("name").map(str::to_owned);
    let base = language.attr("base").map(str::to_owned);
    let variant = language.attr("variant").map(str::to_owned);
    let is_default = language.attr("isDefault") == Some("true");
    let lang_code = language.attr("code").map(str::to_owned);

    let mut strings = HashMap::new();
    collect_strings(&root, &mut strings);

    Ok(LanguageFile {
        name,
        base,
        variant,
        is_default,
        lang_code,
        file_name,
        file_path: path.to_path_buf(),
        latest_update,
        strings,
    })
}

struct XmlNode {
    name: String,
    attrs: Vec<(String, String)>,
    children: Vec<XmlNode>,
    /// Full descendant text, equivalent to LINQ to XML's `XElement.Value`.
    text: String,
}

impl XmlNode {
    fn attr(&self, name: &str) -> Option<&str> {
        self.attrs
            .iter()
            .find(|(key, _)| key == name)
            .map(|(_, value)| value.as_str())
    }
}

fn parse_document(xml: &str, path: &Path) -> Result<XmlNode, LangError> {
    let mut reader = Reader::from_str(xml);
    let mut stack: Vec<XmlNode> = Vec::new();
    let mut root: Option<XmlNode> = None;

    loop {
        let event = reader
            .read_event()
            .map_err(|error| xml_error(path, error.to_string()))?;
        match event {
            Event::Start(start) => {
                stack.push(node_from_start(&start, path)?);
            }
            Event::Empty(start) => {
                let node = node_from_start(&start, path)?;
                if let Some(parent) = stack.last_mut() {
                    parent.children.push(node);
                } else {
                    set_root(&mut root, node, path)?;
                }
            }
            Event::End(_) => {
                let node = stack
                    .pop()
                    .ok_or_else(|| xml_error(path, "unexpected closing tag"))?;
                if let Some(parent) = stack.last_mut() {
                    parent.children.push(node);
                } else {
                    set_root(&mut root, node, path)?;
                }
            }
            Event::Text(text) => {
                let decoded = text
                    .unescape()
                    .map_err(|error| xml_error(path, error.to_string()))?;
                append_text(&mut stack, &decoded);
            }
            Event::CData(data) => {
                let decoded = data
                    .decode()
                    .map_err(|error| xml_error(path, error.to_string()))?;
                append_text(&mut stack, &decoded);
            }
            Event::Eof => break,
            Event::Comment(_) | Event::Decl(_) | Event::PI(_) | Event::DocType(_) => {}
        }
    }

    if !stack.is_empty() {
        return Err(xml_error(path, "unclosed XML element"));
    }
    root.ok_or_else(|| xml_error(path, "empty XML document"))
}

fn node_from_start(start: &BytesStart<'_>, path: &Path) -> Result<XmlNode, LangError> {
    let name = String::from_utf8_lossy(start.name().as_ref()).into_owned();
    let mut attrs = Vec::new();
    for attribute in start.attributes() {
        let attribute = attribute.map_err(|error| xml_error(path, error.to_string()))?;
        let key = String::from_utf8_lossy(attribute.key.as_ref()).into_owned();
        let value = attribute
            .unescape_value()
            .map_err(|error| xml_error(path, error.to_string()))?
            .into_owned();
        attrs.push((key, value));
    }
    Ok(XmlNode {
        name,
        attrs,
        children: Vec::new(),
        text: String::new(),
    })
}

fn append_text(stack: &mut [XmlNode], text: &str) {
    // Appending to every open ancestor preserves document order and gives each
    // node the same descendant text as LINQ to XML's XElement.Value.
    for node in stack {
        node.text.push_str(text);
    }
}

fn set_root(root: &mut Option<XmlNode>, node: XmlNode, path: &Path) -> Result<(), LangError> {
    if root.is_some() {
        return Err(xml_error(path, "multiple root elements"));
    }
    *root = Some(node);
    Ok(())
}

fn xml_error(path: &Path, message: impl Into<String>) -> LangError {
    LangError::Xml {
        path: path.to_path_buf(),
        message: message.into(),
    }
}

fn first_descendant<'a>(node: &'a XmlNode, name: &str) -> Option<&'a XmlNode> {
    for child in &node.children {
        if child.name == name {
            return Some(child);
        }
        if let Some(found) = first_descendant(child, name) {
            return Some(found);
        }
    }
    None
}

fn collect_strings(node: &XmlNode, strings: &mut HashMap<String, Vec<String>>) {
    for child in &node.children {
        if child.name == "string"
            && let Some(key) = child.attr("key")
            && !strings.contains_key(key)
        {
            let mut values = Vec::new();
            collect_values(child, &mut values);
            strings.insert(key.to_owned(), values);
        }
        // Nested <string> elements are descendants too and appear in document
        // order after the outer string.
        collect_strings(child, strings);
    }
}

fn collect_values(node: &XmlNode, values: &mut Vec<String>) {
    for child in &node.children {
        if child.name == "value" {
            values.push(child.text.clone());
        }
        collect_values(child, values);
    }
}
