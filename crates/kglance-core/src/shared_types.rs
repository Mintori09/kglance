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
