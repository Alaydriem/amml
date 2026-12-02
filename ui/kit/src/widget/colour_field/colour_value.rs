/// A colour as a setting stores it: RGBA bytes, and whether the alpha is part of the value.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct ColourValue {
    pub rgba: [u8; 4],
    /// The value is `#RRGGBBAA`; otherwise `#RRGGBB` and fully opaque.
    pub alpha: bool,
}

impl ColourValue {
    /// Reads hex digits with an optional `#`, spaces around, in either case. Without alpha: `RRGGBB` or
    /// `RGB`, and the result is opaque. With alpha: also `RRGGBBAA`. Short and six digit forms are
    /// opaque. The field's `alpha` is the mode of the result, whatever was typed.
    pub fn parse(text: &str, alpha: bool) -> Option<Self> {
        let trimmed = text.trim();
        let digits = Self::strip_prefix(trimmed).unwrap_or(trimmed);
        if !digits.chars().all(|c| c.is_ascii_hexdigit()) {
            return None;
        }
        let byte = |index: usize| u8::from_str_radix(digits.get(index * 2..index * 2 + 2)?, 16).ok();
        let nibble = |index: usize| {
            let n = digits.get(index..index + 1).and_then(|d| u8::from_str_radix(d, 16).ok())?;
            Some(n * 17)
        };
        let rgba = match digits.len() {
            3 => [nibble(0)?, nibble(1)?, nibble(2)?, u8::MAX],
            6 => [byte(0)?, byte(1)?, byte(2)?, u8::MAX],
            8 if alpha => [byte(0)?, byte(1)?, byte(2)?, byte(3)?],
            _ => return None,
        };
        Some(Self { rgba, alpha })
    }

    // the most digits the field takes: 6, or 8 with alpha
    fn max_digits(alpha: bool) -> usize {
        if alpha { 8 } else { 6 }
    }

    // `#`, `0x` or `0X` at the start
    fn strip_prefix(text: &str) -> Option<&str> {
        text.strip_prefix('#').or_else(|| text.strip_prefix("0x")).or_else(|| text.strip_prefix("0X"))
    }

    /// Keeps what a colour field takes while typing: hex digits, one leading `#` (a leading `0x`
    /// counts as `#`), at most 6 digits, or 8 with alpha.
    pub fn filter_typing(text: &str, alpha: bool) -> String {
        let mut out = String::new();
        let mut digits = 0;
        let rest = match Self::strip_prefix(text) {
            Some(rest) if !text.starts_with('#') => {
                out.push('#');
                rest
            }
            _ => text,
        };
        for c in rest.chars() {
            if c == '#' && out.is_empty() {
                out.push(c);
            } else if c.is_ascii_hexdigit() && digits < Self::max_digits(alpha) {
                out.push(c);
                digits += 1;
            }
        }
        out
    }

    /// `#RRGGBB` or `#RRGGBBAA`, upper case.
    pub fn hex(self) -> String {
        let [r, g, b, a] = self.rgba;
        if self.alpha { format!("#{r:02X}{g:02X}{b:02X}{a:02X}") } else { format!("#{r:02X}{g:02X}{b:02X}") }
    }

    pub fn color32(self) -> egui::Color32 {
        let [r, g, b, a] = self.rgba;
        egui::Color32::from_rgba_unmultiplied(r, g, b, a)
    }
}
