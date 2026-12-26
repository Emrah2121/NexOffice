use std::sync::Arc;

use serde::{Deserialize, Deserializer, Serialize, Serializer};

/// `0xRRGGBB`, written as `#rrggbb` for the interface.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Color(pub u32);

impl Color {
    pub fn parse(text: &str) -> Option<Self> {
        let hex = text.trim_start_matches('#');
        // Files write AARRGGBB.
        let hex = if hex.len() == 8 { hex.get(2..)? } else { hex };
        (hex.len() == 6)
            .then(|| u32::from_str_radix(hex, 16).ok().map(Self))
            .flatten()
    }

    pub fn argb(self) -> String {
        format!("FF{:06X}", self.0)
    }

    pub fn hex(self) -> String {
        format!("{:06X}", self.0)
    }

    /// Lightens (positive) or darkens (negative), as theme tints do.
    pub fn tint(self, tint: f64) -> Self {
        if tint == 0.0 {
            return self;
        }
        let rgb = [16, 8, 0].map(|s| f64::from(self.0 >> s & 255) / 255.0);
        let max = rgb.iter().copied().fold(0.0, f64::max);
        let min = rgb.iter().copied().fold(1.0, f64::min);
        let light = f64::midpoint(max, min);
        let target = if tint < 0.0 {
            light * (1.0 + tint)
        } else {
            light * (1.0 - tint) + tint
        }
        .clamp(0.0, 1.0);
        let spread = max - min;
        let saturation = if spread == 0.0 {
            0.0
        } else {
            spread / (1.0 - (2.0 * light - 1.0).abs())
        };
        // Same hue and saturation at the new lightness.
        let new_spread = saturation * (1.0 - (2.0 * target - 1.0).abs());
        let low = target - new_spread / 2.0;
        let part = |v: f64| {
            let v = if spread == 0.0 {
                target
            } else {
                low + (v - min) / spread * new_spread
            };
            (v * 255.0).round().clamp(0.0, 255.0) as u32
        };
        Self(part(rgb[0]) << 16 | part(rgb[1]) << 8 | part(rgb[2]))
    }
}

impl Serialize for Color {
    fn serialize<S: Serializer>(&self, s: S) -> Result<S::Ok, S::Error> {
        s.serialize_str(&format!("#{:06x}", self.0))
    }
}

impl<'de> Deserialize<'de> for Color {
    fn deserialize<D: Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        let text = String::deserialize(d)?;
        Self::parse(&text).ok_or_else(|| serde::de::Error::custom("invalid color"))
    }
}

macro_rules! choices {
    ($(#[$meta:meta])* $name:ident { $($variant:ident = $file:literal),* $(,)? }) => {
        $(#[$meta])*
        #[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
        #[serde(rename_all = "lowercase")]
        pub enum $name { $($variant),* }
        impl $name {
            pub fn as_str(self) -> &'static str {
                match self { $(Self::$variant => $file),* }
            }
            pub fn parse(text: &str) -> Option<Self> {
                Some(match text { $($file => Self::$variant,)* _ => return None })
            }
        }
    };
}

choices!(HAlign { Left = "left", Center = "center", Right = "right", Justify = "justify", Fill = "fill" });
choices!(VAlign { Top = "top", Center = "center", Bottom = "bottom" });
choices!(LineStyle {
    Thin = "thin", Medium = "medium", Thick = "thick", Dashed = "dashed", Dotted = "dotted",
    Double = "double", Hair = "hair",
});

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct Border {
    pub style: LineStyle,
    pub color: Color,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Style {
    pub font: Arc<str>,
    pub size: f64,
    pub bold: bool,
    pub italic: bool,
    pub underline: bool,
    pub strike: bool,
    pub color: Option<Color>,
    pub fill: Option<Color>,
    pub align: Option<HAlign>,
    pub valign: VAlign,
    pub wrap: bool,
    pub indent: u32,
    /// Top, right, bottom, left.
    pub borders: [Option<Border>; 4],
    pub format: Arc<str>,
    /// Index of the format in the file it came from. Saving starts from that record, so
    /// properties NexOffice does not show are kept.
    #[serde(skip)]
    pub base: Option<u32>,
}

impl Default for Style {
    fn default() -> Self {
        Self {
            font: "Calibri".into(),
            size: 11.0,
            bold: false,
            italic: false,
            underline: false,
            strike: false,
            color: None,
            fill: None,
            align: None,
            valign: VAlign::Bottom,
            wrap: false,
            indent: 0,
            borders: [None; 4],
            format: "General".into(),
            base: None,
        }
    }
}

/// Distinguishes "set to nothing" (`null`) from "leave alone" (missing).
fn nullable<'de, T: Deserialize<'de>, D: Deserializer<'de>>(
    d: D,
) -> Result<Option<Option<T>>, D::Error> {
    Option::deserialize(d).map(Some)
}

#[derive(Debug, Clone, Default, Deserialize)]
#[serde(rename_all = "camelCase", default, deny_unknown_fields)]
pub struct StylePatch {
    pub font: Option<Arc<str>>,
    pub size: Option<f64>,
    pub bold: Option<bool>,
    pub italic: Option<bool>,
    pub underline: Option<bool>,
    pub strike: Option<bool>,
    #[serde(deserialize_with = "nullable")]
    pub color: Option<Option<Color>>,
    #[serde(deserialize_with = "nullable")]
    pub fill: Option<Option<Color>>,
    #[serde(deserialize_with = "nullable")]
    pub align: Option<Option<HAlign>>,
    pub valign: Option<VAlign>,
    pub wrap: Option<bool>,
    pub indent: Option<u32>,
    pub format: Option<Arc<str>>,
    pub borders: Option<BorderPatch>,
}

#[derive(Debug, Clone, Copy, Deserialize)]
pub struct BorderPatch {
    pub which: BorderSet,
    pub line: Border,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum BorderSet {
    All,
    Outer,
    None,
    Top,
    Bottom,
    Left,
    Right,
}

impl StylePatch {
    /// `edges` tells which sides of the selection the cell touches: top, right, bottom, left.
    pub fn apply(&self, style: &mut Style, edges: [bool; 4]) {
        macro_rules! set {
            ($($field:ident),*) => { $(if let Some(v) = &self.$field { style.$field = v.clone(); })* };
        }
        set!(
            font, bold, italic, underline, strike, color, fill, align, valign, wrap, format
        );
        if let Some(size) = self.size {
            style.size = size.clamp(1.0, 409.0);
        }
        if let Some(indent) = self.indent {
            style.indent = indent.min(15);
            // An indent needs a side to start from.
            if style.indent > 0 && !matches!(style.align, Some(HAlign::Left | HAlign::Right)) {
                style.align = Some(HAlign::Left);
            }
        }
        if let Some(b) = self.borders {
            let sides: [bool; 4] = match b.which {
                BorderSet::All => [true; 4],
                BorderSet::Outer => edges,
                BorderSet::None => {
                    style.borders = [None; 4];
                    return;
                }
                BorderSet::Top => [edges[0], false, false, false],
                BorderSet::Right => [false, edges[1], false, false],
                BorderSet::Bottom => [false, false, edges[2], false],
                BorderSet::Left => [false, false, false, edges[3]],
            };
            for (side, on) in style.borders.iter_mut().zip(sides) {
                if on {
                    *side = Some(b.line);
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn colors() {
        assert_eq!(Color::parse("FF4472C4"), Some(Color(0x4472C4)));
        assert_eq!(Color::parse("#zzzzzz"), None);
        assert_eq!(Color(0x000000).tint(0.5), Color(0x808080));
        assert_eq!(Color(0xFFFFFF).tint(-0.25), Color(0xBFBFBF));
        assert_eq!(Color(0x4472C4).tint(0.6), Color(0xB4C7E7));
    }

    #[test]
    fn patches_tell_null_from_missing() {
        let patch: StylePatch = serde_json::from_str(r#"{"fill":null,"bold":true}"#).unwrap();
        let mut style = Style {
            fill: Some(Color(1)),
            color: Some(Color(2)),
            ..Style::default()
        };
        patch.apply(&mut style, [false; 4]);
        assert_eq!(
            (style.fill, style.color, style.bold),
            (None, Some(Color(2)), true)
        );
    }
}
