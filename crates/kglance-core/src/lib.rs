pub mod config;
pub mod logger;
pub mod net;
pub mod platform;
pub mod scroll;
pub mod shared_types;
pub mod state;
pub mod storage;
pub mod utils;

pub use config::watcher as config_watcher;
pub use platform::{clipboard, kwin, system_theme, trash, window_state};
pub use scroll::{SmoothScrollMode, SmoothScroller, max_scroll_y};
pub use state::{code_selection, navigation};
pub use storage::{disk_cache, file_watcher, limit, mmap, preloader, read_positions};

pub use clipboard::{copy_image_to_clipboard, copy_to_clipboard};
pub use mmap::MmapFile;
pub use read_positions::{ReadPosition, ReadPositions};
pub use trash::{TrashHistory, TrashedItem, move_to_trash, restore_trashed_item};

/// Type-erased thread-safe payload for decoupling `Message` from heavy parser types.
#[derive(Clone)]
pub struct OpaquePayload(pub std::sync::Arc<dyn std::any::Any + Send + Sync>);

impl OpaquePayload {
    pub fn new<T: Send + Sync + 'static>(val: T) -> Self {
        Self(std::sync::Arc::new(val))
    }

    pub fn from_arc<T: Send + Sync + 'static>(arc: std::sync::Arc<T>) -> Self {
        Self(arc)
    }

    pub fn downcast_ref<T: 'static>(&self) -> Option<&T> {
        self.0.downcast_ref::<T>()
    }

    pub fn downcast_arc<T: Send + Sync + 'static>(self) -> Result<std::sync::Arc<T>, Self> {
        std::sync::Arc::downcast::<T>(self.0).map_err(Self)
    }
}

impl std::fmt::Debug for OpaquePayload {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_tuple("OpaquePayload").finish()
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ParserCapabilities {
    pub is_slow: bool,
    pub max_file_size: u64,
    pub allow_preload: bool,
}

impl Default for ParserCapabilities {
    fn default() -> Self {
        Self {
            is_slow: false,
            max_file_size: 10 * storage::limit::GB,
            allow_preload: true,
        }
    }
}

pub trait DaemonPreviewer: Send + Sync {
    fn parse_opaque(&self, path: &std::path::Path) -> Result<OpaquePayload, String>;
    fn is_slow_to_parse(&self, path: &std::path::Path) -> bool;
}
