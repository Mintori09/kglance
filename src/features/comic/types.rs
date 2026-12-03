use std::collections::{HashMap, HashSet};

pub use crate::core::config::ComicReadingMode;

pub const MAX_CACHED_PAGES: usize = 16;
pub const COMIC_CONTINUOUS_SCROLL_ID: &str = "comic_continuous_scroll";
pub const COMIC_SINGLE_SCROLL_ID: &str = "comic_single_scroll";
pub const DEFAULT_COMIC_PAGE_WIDTH: f32 = 900.0;
pub const DEFAULT_COMIC_PAGE_HEIGHT: f32 = 800.0;
pub const CONTINUOUS_PAGE_SPACING: f32 = 0.0;
pub const CONTINUOUS_MAX_PAGE_WIDTH: f32 = 960.0;
pub const CONTINUOUS_TOP_PADDING: f32 = 0.0;
pub const DEFAULT_COMIC_ZOOM: f32 = 1.0;
pub const MIN_COMIC_ZOOM: f32 = 0.5;
pub const MAX_COMIC_ZOOM: f32 = 3.0;
pub const COMIC_ZOOM_STEP: f32 = 0.15;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum ComicFitMode {
    #[default]
    FitBoth,
    FitWidth,
    FitHeight,
}

impl ComicFitMode {
    pub fn next(self) -> Self {
        match self {
            Self::FitBoth => Self::FitWidth,
            Self::FitWidth => Self::FitHeight,
            Self::FitHeight => Self::FitBoth,
        }
    }

    pub fn display_label(self) -> &'static str {
        match self {
            Self::FitBoth => "Fit both",
            Self::FitWidth => "Fit width",
            Self::FitHeight => "Fit height",
        }
    }
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct ComicMetadata {
    pub title: Option<String>,
    pub series: Option<String>,
    pub number: Option<String>,
    pub summary: Option<String>,
    pub page_count: usize,
    pub manga: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ComicPageInfo {
    pub entry_name: String,
    pub page_index: usize,
}

#[derive(Debug, Clone, Default)]
pub struct ComicState {
    pub file_path: String,
    pub current_page: usize,
    pub total_pages: usize,
    pub pages: Vec<ComicPageInfo>,
    pub metadata: ComicMetadata,
    pub reading_mode: ComicReadingMode,
    pub fit_mode: ComicFitMode,
    pub current_image: Option<iced::widget::image::Handle>,
    pub is_loading_page: bool,
    pub page_error: Option<String>,
    pub page_cache: HashMap<usize, iced::widget::image::Handle>,
    pub page_dimensions: HashMap<usize, (u32, u32)>,
    pub in_flight_pages: HashSet<usize>,
    pub failed_pages: HashMap<usize, String>,
    pub scroll_offset: f32,
    pub viewport_width: f32,
    pub viewport_height: f32,
    pub zoom_scale: f32,
    pub show_sidebar: bool,
}

impl ComicState {
    pub fn new(
        file_path: String,
        pages: Vec<ComicPageInfo>,
        metadata: ComicMetadata,
        first_page_handle: Option<iced::widget::image::Handle>,
    ) -> Self {
        let total_pages = pages.len();
        let mut page_cache = HashMap::new();
        if let Some(ref handle) = first_page_handle {
            page_cache.insert(0, handle.clone());
        }

        Self {
            file_path,
            current_page: 0,
            total_pages,
            pages,
            metadata,
            reading_mode: ComicReadingMode::default(),
            fit_mode: ComicFitMode::FitBoth,
            current_image: first_page_handle,
            is_loading_page: false,
            page_error: None,
            page_cache,
            page_dimensions: HashMap::new(),
            in_flight_pages: HashSet::new(),
            failed_pages: HashMap::new(),
            scroll_offset: 0.0,
            viewport_width: DEFAULT_COMIC_PAGE_WIDTH,
            viewport_height: DEFAULT_COMIC_PAGE_HEIGHT,
            zoom_scale: DEFAULT_COMIC_ZOOM,
            show_sidebar: false,
        }
    }

    pub fn current_entry_name(&self) -> Option<&str> {
        self.pages
            .get(self.current_page)
            .map(|p| p.entry_name.as_str())
    }

    pub fn set_page(&mut self, page: usize) -> bool {
        if self.total_pages == 0 || page >= self.total_pages {
            return false;
        }

        self.current_page = page;
        self.page_error = None;
        if let Some(cached) = self.page_cache.get(&page) {
            self.current_image = Some(cached.clone());
            self.is_loading_page = false;
        } else {
            self.current_image = None;
            self.is_loading_page = true;
        }
        true
    }

    pub fn cache_page(&mut self, page: usize, handle: iced::widget::image::Handle) {
        if !self.page_cache.contains_key(&page) && self.page_cache.len() >= MAX_CACHED_PAGES {
            // Retain pages closest to current_page, prune farthest
            let mut keys: Vec<usize> = self.page_cache.keys().copied().collect();
            let current = self.current_page;
            keys.sort_by_key(|&idx| usize::abs_diff(idx, current));

            if let Some(&farthest) = keys.last() {
                if usize::abs_diff(page, current) >= usize::abs_diff(farthest, current) {
                    // Incoming page is stale/out-of-window; do not evict a closer page
                    return;
                }
                self.page_cache.remove(&farthest);
            }
        }

        self.failed_pages.remove(&page);
        self.page_cache.insert(page, handle.clone());
        if self.current_page == page {
            self.current_image = Some(handle);
            self.is_loading_page = false;
            self.page_error = None;
        }
    }

    pub fn next_page(&mut self) -> Option<usize> {
        if self.current_page + 1 < self.total_pages {
            let target = self.current_page + 1;
            self.set_page(target);
            Some(target)
        } else {
            None
        }
    }

    pub fn prev_page(&mut self) -> Option<usize> {
        if self.current_page > 0 {
            let target = self.current_page - 1;
            self.set_page(target);
            Some(target)
        } else {
            None
        }
    }

    pub fn jump_pages(&mut self, delta: isize) -> Option<usize> {
        if self.total_pages == 0 {
            return None;
        }

        let new_index = (self.current_page as isize + delta)
            .clamp(0, self.total_pages.saturating_sub(1) as isize) as usize;
        if new_index != self.current_page {
            self.set_page(new_index);
            Some(new_index)
        } else {
            None
        }
    }

    pub fn toggle_fit_mode(&mut self) {
        self.fit_mode = self.fit_mode.next();
    }

    pub fn toggle_reading_mode(&mut self) -> ComicReadingMode {
        self.reading_mode = self.reading_mode.toggle();
        self.reading_mode
    }

    pub fn effective_zoom_scale(&self) -> f32 {
        if self.zoom_scale > 0.0 {
            self.zoom_scale.clamp(MIN_COMIC_ZOOM, MAX_COMIC_ZOOM)
        } else {
            DEFAULT_COMIC_ZOOM
        }
    }

    pub fn continuous_page_width(&self) -> f32 {
        let vw = if self.viewport_width > 1.0 {
            self.viewport_width
        } else {
            DEFAULT_COMIC_PAGE_WIDTH
        };
        let base_w = match self.fit_mode {
            ComicFitMode::FitWidth => vw,
            ComicFitMode::FitBoth | ComicFitMode::FitHeight => vw.min(CONTINUOUS_MAX_PAGE_WIDTH),
        };
        base_w * self.effective_zoom_scale()
    }

    pub fn estimated_page_height(&self, page_index: usize) -> f32 {
        if let Some(&(w, h)) = self.page_dimensions.get(&page_index)
            && w > 0
            && h > 0
        {
            let target_w = self.continuous_page_width();
            return (target_w * (h as f32 / w as f32)).max(1.0);
        }
        (DEFAULT_COMIC_PAGE_HEIGHT * self.effective_zoom_scale()).max(1.0)
    }

    pub fn page_y_offset(&self, page_index: usize) -> f32 {
        let clamped = page_index.min(self.total_pages);
        let pages_h: f32 = (0..clamped)
            .map(|idx| self.estimated_page_height(idx) + CONTINUOUS_PAGE_SPACING)
            .sum();
        CONTINUOUS_TOP_PADDING + pages_h
    }

    pub fn estimate_page_at_scroll(&self, scroll_y: f32, viewport_h: f32) -> usize {
        if self.total_pages == 0 {
            return 0;
        }
        let focal_y = (scroll_y + viewport_h * 0.35).max(0.0);
        let mut y = CONTINUOUS_TOP_PADDING;
        for idx in 0..self.total_pages {
            let page_h = self.estimated_page_height(idx);
            let next_y = y + page_h + CONTINUOUS_PAGE_SPACING;
            if focal_y < next_y || idx + 1 == self.total_pages {
                return idx;
            }
            y = next_y;
        }
        self.total_pages.saturating_sub(1)
    }

    pub fn continuous_prefetch_window(&self) -> Vec<usize> {
        if self.total_pages == 0 {
            return Vec::new();
        }
        let start = self.current_page.saturating_sub(1);
        let end = (self.current_page + 3).min(self.total_pages.saturating_sub(1));
        (start..=end)
            .filter(|idx| {
                !self.page_cache.contains_key(idx)
                    && !self.in_flight_pages.contains(idx)
                    && !self.failed_pages.contains_key(idx)
            })
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn make_state(num_pages: usize) -> ComicState {
        let pages = (0..num_pages)
            .map(|i| ComicPageInfo {
                entry_name: format!("page_{i:02}.jpg"),
                page_index: i,
            })
            .collect();
        ComicState::new(
            "test.cbz".to_string(),
            pages,
            ComicMetadata::default(),
            None,
        )
    }

    #[test]
    fn test_reading_mode_toggle() {
        let mut state = make_state(3);
        assert_eq!(state.reading_mode, ComicReadingMode::Continuous);
        assert_eq!(state.toggle_reading_mode(), ComicReadingMode::SinglePage);
        assert!(!state.reading_mode.is_continuous());
        assert_eq!(state.toggle_reading_mode(), ComicReadingMode::Continuous);
        assert!(state.reading_mode.is_continuous());
    }

    #[test]
    fn test_continuous_y_offsets_and_page_estimation() {
        let mut state = make_state(4);
        state.viewport_width = 800.0;
        // 800x1200 -> at 800px width, height is 1200.0
        state.page_dimensions.insert(0, (800, 1200));
        state.page_dimensions.insert(1, (800, 1000));

        assert!((state.estimated_page_height(0) - 1200.0).abs() < 0.01);
        assert!((state.estimated_page_height(1) - 1000.0).abs() < 0.01);
        assert!((state.estimated_page_height(2) - DEFAULT_COMIC_PAGE_HEIGHT).abs() < 0.01);

        let y1 = state.page_y_offset(1);
        assert!((y1 - (CONTINUOUS_TOP_PADDING + 1200.0 + CONTINUOUS_PAGE_SPACING)).abs() < 0.01);

        assert_eq!(state.estimate_page_at_scroll(0.0, 600.0), 0);
        assert_eq!(state.estimate_page_at_scroll(y1, 600.0), 1);
    }

    #[test]
    fn test_continuous_prefetch_window_skips_cached_and_in_flight() {
        let mut state = make_state(6);
        state.current_page = 2;
        state.in_flight_pages.insert(1);
        state.failed_pages.insert(3, "corrupt".to_string());
        assert_eq!(state.continuous_prefetch_window(), vec![2, 4, 5]);
    }

    #[test]
    fn test_cache_page_does_not_evict_on_reinsert_or_stale_far_page() {
        let mut state = make_state(60);
        state.current_page = 0;
        let dummy = iced::widget::image::Handle::from_bytes(vec![0u8; 4]);
        for i in 0..MAX_CACHED_PAGES {
            state.cache_page(i, dummy.clone());
        }
        assert_eq!(state.page_cache.len(), MAX_CACHED_PAGES);

        // Re-inserting page 0 must not evict page 15
        state.cache_page(0, dummy.clone());
        assert_eq!(state.page_cache.len(), MAX_CACHED_PAGES);
        assert!(state.page_cache.contains_key(&(MAX_CACHED_PAGES - 1)));

        // Stale out-of-window page 50 must not evict page 15
        state.cache_page(50, dummy);
        assert!(!state.page_cache.contains_key(&50));
        assert!(state.page_cache.contains_key(&(MAX_CACHED_PAGES - 1)));
    }

    #[test]
    fn test_zoom_scale_updates_continuous_page_width() {
        let mut state = make_state(2);
        state.viewport_width = 800.0;
        assert!((state.continuous_page_width() - 800.0).abs() < 0.01);
        state.zoom_scale = 1.5;
        assert!((state.continuous_page_width() - 1200.0).abs() < 0.01);
    }

    #[test]
    fn test_estimated_page_height_scales_fallback_with_zoom() {
        let mut state = make_state(2);
        state.zoom_scale = 1.5;
        assert!((state.estimated_page_height(0) - DEFAULT_COMIC_PAGE_HEIGHT * 1.5).abs() < 0.01);
    }
}
