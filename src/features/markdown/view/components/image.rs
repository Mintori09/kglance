use super::style::{STYLE, lightbox_button_style};
use crate::core::KglanceState;
use crate::core::PreviewData;
use crate::features::markdown::Block;
use crate::log_debug;
use crate::ui::theme::ColorPalette;
use crate::ui::theme::tokens::border;
use iced::widget::{button, column, container, image, row};
use iced::{Alignment, Border, Element, Length, Task};
use kglance_messages::Message;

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
        kglance_messages::EpubMsg::OpenImageLightbox(path_clone).into()
    } else {
        kglance_messages::MarkdownMsg::OpenImageLightbox(path_clone).into()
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
    state: &mut KglanceState,
    current_content: Option<&mut PreviewData>,
    generation_id: usize,
    index: usize,
    png_bytes: Option<Vec<u8>>,
) -> Task<Message> {
    if generation_id
        != state
            .markdown
            .generation_id
            .load(std::sync::atomic::Ordering::Relaxed)
    {
        log_debug!(
            "Discarding stale MermaidBlockRendered[{}] (msg gen: {}, current gen: {})",
            index,
            generation_id,
            state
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
    let decoded_handle = png_bytes.as_deref().map(decode_rendered_handle);
    if let Some(PreviewData::Markdown { blocks, .. }) = current_content
        && let Some(Block::Mermaid { rendered, .. }) = blocks.get_mut(index)
    {
        *rendered = png_bytes;
    }
    if let Some(handle) = decoded_handle {
        if state.markdown.cached_mermaid_handles.len()
            >= crate::features::markdown::types::MAX_MERMAID_HANDLES
            && !state.markdown.cached_mermaid_handles.contains_key(&index)
            && let Some(evict_idx) = state.markdown.cached_mermaid_handles.keys().next().copied()
        {
            state.markdown.cached_mermaid_handles.remove(&evict_idx);
        }
        state.markdown.cached_mermaid_handles.insert(index, handle);
        log_debug!(
            "Inserted handle at index {index}, cache size={}",
            state.markdown.cached_mermaid_handles.len()
        );
    }
    Task::none()
}

fn decode_rendered_handle(png: &[u8]) -> iced::widget::image::Handle {
    crate::features::image::update::decode_to_rgba_handle(png)
        .map(|(handle, _, _)| handle)
        .unwrap_or_else(|| {
            log_debug!("RGBA decode failed; falling back to encoded bytes");
            iced::widget::image::Handle::from_bytes(png.to_vec())
        })
}

pub(crate) fn refresh_svg_handles(
    md_state: &mut crate::core::types::MarkdownState,
    blocks: &[Block],
) {
    md_state.cached_svg_handles.clear();
    for (i, block) in blocks.iter().enumerate() {
        if let Block::Svg {
            rendered: Some(png),
            ..
        } = block
        {
            if md_state.cached_svg_handles.len()
                >= crate::features::markdown::types::MAX_SVG_HANDLES
            {
                break;
            }
            md_state
                .cached_svg_handles
                .insert(i, decode_rendered_handle(png));
        }
    }
}

pub(crate) fn spawn_svg_render_tasks(
    blocks: &[Block],
    gen_arc: std::sync::Arc<std::sync::atomic::AtomicUsize>,
    app_theme: crate::ui::theme::color::AppTheme,
) -> Vec<Task<Message>> {
    use std::sync::atomic::Ordering;

    let mut tasks = Vec::new();
    let current_gen = gen_arc.load(Ordering::Relaxed);
    let bg = crate::ui::theme::modern::palette_for(app_theme).code_block_bg;
    let bg_color = resvg::tiny_skia::Color::from_rgba(bg.r, bg.g, bg.b, bg.a);

    for (i, block) in blocks.iter().enumerate() {
        if let Block::Svg {
            code,
            rendered: None,
        } = block
        {
            let svg_code = code.clone();
            let gen_clone = std::sync::Arc::clone(&gen_arc);
            tasks.push(Task::perform(
                async move {
                    if gen_clone.load(Ordering::Relaxed) != current_gen {
                        return kglance_messages::MarkdownMsg::SvgBlockRendered {
                            generation_id: current_gen,
                            index: i,
                            png_bytes: None,
                        }
                        .into();
                    }

                    let png = tokio::task::spawn_blocking(move || {
                        if gen_clone.load(Ordering::Relaxed) != current_gen {
                            return None;
                        }
                        crate::parsers::markdown::render_svg_to_png(&svg_code, bg_color)
                    })
                    .await
                    .unwrap_or_else(|err| {
                        log_debug!("SVG render task failed for block[{i}]: {err}");
                        None
                    });
                    kglance_messages::MarkdownMsg::SvgBlockRendered {
                        generation_id: current_gen,
                        index: i,
                        png_bytes: png,
                    }
                    .into()
                },
                |msg| msg,
            ));
        }
    }
    tasks
}

pub fn handle_svg_rendered(
    state: &mut KglanceState,
    current_content: Option<&mut PreviewData>,
    generation_id: usize,
    index: usize,
    png_bytes: Option<Vec<u8>>,
) -> Task<Message> {
    let is_epub = matches!(current_content, Some(PreviewData::Epub { .. }));
    let target_gen = if is_epub {
        state
            .epub
            .markdown_state
            .svg_generation_id
            .load(std::sync::atomic::Ordering::Relaxed)
    } else {
        state
            .markdown
            .svg_generation_id
            .load(std::sync::atomic::Ordering::Relaxed)
    };

    if generation_id != target_gen {
        log_debug!(
            "Discarding stale SvgBlockRendered[{}] (msg gen: {}, current gen: {})",
            index,
            generation_id,
            target_gen
        );
        return Task::none();
    }

    let decoded_handle = png_bytes.as_deref().map(decode_rendered_handle);

    if is_epub {
        let reading_mode = state.config.ui.epub_reading_mode;
        let blocks = match reading_mode {
            crate::core::config::EpubReadingMode::Continuous => &mut state.epub.continuous_blocks,
            crate::core::config::EpubReadingMode::SingleChapter => {
                let active = state.epub.active_chapter;
                if let Some(ch) = state.epub.chapters.get_mut(active) {
                    &mut ch.blocks
                } else {
                    return Task::none();
                }
            }
        };
        if let Some(Block::Svg { rendered, .. }) = blocks.get_mut(index) {
            *rendered = png_bytes;
        }
    } else if let Some(PreviewData::Markdown { blocks, .. }) = current_content
        && let Some(Block::Svg { rendered, .. }) = blocks.get_mut(index)
    {
        *rendered = png_bytes;
    }

    if let Some(handle) = decoded_handle {
        let md_state = if is_epub {
            &mut state.epub.markdown_state
        } else {
            &mut state.markdown
        };
        if md_state.cached_svg_handles.len() >= crate::features::markdown::types::MAX_SVG_HANDLES
            && !md_state.cached_svg_handles.contains_key(&index)
            && let Some(evict_idx) = md_state.cached_svg_handles.keys().next().copied()
        {
            md_state.cached_svg_handles.remove(&evict_idx);
        }
        md_state.cached_svg_handles.insert(index, handle);
    }
    Task::none()
}

pub fn handle_toggle_diagram_source(
    state: &mut KglanceState,
    current_content: Option<&PreviewData>,
    index: usize,
) -> Task<Message> {
    let md_state = if matches!(current_content, Some(PreviewData::Epub { .. })) {
        &mut state.epub.markdown_state
    } else {
        &mut state.markdown
    };
    if !md_state.diagram_source_blocks.remove(&index) {
        md_state.diagram_source_blocks.insert(index);
    }
    Task::none()
}

pub fn handle_markdown_image_loaded(
    state: &mut KglanceState,
    current_content: Option<&PreviewData>,
    generation_id: usize,
    path: String,
    payload: Option<crate::features::image::DecodedImagePayload>,
) -> Task<Message> {
    let is_epub = matches!(current_content, Some(PreviewData::Epub { .. }));
    let target_gen = if is_epub {
        state
            .epub
            .markdown_state
            .svg_generation_id
            .load(std::sync::atomic::Ordering::Relaxed)
    } else {
        state
            .markdown
            .svg_generation_id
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
            let old_size = state
                .epub
                .markdown_state
                .cached_image_sizes
                .get(&path)
                .copied();
            state
                .epub
                .markdown_state
                .cached_image_handles
                .insert(path.clone(), handle);
            state
                .epub
                .markdown_state
                .cached_image_sizes
                .insert(path.clone(), (w, h));
            if let Some(anim) = anim_opt {
                state
                    .epub
                    .markdown_state
                    .animated_gifs
                    .insert(path.clone(), anim);
                if state.epub.markdown_state.animation_start_time.is_none() {
                    state.epub.markdown_state.animation_start_time =
                        Some(std::time::Instant::now());
                }
            }
            old_size != Some((w, h))
        } else {
            let old_size = state.markdown.cached_image_sizes.get(&path).copied();

            if state.markdown.cached_image_handles.len()
                >= crate::features::markdown::types::MAX_IMAGE_HANDLES
                && !state.markdown.cached_image_handles.contains_key(&path)
                && let Some(evict_key) = state.markdown.cached_image_handles.keys().next().cloned()
            {
                state.markdown.cached_image_handles.remove(&evict_key);
                state.markdown.cached_image_sizes.remove(&evict_key);
                state.markdown.animated_gifs.remove(&evict_key);
            }

            state
                .markdown
                .cached_image_handles
                .insert(path.clone(), handle);
            state
                .markdown
                .cached_image_sizes
                .insert(path.clone(), (w, h));
            if let Some(anim) = anim_opt {
                state.markdown.animated_gifs.insert(path.clone(), anim);
                if state.markdown.animation_start_time.is_none() {
                    state.markdown.animation_start_time = Some(std::time::Instant::now());
                }
            }
            old_size != Some((w, h))
        };

        if size_changed {
            if is_epub {
                let content_width = state.epub_content_width();
                let font_size = state.font_size;
                let reading_mode = state.config.ui.epub_reading_mode;
                let epub = &mut state.epub;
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
            } else if let Some(PreviewData::Markdown { blocks, .. }) = current_content {
                let content_width = state.markdown_content_width();
                crate::features::markdown::force_recompute_markdown_layout(
                    &mut state.markdown,
                    blocks,
                    state.font_size,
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
                state.epub.markdown_state.cached_image_handles.len()
            } else {
                state.markdown.cached_image_handles.len()
            }
        );
    }
    Task::none()
}

pub fn handle_markdown_animation_tick(state: &mut KglanceState, is_epub: bool) -> Task<Message> {
    let now = std::time::Instant::now();
    let md = if is_epub {
        &mut state.epub.markdown_state
    } else {
        &mut state.markdown
    };

    let Some(start_time) = md.animation_start_time else {
        return Task::none();
    };

    if md.animated_gifs.is_empty() {
        return Task::none();
    }

    let elapsed_ms = now.saturating_duration_since(start_time).as_millis() as u64;

    for (path, anim) in &md.animated_gifs {
        if let Some(current_handle) = anim.current_frame(elapsed_ms)
            && let Some(cached) = md.cached_image_handles.get_mut(path)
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
        let mut state = KglanceState::default();
        let content = PreviewData::Markdown {
            blocks: vec![],
            raw_text: String::new(),
        };
        let gif_bytes = create_test_gif();
        let payload = crate::features::image::decode_image_bytes(gif_bytes);
        let gen_id = state
            .markdown
            .generation_id
            .load(std::sync::atomic::Ordering::Relaxed);
        let path = "test_animation.gif".to_string();

        let _ =
            handle_markdown_image_loaded(&mut state, Some(&content), gen_id, path.clone(), payload);

        assert!(state.markdown.cached_image_handles.contains_key(&path));
        assert_eq!(
            state.markdown.cached_image_sizes.get(&path),
            Some(&(20, 20))
        );
        assert!(state.markdown.animated_gifs.contains_key(&path));
        assert!(state.markdown.animation_start_time.is_some());

        let initial_handle_id = state.markdown.cached_image_handles[&path].id();

        // Advance animation_start_time so elapsed time points to frame 1 (at 60ms)
        state.markdown.animation_start_time =
            Some(std::time::Instant::now() - std::time::Duration::from_millis(60));
        let _ = handle_markdown_animation_tick(&mut state, false);

        let new_handle_id = state.markdown.cached_image_handles[&path].id();
        assert_ne!(
            initial_handle_id, new_handle_id,
            "Handle should advance to next frame on tick"
        );
    }
}
