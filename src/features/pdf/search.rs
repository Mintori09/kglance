pub use kglance_pdf::search::*;

/// Searches the PDF text lazily around visible/current viewport.
/// If text for nearby pages is not yet extracted, extracts it on-demand from the document path.
pub fn update_search_results(
    pdf_state: &mut crate::core::PdfState,
    doc_path: Option<&std::path::Path>,
    query: &str,
) {
    let query_trimmed = query.trim();
    if query_trimmed.is_empty() || pdf_state.page_count == 0 {
        pdf_state.search.matches.clear();
        pdf_state.search.active_match_index = 0;
        return;
    }

    let current_page = pdf_state
        .visible_page
        .load(std::sync::atomic::Ordering::Relaxed)
        .min(pdf_state.page_count.saturating_sub(1));

    // Lazy window around visible page
    let radius = 10;
    let start_page = current_page.saturating_sub(radius);
    let end_page = (current_page + radius).min(pdf_state.page_count.saturating_sub(1));

    // If doc_path is available, extract missing text for the window
    if let Some(path) = doc_path {
        let missing_pages: Vec<usize> = (start_page..=end_page)
            .filter(|&p| p < pdf_state.page_texts.len() && pdf_state.page_texts[p].is_none())
            .collect();

        if !missing_pages.is_empty() {
            let extracted =
                crate::features::pdf::parser::extract_pdf_pages_text_batch(path, &missing_pages);
            for (p, text_opt) in extracted {
                if p < pdf_state.page_texts.len() {
                    pdf_state.page_texts[p] = text_opt;
                }
            }
        }
    }

    // Match across all currently loaded page texts
    let mut all_matches = Vec::new();
    for page_text in pdf_state.page_texts.iter().flatten() {
        let page_matches = find_matches_in_page(page_text, query_trimmed);
        all_matches.extend(page_matches);
    }

    // Sort matches by page_index, then line_index, then char_start
    all_matches.sort_by(|a, b| {
        a.page_index
            .cmp(&b.page_index)
            .then_with(|| a.line_index.cmp(&b.line_index))
            .then_with(|| a.char_start.cmp(&b.char_start))
    });

    // Try to find the closest match starting from current visible page
    let first_visible_or_after = all_matches
        .iter()
        .position(|m| m.page_index >= current_page)
        .unwrap_or(0);

    pdf_state.search.matches = all_matches;
    pdf_state.search.active_match_index = first_visible_or_after;
    pdf_state.search.update_info();
}

pub fn scroll_to_match(
    pdf_state: &mut crate::core::PdfState,
    match_item: &PdfSearchMatch,
) -> iced::Task<kglance_messages::Message> {
    let page = match_item.page_index;
    let page_y = pdf_state.page_y_offsets.get(page).copied().unwrap_or(0.0);

    let display_w = if pdf_state.display_width > 0.0 {
        pdf_state.display_width
    } else {
        pdf_state.desired_width
    };

    let pts_w = pdf_state
        .page_dimensions
        .get(page)
        .map(|d| d.width_pts)
        .unwrap_or(595.0)
        .max(1.0);

    let scale = display_w / pts_w;
    let match_y_on_page = match_item.rect[1].min(match_item.rect[3]) * scale;

    let target_y = (page_y + match_y_on_page - 150.0).max(0.0);
    let max_y = crate::core::scroll::max_scroll_y(
        pdf_state.total_content_height,
        pdf_state.viewport_height,
    );
    let clamped_y = target_y.clamp(0.0, max_y);

    pdf_state.scroll_controller.stop(pdf_state.scroll_y);
    pdf_state
        .smooth_scroll
        .start_navigation(pdf_state.scroll_y, clamped_y, max_y);

    pdf_state.current_page = page;
    pdf_state
        .visible_page
        .store(page, std::sync::atomic::Ordering::Relaxed);

    iced::widget::operation::scroll_to(
        "content_scroll",
        iced::widget::operation::AbsoluteOffset {
            x: 0.0,
            y: clamped_y,
        },
    )
}

pub fn handle_search_open(
    host: &mut impl super::update::PdfHost,
) -> iced::Task<kglance_messages::Message> {
    let pdf_state = crate::features::pdf::update::active_pdf_state_mut(host);
    pdf_state.search.open();
    iced::widget::operation::focus(SEARCH_INPUT_ID)
}

pub fn handle_search_close(
    host: &mut impl super::update::PdfHost,
) -> iced::Task<kglance_messages::Message> {
    let pdf_state = crate::features::pdf::update::active_pdf_state_mut(host);
    pdf_state.search.close();
    iced::Task::none()
}

pub fn handle_search_query_changed(
    host: &mut impl super::update::PdfHost,
    query: String,
) -> iced::Task<kglance_messages::Message> {
    let doc_path = if host.state_mut().file_name.is_empty() {
        None
    } else {
        Some(std::path::PathBuf::from(&host.state_mut().file_name))
    };
    let pdf_state = crate::features::pdf::update::active_pdf_state_mut(host);
    pdf_state.search.query = query.clone();

    update_search_results(pdf_state, doc_path.as_deref(), &query);

    if let Some(first_match) = pdf_state.search.current_match().cloned() {
        scroll_to_match(pdf_state, &first_match)
    } else {
        iced::Task::none()
    }
}

pub fn handle_search_next(
    host: &mut impl super::update::PdfHost,
) -> iced::Task<kglance_messages::Message> {
    let pdf_state = crate::features::pdf::update::active_pdf_state_mut(host);
    if let Some(next_match) = pdf_state.search.next_match().cloned() {
        scroll_to_match(pdf_state, &next_match)
    } else {
        iced::Task::none()
    }
}

pub fn handle_search_prev(
    host: &mut impl super::update::PdfHost,
) -> iced::Task<kglance_messages::Message> {
    let pdf_state = crate::features::pdf::update::active_pdf_state_mut(host);
    if let Some(prev_match) = pdf_state.search.prev_match().cloned() {
        scroll_to_match(pdf_state, &prev_match)
    } else {
        iced::Task::none()
    }
}

#[cfg(test)]
#[path = "search_tests.rs"]
mod tests;
