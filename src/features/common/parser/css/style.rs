//! Pure, UI-independent CSS computed style types shared by EPUB and Markdown.

/// Horizontal text alignment.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum TextAlign {
    #[default]
    Left,
    Center,
    Right,
    Justify,
}

/// Vertical alignment for inline/superscript/subscript elements.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum VerticalAlign {
    Super,
    Sub,
}

/// CSS `display` mode.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Display {
    #[default]
    Block,
    Inline,
    InlineBlock,
    Flex,
    None,
}

/// CSS `text-transform` mode.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum TextTransform {
    #[default]
    None,
    Uppercase,
    Lowercase,
    Capitalize,
}

/// Four-sided spacing (margin or padding) in logical pixels.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct BoxSpacing {
    pub top: Option<f32>,
    pub right: Option<f32>,
    pub bottom: Option<f32>,
    pub left: Option<f32>,
}

/// Border properties for a box.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct BorderStyle {
    pub width: Option<f32>,
    pub color: Option<[u8; 4]>,
    pub radius: Option<f32>,
}

/// Resolved CSS style properties for a block or inline element.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct ComputedStyle {
    pub display: Display,
    pub align: TextAlign,
    pub text_indent: f32,
    pub is_bold: bool,
    pub is_italic: bool,
    pub text_transform: TextTransform,
    pub is_underline: bool,
    pub is_strikethrough: bool,
    pub is_hidden: bool,
    pub list_style_type_none: bool,
    pub font_scale: Option<f32>,
    pub line_height: Option<f32>,
    pub font_family: Option<String>,
    pub vertical_align: Option<VerticalAlign>,
    pub margin: BoxSpacing,
    pub padding: BoxSpacing,
    pub border: BorderStyle,
    pub width: Option<f32>,
    pub max_width: Option<f32>,
    pub height: Option<f32>,
    pub color: Option<[u8; 4]>,
    pub background_color: Option<[u8; 4]>,
    pub white_space_nowrap: bool,
}

impl ComputedStyle {
    /// Returns true when `text-transform: uppercase` is active.
    pub fn is_uppercase(&self) -> bool {
        self.text_transform == TextTransform::Uppercase
    }

    /// Effective left indentation combining margin-left and padding-left, clamped to `[0.0, 250.0]`.
    pub fn effective_margin_left(&self) -> f32 {
        (self.margin.left.unwrap_or(0.0) + self.padding.left.unwrap_or(0.0)).clamp(0.0, 250.0)
    }

    /// Inherit inheritable properties from a parent `ComputedStyle` when not explicitly set.
    pub fn inherit_from(&mut self, parent: &ComputedStyle) {
        if self.color.is_none() {
            self.color = parent.color;
        }
        if self.font_family.is_none() {
            self.font_family = parent.font_family.clone();
        }
        if self.font_scale.is_none() {
            self.font_scale = parent.font_scale;
        }
        if self.line_height.is_none() {
            self.line_height = parent.line_height;
        }
        if self.align == TextAlign::Left && parent.align != TextAlign::Left {
            self.align = parent.align;
        }
        if !self.is_bold && parent.is_bold {
            self.is_bold = true;
        }
        if !self.is_italic && parent.is_italic {
            self.is_italic = true;
        }
        if self.text_transform == TextTransform::None
            && parent.text_transform != TextTransform::None
        {
            self.text_transform = parent.text_transform;
        }
    }
}
