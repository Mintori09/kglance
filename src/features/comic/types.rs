use std::collections::HashMap;

pub const MAX_CACHED_PAGES: usize = 16;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum ReadingDirection {
    #[default]
    LeftToRight,
    RightToLeft, // Traditional manga reading order
}

impl ReadingDirection {
    pub fn is_manga(self) -> bool {
        matches!(self, Self::RightToLeft)
    }

    pub fn toggle(self) -> Self {
        match self {
            Self::LeftToRight => Self::RightToLeft,
            Self::RightToLeft => Self::LeftToRight,
        }
    }

    pub fn display_label(self) -> &'static str {
        match self {
            Self::LeftToRight => "Comic (LTR)",
            Self::RightToLeft => "Manga (RTL)",
        }
    }
}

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
            Self::FitBoth => "Fit Both",
            Self::FitWidth => "Fit Width",
            Self::FitHeight => "Fit Height",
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
    pub reading_direction: ReadingDirection,
    pub fit_mode: ComicFitMode,
    pub current_image: Option<iced::widget::image::Handle>,
    pub is_loading_page: bool,
    pub page_error: Option<String>,
    pub page_cache: HashMap<usize, iced::widget::image::Handle>,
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

        let reading_direction = if metadata.manga {
            ReadingDirection::RightToLeft
        } else {
            ReadingDirection::LeftToRight
        };

        Self {
            file_path,
            current_page: 0,
            total_pages,
            pages,
            metadata,
            reading_direction,
            fit_mode: ComicFitMode::FitBoth,
            current_image: first_page_handle,
            is_loading_page: false,
            page_error: None,
            page_cache,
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
        if self.page_cache.len() >= MAX_CACHED_PAGES {
            // Retain pages closest to current_page, prune farthest
            let mut keys: Vec<usize> = self.page_cache.keys().copied().collect();
            let current = self.current_page;
            keys.sort_by_key(|&idx| usize::abs_diff(idx, current));

            if let Some(&farthest) = keys.last() {
                self.page_cache.remove(&farthest);
            }
        }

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

    pub fn toggle_reading_direction(&mut self) {
        self.reading_direction = self.reading_direction.toggle();
    }

    pub fn toggle_fit_mode(&mut self) {
        self.fit_mode = self.fit_mode.next();
    }
}
