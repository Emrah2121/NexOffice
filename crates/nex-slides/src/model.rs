//! The scene the interface edits. Lengths are points.
//!
//! Colours are text: `#rrggbb` or the name of a theme colour such as `accent1`, followed by
//! changes like `;lumMod=75000`, in thousandths of a percent as in the file. They are resolved
//! when drawn, so a different theme changes them and saving keeps the link.
//! Text holds only what is set directly. The rest comes from [`TextStyle`].

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Deck {
    pub width: f64,
    pub height: f64,
    pub themes: Vec<Theme>,
    pub styles: Vec<TextStyle>,
    /// The style of new text boxes and shapes.
    pub text_style: usize,
    pub layouts: Vec<Layout>,
    pub slides: Vec<Slide>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Theme {
    pub part: String,
    pub name: String,
    /// `dk1`, `lt1`, `dk2`, `lt2`, `accent1` to `accent6`, `hlink`, `folHlink`.
    pub colors: BTreeMap<String, String>,
    pub major: String,
    pub minor: String,
}

/// Nine levels, from the outermost to the innermost.
#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
#[serde(transparent)]
pub struct TextStyle(pub Vec<Level>);

#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
pub struct Level {
    pub para: ParaProps,
    pub run: RunProps,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Layout {
    pub part: String,
    pub name: String,
    pub theme: usize,
    pub background: Fill,
    /// What the layout and its master draw behind the slide.
    pub fixed: Vec<Object>,
    /// Empty boxes that a new slide starts with.
    pub placeholders: Vec<Object>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Slide {
    /// Unique among the open slides.
    pub key: String,
    /// The slide in the original file this one is, or was copied from.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub part: Option<String>,
    pub layout: usize,
    /// Its own background. The layout's is used without one.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub background: Option<Fill>,
    #[serde(default)]
    pub hidden: bool,
    /// Whether the layout's fixed objects are shown.
    #[serde(default = "yes")]
    pub fixed: bool,
    pub objects: Vec<Object>,
}

fn yes() -> bool {
    true
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Kind {
    #[default]
    Shape,
    Image,
    /// Kept as it is. It can be moved, not edited.
    Opaque,
}

/// Where an object comes from: a part and the position among the shapes in it.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct Origin {
    pub part: String,
    pub index: usize,
}

#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct Object {
    pub id: u32,
    pub kind: Kind,
    pub name: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub from: Option<Origin>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub placeholder: Option<Placeholder>,
    pub x: f64,
    pub y: f64,
    pub w: f64,
    pub h: f64,
    pub rotation: f64,
    pub flip_h: bool,
    pub flip_v: bool,
    /// A preset name such as `rect` or `ellipse`.
    pub shape: String,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub adjust: Vec<f64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub path: Option<Path>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub fill: Option<Fill>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub line: Option<Line>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub text: Option<TextBody>,
    /// Index into [`Deck::styles`].
    pub style: usize,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub media: Option<String>,
    /// Cut from left, top, right and bottom, as fractions.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub crop: Option<[f64; 4]>,
    #[serde(skip_serializing_if = "String::is_empty")]
    pub alt: String,
    /// What an opaque object is, for people.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub label: Option<String>,
    /// Drawing of a group or table, relative to its top left corner.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub children: Vec<Object>,
    /// The size the children were laid out for.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub inner: Option<[f64; 2]>,
    /// Tables get their size from their rows.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub fixed_size: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Placeholder {
    /// `title`, `ctrTitle`, `subTitle`, `body`, `obj`, `pic`, `dt`, `ftr`, `sldNum`…
    pub kind: String,
    #[serde(default)]
    pub idx: u32,
}

/// An SVG path with its own coordinate size.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Path {
    pub w: f64,
    pub h: f64,
    pub d: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "camelCase")]
pub enum Fill {
    None,
    Solid {
        color: String,
    },
    Gradient {
        /// Position from 0 to 1, and colour.
        stops: Vec<(f64, String)>,
        /// Clockwise degrees from left to right.
        angle: f64,
        #[serde(default)]
        radial: bool,
    },
    Image {
        media: String,
    },
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Line {
    pub color: String,
    pub width: f64,
    /// `solid`, `dash`, `sysDot`…
    pub dash: String,
    #[serde(default)]
    pub head: bool,
    #[serde(default)]
    pub tail: bool,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct TextBody {
    pub paragraphs: Vec<Paragraph>,
    pub anchor: Anchor,
    /// Left, top, right, bottom.
    pub insets: [f64; 4],
    pub wrap: bool,
    pub fit: Fit,
    /// How much shrinking text to fit has reduced it, 1 being full size.
    pub scale: f64,
    /// The part of line spacing taken away by shrinking.
    pub tighten: f64,
    /// Clockwise turn of the text inside the box: 0, 90 or 270.
    pub turn: u16,
}

impl Default for TextBody {
    fn default() -> Self {
        Self {
            paragraphs: Vec::new(),
            anchor: Anchor::Top,
            insets: [7.2, 3.6, 7.2, 3.6],
            wrap: true,
            fit: Fit::None,
            scale: 1.0,
            tighten: 0.0,
            turn: 0,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Anchor {
    Top,
    Middle,
    Bottom,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Fit {
    None,
    Shrink,
    Grow,
}

#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Paragraph {
    pub level: usize,
    #[serde(flatten)]
    pub props: ParaProps,
    pub runs: Vec<Run>,
    /// The original `<a:pPr>`, for what is not in the model.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub xml: Option<String>,
    /// Formatting of the paragraph's end, which an empty paragraph shows.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub end: Option<Box<Run>>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Align {
    Left,
    Center,
    Right,
    Justify,
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Spacing {
    /// Of the line, 1 being single.
    Lines(f64),
    Points(f64),
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "camelCase")]
pub enum Bullet {
    None,
    Char {
        text: String,
    },
    Number {
        /// Such as `arabicPeriod`.
        style: String,
        #[serde(default = "one")]
        start: u32,
    },
}

fn one() -> u32 {
    1
}

#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct ParaProps {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub align: Option<Align>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub margin: Option<f64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub indent: Option<f64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub line: Option<Spacing>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub before: Option<Spacing>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub after: Option<Spacing>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub bullet: Option<Bullet>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub bullet_color: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub bullet_font: Option<String>,
    /// Relative to the text.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub bullet_size: Option<f64>,
}

#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct RunProps {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub size: Option<f64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub bold: Option<bool>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub italic: Option<bool>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub underline: Option<bool>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub strike: Option<bool>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub caps: Option<bool>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub color: Option<String>,
    /// A font name, or `+mj-lt` and `+mn-lt` for the theme's fonts.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub font: Option<String>,
    /// Above (positive) or below the line, as a fraction of the size.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub shift: Option<f64>,
    /// Extra space between letters in points.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub tracking: Option<f64>,
}

#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Run {
    pub text: String,
    #[serde(flatten)]
    pub props: RunProps,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub link: Option<String>,
    /// `slidenum` and other fields.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub field: Option<String>,
    /// The original `<a:rPr>`, for what is not in the model.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub xml: Option<String>,
    /// Whole content that NexOffice cannot edit, such as an equation. `text` stands in for it.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub kept: Option<String>,
}

macro_rules! overlay {
    ($type:ty: $($field:ident),+) => {
        impl $type {
            /// Fills in from `base` what is not set here.
            pub fn or(&mut self, base: &Self) {
                $(if self.$field.is_none() { self.$field.clone_from(&base.$field); })+
            }
        }
    };
}
overlay!(ParaProps: align, margin, indent, line, before, after, bullet, bullet_color, bullet_font, bullet_size);
overlay!(RunProps: size, bold, italic, underline, strike, caps, color, font, shift, tracking);
