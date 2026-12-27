//! Pure shared data types used across `kglance-core`, `kglance-messages`, `kglance-ui`, and `kglance-features`.

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ToastAction {
    UndoTrash,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum SettingTab {
    #[default]
    Appearance,
    Window,
    Previews,
    CacheScroll,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum EpubSidebarTab {
    #[default]
    Toc,
    Gallery,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum MarkdownSidebarTab {
    #[default]
    Toc,
    Search,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum PdfSidebarMode {
    #[default]
    Thumbnails,
    Toc,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SortField {
    Name,
    Kind,
    Modified,
    Size,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Default)]
pub struct PdfPosition {
    pub page: usize,
    pub line: usize,
    pub char_idx: usize,
}

#[derive(Debug, Clone, PartialEq)]
pub struct SubtitleEntry {
    pub start_secs: f64,
    pub end_secs: f64,
    pub text: String,
}

#[derive(Debug, Clone, PartialEq)]
pub struct SubtitleTrack {
    pub label: String,
    pub entries: Vec<SubtitleEntry>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LightboxItem {
    pub id: String,
    pub title: Option<String>,
    pub subtitle: String,
    pub link_url: Option<String>,
    pub in_memory_bytes: Option<Vec<u8>>,
}

#[derive(Debug)]
#[allow(dead_code)]
pub struct ImageRef {
    pub alt_text: String,
    pub path: String,
}

#[derive(Debug, Clone, PartialEq)]
pub struct TocEntry {
    pub level: u8,
    pub text: String,
    pub block_index: usize,
    pub y_offset: f32,
}
