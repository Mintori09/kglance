use crate::features::pdf::update::PdfHost;

pub trait TypstHost: PdfHost {
    fn sync_global_menu_context(&mut self);
}
use crate::app::messages::Message;
use crate::features::pdf::update as pdf;
use iced::Task;

pub fn handle_scrolled(
    host: &mut impl TypstHost,
    viewport: iced::widget::scrollable::Viewport,
) -> Task<Message> {
    pdf::handle_scrolled(host, viewport)
}

pub fn handle_pages_loaded(host: &mut impl TypstHost) -> Task<Message> {
    pdf::pages_loaded(&mut host.state_mut().pdf);
    Task::none()
}

pub fn handle_page_ready(
    host: &mut impl TypstHost,
    index: usize,
    data: Vec<u8>,
    width: u32,
    height: u32,
    page_text: Option<crate::features::pdf::PdfPageText>,
) -> Task<Message> {
    pdf::page_ready(
        &mut host.state_mut().pdf,
        index,
        data,
        width,
        height,
        page_text,
    );
    Task::none()
}

pub fn handle_compile_error(host: &mut impl TypstHost) -> Task<Message> {
    host.state_mut().pdf.active_page_tasks =
        host.state_mut().pdf.active_page_tasks.saturating_sub(1);
    if host.state_mut().typst.error.is_none() {
        host.state_mut().typst.error = Some("Failed to compile Typst document".to_string());
    }
    host.state_mut().typst.show_source = true;
    Task::none()
}

pub fn handle_toggle_source(host: &mut impl TypstHost) -> Task<Message> {
    host.state_mut().typst.show_source = !host.state_mut().typst.show_source;
    host.sync_global_menu_context();
    Task::none()
}

pub fn handle_source_scrolled(
    host: &mut impl TypstHost,
    viewport: iced::widget::scrollable::Viewport,
) -> Task<Message> {
    if host.ctrl_held() {
        return Task::none();
    }
    let y = viewport.absolute_offset().y;
    let vh = viewport.bounds().height;
    let total_h = viewport.content_bounds().height;

    let text_state = &mut host.state_mut().typst.source_text;
    if vh > 0.0 {
        text_state.viewport_height = vh;
    }
    if total_h > 0.0 {
        text_state.total_content_height = total_h;
    }

    let is_interrupted = text_state.scroll_controller.check_interruption(y);
    let is_animating = !is_interrupted
        && (text_state.smooth_scroll.is_animating
            || text_state.scroll_controller.is_animating()
            || text_state.scroll_controller.state() == crate::core::scroll::GestureState::Dragging);
    if is_animating {
        return Task::none();
    }

    let delta_y = (text_state.scroll_y - y).abs();
    let delta_vh = (text_state.viewport_height - vh).abs();
    if delta_y < 1.0 && delta_vh < 1.0 {
        return Task::none();
    }

    text_state.smooth_scroll.stop(y);
    text_state.scroll_controller.stop(y);
    text_state.scroll_y = y;

    let theme = host.state_mut().app_theme;
    crate::features::text::update_tokens_for_viewport(
        &mut host.state_mut().typst.source_text,
        y,
        theme,
    );
    Task::none()
}

pub fn handle_source_wheel_scrolled(
    host: &mut impl TypstHost,
    delta: iced::mouse::ScrollDelta,
) -> Task<Message> {
    if host.ctrl_held() {
        return Task::none();
    }
    let theme = host.state_mut().app_theme;
    crate::features::text::update::handle_text_state_wheel_scrolled(
        &mut host.state_mut().typst.source_text,
        theme,
        "typst_source_scroll",
        delta,
    )
}
