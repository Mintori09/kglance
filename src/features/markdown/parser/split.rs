use crate::parsers::markdown::{Block, FlowItem, ImageRowItem, Inline};

pub(crate) fn split_inlines_by_display_math(inlines: Vec<Inline>) -> Vec<Block> {
    let mut blocks = Vec::new();
    let mut current = Vec::new();

    let flush_current = |current: &mut Vec<Inline>, blocks: &mut Vec<Block>| {
        if !current.is_empty() {
            let has_text = current.iter().any(|i| match i {
                Inline::Text(t) => !t.trim().is_empty(),
                Inline::SoftBreak | Inline::HardBreak => false,
                _ => true,
            });
            if has_text {
                blocks.push(Block::Paragraph(std::mem::take(current)));
            } else {
                current.clear();
            }
        }
    };

    for inline in inlines {
        match inline {
            Inline::DisplayMath(latex) => {
                flush_current(&mut current, &mut blocks);
                blocks.push(Block::Math(latex));
            }
            _ => {
                current.push(inline);
            }
        }
    }

    flush_current(&mut current, &mut blocks);
    blocks
}

pub(crate) fn is_single_linked_image(inlines: &[Inline]) -> bool {
    let mut img_count = 0usize;
    for item in inlines {
        match item {
            Inline::Image { .. } => img_count += 1,
            Inline::Text(t) if t.trim().is_empty() => {}
            Inline::SoftBreak | Inline::HardBreak => {}
            _ => return false,
        }
    }
    img_count == 1
}

fn has_non_ws(inlines: &[Inline]) -> bool {
    inlines.iter().any(|i| match i {
        Inline::Text(t) => !t.trim().is_empty(),
        Inline::SoftBreak | Inline::HardBreak => false,
        _ => true,
    })
}

pub(crate) fn split_inlines(inlines: Vec<Inline>) -> Vec<Block> {
    let mut blocks = Vec::new();
    let mut flow_items: Vec<FlowItem> = Vec::new();
    let mut current: Vec<Inline> = Vec::new();

    let flush_text = |current: &mut Vec<Inline>, flow_items: &mut Vec<FlowItem>| {
        if !current.is_empty() {
            if has_non_ws(current) {
                flow_items.push(FlowItem::Text(std::mem::take(current)));
            } else {
                current.clear();
            }
        }
    };

    let flush_flow = |current: &mut Vec<Inline>,
                      flow_items: &mut Vec<FlowItem>,
                      blocks: &mut Vec<Block>| {
        flush_text(current, flow_items);
        match flow_items.len() {
            0 => {}
            1 => match flow_items.remove(0) {
                FlowItem::Text(text) => blocks.push(Block::Paragraph(text)),
                FlowItem::Image(item) => {
                    use crate::features::markdown::vault::{MediaKind, classify_media_source};
                    let title = (!item.alt.is_empty()).then_some(item.alt.clone());
                    match classify_media_source(&item.path) {
                        Some(MediaKind::Audio) => blocks.push(Block::Audio {
                            src: item.path,
                            title,
                        }),
                        Some(MediaKind::Video)
                            if !item.path.trim().to_ascii_lowercase().starts_with("http://")
                                && !item
                                    .path
                                    .trim()
                                    .to_ascii_lowercase()
                                    .starts_with("https://") =>
                        {
                            blocks.push(Block::Video {
                                src: item.path,
                                title,
                                poster: None,
                            })
                        }
                        Some(MediaKind::Image | MediaKind::Pdf | MediaKind::Video) | None => {
                            blocks.push(Block::Image {
                                alt: item.alt,
                                path: item.path,
                                link_url: item.link_url,
                                width: item.width,
                                height: item.height,
                            });
                        }
                    }
                }
            },
            _ => {
                blocks.push(Block::InlineFlow {
                    items: std::mem::take(flow_items),
                    align_center: false,
                });
            }
        }
    };

    for inline in inlines {
        match inline {
            Inline::DisplayMath(latex) => {
                flush_flow(&mut current, &mut flow_items, &mut blocks);
                blocks.push(Block::Math(latex));
            }
            Inline::Image {
                alt,
                url,
                width,
                height,
            } => {
                flush_text(&mut current, &mut flow_items);
                flow_items.push(FlowItem::Image(ImageRowItem {
                    alt,
                    path: url,
                    link_url: None,
                    width,
                    width_percent: None,
                    height,
                }));
            }
            Inline::Link { text, url } if is_single_linked_image(&text) => {
                flush_text(&mut current, &mut flow_items);
                if let Some(Inline::Image {
                    alt,
                    url: img_url,
                    width,
                    height,
                }) = text.into_iter().find(|i| matches!(i, Inline::Image { .. }))
                {
                    flow_items.push(FlowItem::Image(ImageRowItem {
                        alt,
                        path: img_url,
                        link_url: Some(url),
                        width,
                        width_percent: None,
                        height,
                    }));
                }
            }
            _ => {
                current.push(inline);
            }
        }
    }

    flush_flow(&mut current, &mut flow_items, &mut blocks);
    blocks
}
