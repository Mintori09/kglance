use super::style::{STYLE, lightbox_button_style};
use crate::app::{KglanceApp, Message};
use crate::core::PreviewData;
use crate::features::image::png_to_rgba_handle;
use crate::features::markdown::Block;
use crate::log_debug;
use crate::ui::theme::ColorPalette;
use crate::ui::theme::tokens::border;
use iced::widget::{button, column, container, image, row};
use iced::{Alignment, Border, Element, Length, Task};

fn build_image_card_button<'a>(
    path: &'a str,
    handle: &image::Handle,
    display_w: Option<f32>,
    display_h: Option<f32>,
    fill_width: bool,
    is_epub: bool,
    palette: &'static ColorPalette,
) -> Element<'a, Message> {
    let img = image(handle.clone());
    let img = if fill_width {
        img.width(Length::Fill).height(Length::Shrink)
    } else {
        let img = match display_h {
            Some(h) => img.height(Length::Fixed(h)),
            None => img.height(Length::Shrink),
        };
        match display_w {
            Some(w) => img.width(Length::Fixed(w)),
            None => img.width(Length::Shrink),
        }
    };

    let border_color = palette.base.border;
    let image_card = container(img).style(move |_theme: &iced::Theme| container::Style {
        border: Border {
            color: border_color,
            width: border::THIN,
            radius: STYLE.image.border_radius.into(),
        },
        ..Default::default()
    });

    let path_clone = path.to_string();
    let on_press_msg = if is_epub {
        crate::app::messages::EpubMsg::OpenImageLightbox(path_clone).into()
    } else {
        crate::app::messages::MarkdownMsg::OpenImageLightbox(path_clone).into()
    };

    use crate::ui::theme::tokens::typography;

    let btn = button(image_card)
        .on_press(on_press_msg)
        .style(move |_theme: &iced::Theme, status: button::Status| {
            lightbox_button_style(palette, status, STYLE.image.border_radius)
        })
        .padding(0);

    iced::widget::tooltip(
        btn,
        iced::widget::text("Open image in lightbox").size(typography::CAPTION),
        iced::widget::tooltip::Position::Top,
    )
    .into()
}

pub(crate) fn render_inline_flow<'a>(
    items: &'a [crate::parsers::markdown::FlowItem],
    align_center: bool,
    state: &'a crate::core::MarkdownState,
    ctx: &crate::features::markdown::view::RenderContext<'_>,
) -> Element<'a, Message> {
    use crate::parsers::markdown::FlowItem;

    let all_images_with_percent = !items.is_empty()
        && items.iter().all(|i| matches!(i, FlowItem::Image(_)))
        && items
            .iter()
            .any(|i| matches!(i, FlowItem::Image(img) if img.width_percent.is_some()));

    if all_images_with_percent {
        let img_items: Vec<&crate::parsers::markdown::ImageRowItem> = items
            .iter()
            .filter_map(|i| match i {
                FlowItem::Image(img) => Some(img),
                FlowItem::Text(_) => None,
            })
            .collect();
        let count = img_items.len().max(1) as f32;
        let mut row_children: Vec<Element<'a, Message>> = Vec::with_capacity(img_items.len());

        for item in img_items {
            let filename = std::path::Path::new(&item.path)
                .file_name()
                .and_then(|n| n.to_str());
            let handle = state
                .cached_image_handles
                .get(&item.path)
                .or_else(|| filename.and_then(|f| state.cached_image_handles.get(f)));
            let Some(handle) = handle else {
                continue;
            };

            let cached_size = state
                .cached_image_sizes
                .get(&item.path)
                .copied()
                .or_else(|| filename.and_then(|f| state.cached_image_sizes.get(f).copied()));
            let slot_max_w = match item.width_percent {
                Some(pct) => (STYLE.image.max_width * (pct / 100.0)).max(1.0),
                None => (STYLE.image.max_width / count).max(1.0),
            };
            let (display_w, display_h) =
                crate::parsers::markdown::layout_constants::compute_image_display_size(
                    cached_size,
                    item.width,
                    item.height,
                    slot_max_w,
                );

            let use_fill = item.width_percent.is_some();
            let card = build_image_card_button(
                &item.path,
                handle,
                display_w,
                display_h,
                use_fill,
                ctx.is_epub,
                ctx.palette,
            );

            let slot = if let Some(pct) = item.width_percent {
                container(card)
                    .width(Length::FillPortion((pct.round() as u16).max(1)))
                    .center_x(Length::FillPortion((pct.round() as u16).max(1)))
            } else if item.width.is_some() {
                container(card).width(Length::Shrink)
            } else {
                container(card)
                    .width(Length::FillPortion(1))
                    .center_x(Length::FillPortion(1))
            };
            row_children.push(slot.into());
        }

        if row_children.is_empty() {
            return container(column![]).into();
        }

        let img_row = row(row_children)
            .spacing(STYLE.image.padding[0] as f32)
            .align_y(Alignment::Center);

        let outer = container(img_row).padding(STYLE.image.padding);
        if align_center {
            return outer.center_x(Length::Fill).into();
        }
        return outer.width(Length::Fill).into();
    }

    let img_count = items
        .iter()
        .filter(|i| matches!(i, FlowItem::Image(_)))
        .count()
        .max(1) as f32;
    let mut elements: Vec<Element<'a, Message>> = Vec::with_capacity(items.len());
    let text_align = if align_center {
        iced::alignment::Horizontal::Center
    } else {
        iced::alignment::Horizontal::Left
    };

    for flow_item in items {
        match flow_item {
            FlowItem::Text(inlines) => {
                let text_el =
                    crate::features::markdown::view::components::inline::render_inlines_aligned(
                        inlines,
                        ctx.font_size,
                        None,
                        Some(ctx.palette.base.text),
                        text_align,
                        ctx,
                    );
                elements.push(container(text_el).width(Length::Shrink).into());
            }
            FlowItem::Image(item) => {
                let filename = std::path::Path::new(&item.path)
                    .file_name()
                    .and_then(|n| n.to_str());
                let handle = state
                    .cached_image_handles
                    .get(&item.path)
                    .or_else(|| filename.and_then(|f| state.cached_image_handles.get(f)));
                let Some(handle) = handle else {
                    continue;
                };

                let cached_size = state
                    .cached_image_sizes
                    .get(&item.path)
                    .copied()
                    .or_else(|| filename.and_then(|f| state.cached_image_sizes.get(f).copied()));
                let slot_max_w = match item.width_percent {
                    Some(pct) => (STYLE.image.max_width * (pct / 100.0)).max(1.0),
                    None => (STYLE.image.max_width / img_count).max(1.0),
                };
                let (display_w, display_h) =
                    crate::parsers::markdown::layout_constants::compute_image_display_size(
                        cached_size,
                        item.width,
                        item.height,
                        slot_max_w,
                    );

                let card = build_image_card_button(
                    &item.path,
                    handle,
                    display_w,
                    display_h,
                    false,
                    ctx.is_epub,
                    ctx.palette,
                );
                elements.push(card);
            }
        }
    }

    if elements.is_empty() {
        return container(column![]).into();
    }

    let flow_row = row(elements)
        .spacing(STYLE.image.padding[0] as f32)
        .align_y(Alignment::Center)
        .wrap();

    let outer = container(flow_row).padding(STYLE.image.padding);
    if align_center {
        outer.center_x(Length::Fill).into()
    } else {
        outer.width(Length::Fill).into()
    }
}

pub(crate) fn render_inline_image<'a>(
    path: &'a str,
    _link_url: Option<&'a str>,
    explicit_width: Option<u32>,
    explicit_height: Option<u32>,
    state: &'a crate::core::MarkdownState,
    is_epub: bool,
    palette: &'static ColorPalette,
) -> Element<'a, Message> {
    let filename = std::path::Path::new(path)
        .file_name()
        .and_then(|n| n.to_str());
    let handle = state
        .cached_image_handles
        .get(path)
        .or_else(|| filename.and_then(|f| state.cached_image_handles.get(f)));
    let Some(handle) = handle else {
        return container(column![]).into();
    };

    let cached_size = state
        .cached_image_sizes
        .get(path)
        .copied()
        .or_else(|| filename.and_then(|f| state.cached_image_sizes.get(f).copied()));
    let (display_w, display_h) =
        crate::parsers::markdown::layout_constants::compute_image_display_size(
            cached_size,
            explicit_width,
            explicit_height,
            STYLE.image.max_width,
        );

    let content =
        build_image_card_button(path, handle, display_w, display_h, false, is_epub, palette);

    container(content)
        .center_x(Length::Fill)
        .padding(STYLE.image.padding)
        .width(Length::Fill)
        .into()
}

pub fn handle_mermaid_rendered(
    app: &mut KglanceApp,
    generation_id: usize,
    index: usize,
    png_bytes: Option<Vec<u8>>,
) -> Task<Message> {
    if generation_id
        != app
            .state
            .markdown
            .generation_id
            .load(std::sync::atomic::Ordering::Relaxed)
    {
        log_debug!(
            "Discarding stale MermaidBlockRendered[{}] (msg gen: {}, current gen: {})",
            index,
            generation_id,
            app.state
                .markdown
                .generation_id
                .load(std::sync::atomic::Ordering::Relaxed)
        );
        return Task::none();
    }

    log_debug!(
        "MermaidBlockRendered[{}] png={}",
        index,
        if png_bytes.is_some() { "Some" } else { "None" }
    );
    if let Some(PreviewData::Markdown { blocks, .. }) = app.current_content.as_mut()
        && let Some(Block::Mermaid { rendered, .. }) = blocks.get_mut(index)
    {
        *rendered = png_bytes.clone();
    }
    if let Some(png) = png_bytes {
        if let Some(handle) = png_to_rgba_handle(png) {
            if app.state.markdown.cached_mermaid_handles.len()
                >= crate::features::markdown::types::MAX_MERMAID_HANDLES
                && !app
                    .state
                    .markdown
                    .cached_mermaid_handles
                    .contains_key(&index)
                && let Some(evict_idx) = app
                    .state
                    .markdown
                    .cached_mermaid_handles
                    .keys()
                    .next()
                    .copied()
            {
                app.state.markdown.cached_mermaid_handles.remove(&evict_idx);
            }
            app.state
                .markdown
                .cached_mermaid_handles
                .insert(index, handle);
            log_debug!(
                "Inserted handle at index {}, cache size={}",
                index,
                app.state.markdown.cached_mermaid_handles.len()
            );
        } else {
            log_debug!("png_to_rgba_handle returned None for block[{}]", index);
        }
    }
    Task::none()
}

pub fn handle_markdown_image_loaded(
    app: &mut KglanceApp,
    generation_id: usize,
    path: String,
    payload: Option<crate::features::image::DecodedImagePayload>,
) -> Task<Message> {
    let is_epub = matches!(app.current_content, Some(PreviewData::Epub { .. }));
    let target_gen = if is_epub {
        app.state
            .epub
            .markdown_state
            .generation_id
            .load(std::sync::atomic::Ordering::Relaxed)
    } else {
        app.state
            .markdown
            .generation_id
            .load(std::sync::atomic::Ordering::Relaxed)
    };

    if generation_id != target_gen {
        log_debug!(
            "Discarding stale MarkdownImageLoaded[{}] (msg gen: {}, current gen: {})",
            path,
            generation_id,
            target_gen
        );
        return Task::none();
    }

    log_debug!(
        "MarkdownImageLoaded[{}] payload={}",
        path,
        if payload.is_some() { "Some" } else { "None" }
    );
    if let Some(payload) = payload {
        let (handle, w, h, anim_opt) = (
            payload.handle,
            payload.width,
            payload.height,
            payload.animated_gif,
        );

        let size_changed = if is_epub {
            let old_size = app
                .state
                .epub
                .markdown_state
                .cached_image_sizes
                .get(&path)
                .copied();
            app.state
                .epub
                .markdown_state
                .cached_image_handles
                .insert(path.clone(), handle);
            app.state
                .epub
                .markdown_state
                .cached_image_sizes
                .insert(path.clone(), (w, h));
            if let Some(anim) = anim_opt {
                app.state
                    .epub
                    .markdown_state
                    .animated_gifs
                    .insert(path.clone(), anim);
                if app.state.epub.markdown_state.animation_start_time.is_none() {
                    app.state.epub.markdown_state.animation_start_time =
                        Some(std::time::Instant::now());
                }
            }
            old_size != Some((w, h))
        } else {
            let old_size = app.state.markdown.cached_image_sizes.get(&path).copied();

            // Bounded eviction: enforce MAX_IMAGE_HANDLES
            if app.state.markdown.cached_image_handles.len()
                >= crate::features::markdown::types::MAX_IMAGE_HANDLES
                && !app.state.markdown.cached_image_handles.contains_key(&path)
                && let Some(evict_key) = app
                    .state
                    .markdown
                    .cached_image_handles
                    .keys()
                    .next()
                    .cloned()
            {
                app.state.markdown.cached_image_handles.remove(&evict_key);
                app.state.markdown.cached_image_sizes.remove(&evict_key);
                app.state.markdown.animated_gifs.remove(&evict_key);
            }

            app.state
                .markdown
                .cached_image_handles
                .insert(path.clone(), handle);
            app.state
                .markdown
                .cached_image_sizes
                .insert(path.clone(), (w, h));
            if let Some(anim) = anim_opt {
                app.state.markdown.animated_gifs.insert(path.clone(), anim);
                if app.state.markdown.animation_start_time.is_none() {
                    app.state.markdown.animation_start_time = Some(std::time::Instant::now());
                }
            }
            old_size != Some((w, h))
        };

        if size_changed {
            if is_epub {
                let content_width = app.state.epub_content_width();
                let font_size = app.state.font_size;
                let reading_mode = app.state.config.ui.epub_reading_mode;
                let epub = &mut app.state.epub;
                let blocks = if reading_mode == crate::core::config::EpubReadingMode::Continuous {
                    epub.continuous_blocks.as_slice()
                } else {
                    epub.chapters
                        .get(epub.active_chapter)
                        .map_or([].as_slice(), |c| c.blocks.as_slice())
                };
                crate::features::markdown::force_recompute_markdown_layout(
                    &mut epub.markdown_state,
                    blocks,
                    font_size,
                    content_width,
                );
            } else if let Some(PreviewData::Markdown { ref blocks, .. }) = app.current_content {
                let content_width = app.state.markdown_content_width();
                crate::features::markdown::force_recompute_markdown_layout(
                    &mut app.state.markdown,
                    blocks,
                    app.state.font_size,
                    content_width,
                );
            }
        }
        log_debug!(
            "Inserted image handle for path {}, size={}x{}, cache size={}",
            path,
            w,
            h,
            if is_epub {
                app.state.epub.markdown_state.cached_image_handles.len()
            } else {
                app.state.markdown.cached_image_handles.len()
            }
        );
    }
    Task::none()
}

pub fn handle_markdown_animation_tick(app: &mut KglanceApp) -> Task<Message> {
    let now = std::time::Instant::now();
    let is_epub = matches!(app.current_content, Some(PreviewData::Epub { .. }));
    let md = if is_epub {
        &mut app.state.epub.markdown_state
    } else {
        &mut app.state.markdown
    };

    let Some(start_time) = md.animation_start_time else {
        return Task::none();
    };

    if md.animated_gifs.is_empty() {
        return Task::none();
    }

    let elapsed_ms = now.saturating_duration_since(start_time).as_millis() as u64;

    for (path, anim) in &md.animated_gifs {
        let current_handle = anim.current_frame(elapsed_ms);
        if let Some(cached) = md.cached_image_handles.get_mut(path)
            && cached.id() != current_handle.id()
        {
            *cached = current_handle.clone();
        }
    }

    Task::none()
}

#[cfg(test)]
mod tests {
    use super::*;
    use ::image::codecs::gif::GifEncoder;
    use ::image::{Delay, Frame, RgbaImage};

    fn create_test_gif() -> Vec<u8> {
        let mut buf = Vec::new();
        {
            let mut encoder = GifEncoder::new(&mut buf);
            let frame1 = Frame::from_parts(
                RgbaImage::new(20, 20),
                0,
                0,
                Delay::from_numer_denom_ms(50, 1),
            );
            let frame2 = Frame::from_parts(
                RgbaImage::new(20, 20),
                0,
                0,
                Delay::from_numer_denom_ms(50, 1),
            );
            encoder.encode_frame(frame1).unwrap();
            encoder.encode_frame(frame2).unwrap();
        }
        buf
    }

    #[test]
    fn test_handle_markdown_image_loaded_animated_gif() {
        let mut app = KglanceApp {
            current_content: Some(PreviewData::Markdown {
                blocks: vec![],
                raw_text: String::new(),
            }),
            ..Default::default()
        };
        let gif_bytes = create_test_gif();
        let payload = crate::features::image::decode_image_bytes(gif_bytes);
        let gen_id = app
            .state
            .markdown
            .generation_id
            .load(std::sync::atomic::Ordering::Relaxed);
        let path = "test_animation.gif".to_string();

        let _ = handle_markdown_image_loaded(&mut app, gen_id, path.clone(), payload);

        assert!(app.state.markdown.cached_image_handles.contains_key(&path));
        assert_eq!(
            app.state.markdown.cached_image_sizes.get(&path),
            Some(&(20, 20))
        );
        assert!(app.state.markdown.animated_gifs.contains_key(&path));
        assert!(app.state.markdown.animation_start_time.is_some());

        let initial_handle_id = app.state.markdown.cached_image_handles[&path].id();

        // Advance animation_start_time so elapsed time points to frame 1 (at 60ms)
        app.state.markdown.animation_start_time =
            Some(std::time::Instant::now() - std::time::Duration::from_millis(60));
        let _ = handle_markdown_animation_tick(&mut app);

        let new_handle_id = app.state.markdown.cached_image_handles[&path].id();
        assert_ne!(
            initial_handle_id, new_handle_id,
            "Handle should advance to next frame on tick"
        );
    }
}
