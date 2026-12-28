/// C# `string.Format`-compatible formatter for the subset used by the language
/// files: indexed arguments, escaped braces, alignment, and format suffixes.
///
/// String arguments ignore format suffixes, matching .NET's handling of
/// `System.String` in `String.Format`.
pub fn format_composite(template: &str, args: &[&str]) -> Result<String, FormatError> {
    let mut output = String::with_capacity(template.len());
    let mut chars = template.chars().peekable();

    while let Some(ch) = chars.next() {
        match ch {
            '{' => {
                if chars.peek() == Some(&'{') {
                    chars.next();
                    output.push('{');
                    continue;
                }

                let mut index_digits = String::new();
                while let Some(&next) = chars.peek() {
                    if next.is_ascii_digit() {
                        index_digits.push(next);
                        chars.next();
                    } else {
                        break;
                    }
                }
                if index_digits.is_empty() {
                    return Err(FormatError::new("format item has no index"));
                }
                let index: usize = index_digits
                    .parse()
                    .map_err(|_| FormatError::new("format index is too large"))?;

                // .NET accepts spaces between the index and ',' / ':' / '}'.
                while chars.peek() == Some(&' ') {
                    chars.next();
                }

                let mut alignment = None;
                if chars.peek() == Some(&',') {
                    chars.next();
                    while chars.peek() == Some(&' ') {
                        chars.next();
                    }
                    let left_align = if chars.peek() == Some(&'-') {
                        chars.next();
                        true
                    } else {
                        false
                    };
                    let mut width_digits = String::new();
                    while let Some(&next) = chars.peek() {
                        if next.is_ascii_digit() {
                            width_digits.push(next);
                            chars.next();
                        } else {
                            break;
                        }
                    }
                    if width_digits.is_empty() {
                        return Err(FormatError::new("alignment has no width"));
                    }
                    let width: usize = width_digits
                        .parse()
                        .map_err(|_| FormatError::new("alignment width is too large"))?;
                    // .NET rejects absurdly large widths with FormatException.
                    if width > 1_000_000 {
                        return Err(FormatError::new("alignment width is too large"));
                    }
                    while chars.peek() == Some(&' ') {
                        chars.next();
                    }
                    alignment = Some((left_align, width));
                }

                if chars.peek() == Some(&':') {
                    chars.next();
                    let mut closed = false;
                    for next in chars.by_ref() {
                        if next == '}' {
                            closed = true;
                            break;
                        }
                        if next == '{' {
                            return Err(FormatError::new("invalid character in format string"));
                        }
                    }
                    if !closed {
                        return Err(FormatError::new("unclosed format item"));
                    }
                } else if chars.next() != Some('}') {
                    return Err(FormatError::new("unclosed format item"));
                }

                let arg = args
                    .get(index)
                    .ok_or_else(|| FormatError::new("format index out of range"))?;
                let mut value = (*arg).to_owned();
                if let Some((left_align, width)) = alignment {
                    let len = value.chars().count();
                    if len < width {
                        let padding = " ".repeat(width - len);
                        if left_align {
                            value.push_str(&padding);
                        } else {
                            value.insert_str(0, &padding);
                        }
                    }
                }
                output.push_str(&value);
            }
            '}' => {
                if chars.peek() == Some(&'}') {
                    chars.next();
                    output.push('}');
                } else {
                    return Err(FormatError::new("unescaped closing brace"));
                }
            }
            _ => output.push(ch),
        }
    }

    Ok(output)
}

/// Port of `Extensions.FormatHTML`: escapes `&`, `<`, `>`, and `"`.
pub fn format_html(value: &str) -> String {
    let mut escaped = String::with_capacity(value.len());
    for ch in value.chars() {
        match ch {
            '&' => escaped.push_str("&amp;"),
            '<' => escaped.push_str("&lt;"),
            '>' => escaped.push_str("&gt;"),
            '"' => escaped.push_str("&quot;"),
            _ => escaped.push(ch),
        }
    }
    escaped
}

/// Port of `Extensions.ToBold`.
pub fn to_bold(value: &str) -> String {
    format!("<b>{}</b>", format_html(value))
}

/// Port of `Extensions.ToItalic`.
pub fn to_italic(value: &str) -> String {
    format!("<i>{}</i>", format_html(value))
}

#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
#[error("{message}")]
pub struct FormatError {
    message: String,
}

impl FormatError {
    pub fn new(message: impl Into<String>) -> Self {
        Self {
            message: message.into(),
        }
    }
}
