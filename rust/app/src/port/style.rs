//! Colors and text styles in `statusline.json`, turned into ANSI escape codes.

use serde_json::Value;

const RESET: &str = "\x1b[0m";

/// The names a color may have, with their foreground codes (background is +10).
const NAMED: &[(&str, u8)] = &[
    ("black", 30),
    ("red", 31),
    ("green", 32),
    ("yellow", 33),
    ("blue", 34),
    ("magenta", 35),
    ("cyan", 36),
    ("white", 37),
    ("gray", 90),
    ("grey", 90),
    ("bright_black", 90),
    ("bright_red", 91),
    ("bright_green", 92),
    ("bright_yellow", 93),
    ("bright_blue", 94),
    ("bright_magenta", 95),
    ("bright_cyan", 96),
    ("bright_white", 97),
];

const STYLES: &[(&str, &str)] = &[
    ("bold", "1"),
    ("dim", "2"),
    ("italic", "3"),
    ("underline", "4"),
    ("blink", "5"),
    ("inverse", "7"),
    ("strikethrough", "9"),
];

/// The color names, for messages.
pub fn color_names() -> String {
    let names: Vec<&str> = NAMED.iter().map(|(name, _)| *name).collect();
    format!(
        "{}, a number 0-255, or \"#rrggbb\"; chalk names like greenBright work too",
        names.join(", ")
    )
}

/// A color name in one spelling: lowercase, no `_`, `-` or spaces, `bright` first,
/// and chalk's `bg` prefix dropped. `greenBright`, `bright-green` and `bright_green`
/// all become `brightgreen`.
fn canonical(name: &str) -> String {
    let flat: String = name
        .chars()
        .filter(|c| !matches!(c, '_' | '-' | ' '))
        .flat_map(char::to_lowercase)
        .collect();
    let flat = flat.strip_prefix("bg").unwrap_or(&flat);
    match flat.strip_suffix("bright") {
        Some(color) if !color.is_empty() => format!("bright{color}"),
        _ => flat.to_string(),
    }
}

/// The style names, for messages.
pub fn style_names() -> String {
    STYLES
        .iter()
        .map(|(name, _)| *name)
        .collect::<Vec<_>>()
        .join(", ")
}

/// The SGR codes of a piece: styles, then foreground, then background.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Paint(Vec<String>);

impl Paint {
    /// Codes given as text, as in "2;32".
    pub fn raw(codes: &str) -> Self {
        Self(codes.split(';').map(str::to_string).collect())
    }

    /// Wraps `text` in the codes and a reset; plain text when there are none.
    pub fn apply(&self, text: &str) -> String {
        if self.0.is_empty() {
            return text.to_string();
        }
        format!("\x1b[{}m{text}{RESET}", self.0.join(";"))
    }

    /// Reads `color`, `background` and `style` from an entry; errors name the key.
    pub fn read(entry: &serde_json::Map<String, Value>) -> Result<Self, String> {
        let mut codes = Vec::new();
        if let Some(style) = entry.get("style") {
            codes.extend(styles(style)?);
        }
        if let Some(color) = entry.get("color") {
            codes.push(color_code(color, false).map_err(|e| format!("color: {e}"))?);
        }
        if let Some(color) = entry.get("background") {
            codes.push(color_code(color, true).map_err(|e| format!("background: {e}"))?);
        }
        Ok(Self(codes))
    }
}

fn styles(value: &Value) -> Result<Vec<String>, String> {
    let names: Vec<&Value> = match value {
        Value::Array(items) => items.iter().collect(),
        one => vec![one],
    };
    names
        .into_iter()
        .map(|name| {
            let name = name.as_str().unwrap_or_default();
            STYLES
                .iter()
                .find(|(known, _)| *known == name)
                .map(|(_, code)| code.to_string())
                .ok_or_else(|| format!("style: unknown \"{name}\" (use {})", style_names()))
        })
        .collect()
}

fn color_code(value: &Value, background: bool) -> Result<String, String> {
    let shift = if background { 10 } else { 0 };
    let base = if background { "48" } else { "38" };
    if let Some(number) = value.as_u64() {
        return match number {
            0..=255 => Ok(format!("{base};5;{number}")),
            _ => Err(format!("{number} is not 0-255")),
        };
    }
    let text = value.as_str().unwrap_or_default();
    if let Some(hex) = text.strip_prefix('#') {
        let channel = |at: usize| u8::from_str_radix(hex.get(at..at + 2).unwrap_or("x"), 16);
        return match (hex.len(), channel(0), channel(2), channel(4)) {
            (6, Ok(r), Ok(g), Ok(b)) => Ok(format!("{base};2;{r};{g};{b}")),
            _ => Err(format!("\"{text}\" is not #rrggbb")),
        };
    }
    NAMED
        .iter()
        .find(|(name, _)| canonical(name) == canonical(text))
        .map(|(_, code)| (code + shift).to_string())
        .ok_or_else(|| format!("unknown \"{text}\" (use {})", color_names()))
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn paint(value: Value) -> Result<Paint, String> {
        Paint::read(value.as_object().unwrap())
    }

    #[test]
    fn styles_come_before_the_color() {
        let p = paint(json!({"color": "green", "style": "dim"})).unwrap();
        assert_eq!(p.apply("x"), "\x1b[2;32mx\x1b[0m");
    }

    #[test]
    fn numbers_hex_and_backgrounds() {
        let p = paint(json!({"color": 208, "background": "#102030"})).unwrap();
        assert_eq!(p.apply("x"), "\x1b[38;5;208;48;2;16;32;48mx\x1b[0m");
        let p = paint(json!({"background": "blue", "style": ["bold", "underline"]})).unwrap();
        assert_eq!(p.apply("x"), "\x1b[1;4;44mx\x1b[0m");
    }

    #[test]
    fn no_paint_is_plain_text() {
        assert_eq!(paint(json!({})).unwrap().apply("x"), "x");
    }

    #[test]
    fn chalk_style_names_work() {
        for name in [
            "greenBright",
            "bright-green",
            "Bright_Green",
            "BRIGHTGREEN",
            "bgGreenBright",
        ] {
            let p = paint(json!({ "color": name })).unwrap();
            assert_eq!(p.apply("x"), "\x1b[92mx\x1b[0m", "{name}");
        }
        let p = paint(json!({"color": "blackBright", "background": "bgRed"})).unwrap();
        assert_eq!(p.apply("x"), "\x1b[90;41mx\x1b[0m");
        assert!(paint(json!({"color": "bright"})).is_err());
    }

    #[test]
    fn mistakes_name_the_key() {
        assert!(
            paint(json!({"color": "grren"}))
                .unwrap_err()
                .starts_with("color: unknown")
        );
        assert!(paint(json!({"color": 300})).unwrap_err().contains("0-255"));
        assert!(
            paint(json!({"background": "#12"}))
                .unwrap_err()
                .starts_with("background:")
        );
        assert!(
            paint(json!({"style": "loud"}))
                .unwrap_err()
                .starts_with("style: unknown")
        );
    }
}
