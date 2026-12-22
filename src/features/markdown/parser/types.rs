#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AlertKind {
    Note,
    Tip,
    Important,
    Warning,
    Caution,
}

impl AlertKind {
    pub fn title(self) -> &'static str {
        match self {
            Self::Note => "NOTE",
            Self::Tip => "TIP",
            Self::Important => "IMPORTANT",
            Self::Warning => "WARNING",
            Self::Caution => "CAUTION",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Inline {
    Text(String),
    Bold(Vec<Inline>),
    Italic(Vec<Inline>),
    Strikethrough(Vec<Inline>),
    Underline(Vec<Inline>),
    Code(String),
    Link {
        text: Vec<Inline>,
        url: String,
    },
    Image {
        alt: String,
        url: String,
        width: Option<u32>,
        height: Option<u32>,
    },
    InlineMath(String),
    DisplayMath(String),
    FootnoteReference(String),
    SoftBreak,
    HardBreak,
    Ruby {
        text: String,
        ruby: String,
    },
    Styled {
        color: Option<[u8; 4]>,
        background: Option<[u8; 4]>,
        content: Vec<Inline>,
    },
}

#[derive(Debug, Clone)]
pub struct TableCell {
    pub content: Vec<Inline>,
}

#[derive(Debug, Clone)]
pub struct TableBlock {
    pub headers: Vec<TableCell>,
    pub rows: Vec<Vec<TableCell>>,
    pub column_weights: Vec<u16>,
    pub alignments: Vec<pulldown_cmark::Alignment>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct ImageRowItem {
    pub alt: String,
    pub path: String,
    pub link_url: Option<String>,
    pub width: Option<u32>,
    pub width_percent: Option<f32>,
    pub height: Option<u32>,
}

#[derive(Debug, Clone)]
pub enum FlowItem {
    Text(Vec<Inline>),
    Image(ImageRowItem),
}

#[derive(Debug, Clone)]
pub enum Block {
    Frontmatter(Vec<(String, String)>),
    Heading {
        level: u8,
        content: Vec<Inline>,
        align_center: bool,
    },
    Paragraph(Vec<Inline>),
    CodeBlock {
        lang: Option<String>,
        title: Option<String>,
        code: String,
    },
    Table(TableBlock),
    Mermaid {
        lines: Vec<String>,
        rendered: Option<Vec<u8>>,
    },
    Svg {
        code: String,
        rendered: Option<Vec<u8>>,
    },
    Image {
        alt: String,
        path: String,
        link_url: Option<String>,
        width: Option<u32>,
        height: Option<u32>,
    },
    Audio {
        src: String,
        title: Option<String>,
    },
    Video {
        src: String,
        title: Option<String>,
        poster: Option<String>,
    },
    InlineFlow {
        items: Vec<FlowItem>,
        align_center: bool,
    },
    List {
        ordered: bool,
        start_number: u64,
        items: Vec<ListItem>,
    },
    Quote(Vec<Block>),
    Alert {
        kind: AlertKind,
        content: Vec<Block>,
    },
    FootnoteDefinition {
        label: String,
        content: Vec<Block>,
    },
    HorizontalRule,
    Html(String),
    StyledHtml {
        text: String,
        style: Box<crate::features::common::parser::css::ComputedStyle>,
    },
    Math(String),
}

#[derive(Debug, Clone)]
pub struct ListItem {
    pub is_task: Option<bool>,
    pub content: Vec<Inline>,
    pub sub_blocks: Vec<Block>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct BlockLayout {
    pub estimated_height: f32,
    pub measured_height: Option<f32>,
}

impl BlockLayout {
    #[inline]
    pub fn new(estimated_height: f32) -> Self {
        Self {
            estimated_height,
            measured_height: None,
        }
    }

    #[inline]
    pub fn effective_height(&self) -> f32 {
        self.measured_height.unwrap_or(self.estimated_height)
    }

    #[inline]
    pub fn invalidate_measurement(&mut self) {
        self.measured_height = None;
    }
}

pub fn collect_image_paths(block: &Block, out: &mut Vec<String>) {
    match block {
        Block::Image { path, .. } => {
            out.push(path.clone());
        }
        Block::InlineFlow { items, .. } => {
            for item in items {
                if let FlowItem::Image(img) = item {
                    out.push(img.path.clone());
                }
            }
        }
        Block::List { items, .. } => {
            for item in items {
                for sub in &item.sub_blocks {
                    collect_image_paths(sub, out);
                }
            }
        }
        Block::Quote(blocks)
        | Block::Alert {
            content: blocks, ..
        }
        | Block::FootnoteDefinition {
            content: blocks, ..
        } => {
            for b in blocks {
                collect_image_paths(b, out);
            }
        }
        Block::Frontmatter(_)
        | Block::Heading { .. }
        | Block::Paragraph(_)
        | Block::CodeBlock { .. }
        | Block::Table(_)
        | Block::Mermaid { .. }
        | Block::Svg { .. }
        | Block::Audio { .. }
        | Block::Video { .. }
        | Block::HorizontalRule
        | Block::Html(_)
        | Block::StyledHtml { .. }
        | Block::Math(_) => {}
    }
}

pub fn collect_all_image_paths(blocks: &[Block]) -> Vec<String> {
    let mut paths = Vec::new();
    for block in blocks {
        collect_image_paths(block, &mut paths);
    }
    paths.sort();
    paths.dedup();
    paths
}

pub fn collect_math_formulas(block: &Block, out: &mut Vec<String>) {
    match block {
        Block::Math(latex) => {
            out.push(latex.clone());
        }
        Block::List { items, .. } => {
            for item in items {
                for sub in &item.sub_blocks {
                    collect_math_formulas(sub, out);
                }
            }
        }
        Block::Quote(blocks)
        | Block::Alert {
            content: blocks, ..
        }
        | Block::FootnoteDefinition {
            content: blocks, ..
        } => {
            for b in blocks {
                collect_math_formulas(b, out);
            }
        }
        Block::Frontmatter(_)
        | Block::Heading { .. }
        | Block::Paragraph(_)
        | Block::CodeBlock { .. }
        | Block::Table(_)
        | Block::Mermaid { .. }
        | Block::Svg { .. }
        | Block::Image { .. }
        | Block::Audio { .. }
        | Block::Video { .. }
        | Block::InlineFlow { .. }
        | Block::HorizontalRule
        | Block::Html(_)
        | Block::StyledHtml { .. } => {}
    }
}

pub fn collect_all_math_formulas(blocks: &[Block]) -> Vec<String> {
    let mut formulas = Vec::new();
    for block in blocks {
        collect_math_formulas(block, &mut formulas);
    }
    formulas.sort();
    formulas.dedup();
    formulas
}
