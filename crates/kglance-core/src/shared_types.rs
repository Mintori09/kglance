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
