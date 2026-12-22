use pulldown_cmark::{CodeBlockKind, Event, HeadingLevel, Parser, Tag, TagEnd};
use std::path::Path;

use crate::features::common::parser::html::convert_html_to_markdown;
use crate::{features::image::types::ImageRef, log_debug};

use super::frontmatter::{detect_and_convert_alert, extract_frontmatter};
use super::split::{split_inlines, split_inlines_by_display_math};
use super::{AlertKind, Block, Inline, ListItem, TableBlock, TableCell};

struct EventStream<'a> {
    iter: std::iter::Peekable<Parser<'a>>,
    parent: Option<&'a Path>,
    images: Vec<ImageRef>,
    html_depth: usize,
    center_div_depth: usize,
}

use super::html::{decode_entity_if_present, handle_inline_html};

impl<'a> EventStream<'a> {
    fn new(content: &'a str) -> Self {
        Self {
            iter: Parser::new_ext(content, pulldown_cmark::Options::all()).peekable(),
            parent: None,
            images: Vec::new(),
            html_depth: 0,
            center_div_depth: 0,
        }
    }

    fn new_with_parent(content: &'a str, parent: &'a Path) -> Self {
        Self {
            iter: Parser::new_ext(content, pulldown_cmark::Options::all()).peekable(),
            parent: Some(parent),
            images: Vec::new(),
            html_depth: 0,
            center_div_depth: 0,
        }
    }

    fn parse_inlines(&mut self) -> Vec<Inline> {
        self.parse_inlines_until(&[])
    }

    fn parse_inlines_until(&mut self, stop_tags: &[&str]) -> Vec<Inline> {
        let mut result = Vec::new();
        loop {
            match self.iter.peek() {
                None => break,
                Some(Event::End(_)) => break,
                Some(Event::InlineHtml(t)) | Some(Event::Html(t)) => {
                    let trimmed = t.trim();
                    if stop_tags.iter().any(|&st| trimmed.eq_ignore_ascii_case(st)) {
                        self.iter.next();
                        break;
                    }
                }
                _ => {}
            }
            let Some(event) = self.iter.next() else { break };
            match event {
                Event::Text(t) => {
                    result.extend(crate::features::markdown::vault::parse_text_inlines(
                        &t,
                        self.parent,
                        &mut self.images,
                    ));
                }
                Event::Code(t) => result.push(Inline::Code(t.to_string())),
                Event::SoftBreak => {
                    result.push(Inline::SoftBreak);
                }
                Event::HardBreak => {
                    result.push(Inline::HardBreak);
                }
                Event::Start(Tag::Strong) => {
                    let content = self.parse_inlines();
                    let _ = self.iter.next();
                    result.push(Inline::Bold(content));
                }
                Event::Start(Tag::Emphasis) => {
                    let content = self.parse_inlines();
                    let _ = self.iter.next();
                    result.push(Inline::Italic(content));
                }
                Event::Start(Tag::Strikethrough) => {
                    let content = self.parse_inlines();
                    let _ = self.iter.next();
                    result.push(Inline::Strikethrough(content));
                }
                Event::Start(Tag::Link { dest_url, .. }) => {
                    let url = dest_url.to_string();
                    let text = self.parse_inlines();
                    let _ = self.iter.next();
                    result.push(Inline::Link { text, url });
                }
                Event::Start(Tag::Image { dest_url, .. }) => {
                    let url = dest_url.to_string();
                    let mut alt = String::new();
                    loop {
                        match self.iter.peek() {
                            Some(Event::End(TagEnd::Image)) => break,
                            Some(Event::Text(t)) => alt.push_str(t),
                            _ => {}
                        }
                        self.iter.next();
                    }
                    let _ = self.iter.next();

                    let resolved =
                        crate::features::markdown::vault::resolve_image_path(&url, self.parent);
                    log_debug!("{}", resolved.to_string());
                    let (final_alt, width, height) =
                        crate::features::markdown::vault::extract_image_dimensions(&alt, &url);
                    self.images.push(ImageRef {
                        alt_text: final_alt.clone(),
                        path: resolved.clone(),
                    });

                    result.push(Inline::Image {
                        alt: final_alt,
                        url: resolved,
                        width,
                        height,
                    });
                }
                Event::InlineMath(t) => result.push(Inline::InlineMath(t.to_string())),
                Event::DisplayMath(t) => result.push(Inline::DisplayMath(t.to_string())),
                Event::FootnoteReference(label) => {
                    result.push(Inline::FootnoteReference(label.to_string()));
                }
                Event::InlineHtml(t) | Event::Html(t) => {
                    let trimmed = t.trim();
                    let lower = trimmed.to_ascii_lowercase();
                    if lower.starts_with("<audio")
                        && let Some((src, title)) = super::html::parse_audio_tag_attrs(trimmed)
                    {
                        result.push(Inline::Image {
                            alt: title.unwrap_or_default(),
                            url: resolve_media_src(&src, self.parent),
                            width: None,
                            height: None,
                        });
                        continue;
                    }
                    if lower.starts_with("<video")
                        && let Some((src, title, _poster)) =
                            super::html::parse_video_tag_attrs(trimmed)
                    {
                        result.push(Inline::Image {
                            alt: title.unwrap_or_default(),
                            url: resolve_media_src(&src, self.parent),
                            width: None,
                            height: None,
                        });
                        continue;
                    }
                    if lower == "</audio>" || lower == "</video>" || lower.starts_with("<source") {
                        continue;
                    }
                    self.handle_inline_html(&t, &mut result);
                }
                _ => {}
            }
        }
        result
    }

    fn handle_inline_html(&mut self, html: &str, result: &mut Vec<Inline>) {
        let trimmed = html.trim();
        let lower = trimmed.to_ascii_lowercase();
        if lower.starts_with("<ruby") {
            if lower.contains("</ruby") {
                result.extend(super::html::parse_ruby_string(trimmed));
                return;
            }
            let mut raw_ruby = html.to_string();
            loop {
                match self.iter.peek() {
                    Some(Event::InlineHtml(tag)) | Some(Event::Html(tag)) => {
                        let tag_trimmed = tag.trim();
                        let tag_lower = tag_trimmed.to_ascii_lowercase();
                        if tag_lower.starts_with("</ruby") {
                            raw_ruby.push_str(tag);
                            self.iter.next();
                            break;
                        }
                    }
                    Some(Event::End(tag_end)) => {
                        if matches!(
                            tag_end,
                            pulldown_cmark::TagEnd::Paragraph
                                | pulldown_cmark::TagEnd::Heading(_)
                                | pulldown_cmark::TagEnd::Item
                                | pulldown_cmark::TagEnd::TableCell
                                | pulldown_cmark::TagEnd::BlockQuote(_)
                        ) {
                            break;
                        }
                    }
                    None => break,
                    _ => {}
                }
                if let Some(ev) = self.iter.next() {
                    match ev {
                        Event::Text(txt) | Event::Code(txt) => raw_ruby.push_str(&txt),
                        Event::InlineHtml(tag) | Event::Html(tag) => raw_ruby.push_str(&tag),
                        _ => {}
                    }
                }
            }
            result.extend(super::html::parse_ruby_string(&raw_ruby));
            return;
        }

        let mut new_images = Vec::new();
        handle_inline_html(html, result, self.parent, &mut new_images, |stop_tags| {
            self.parse_inlines_until(stop_tags)
        });
        self.images.extend(new_images);
    }

    fn parse_blocks(&mut self) -> Vec<Block> {
        let mut blocks = Vec::new();
        loop {
            match self.iter.next() {
                None => break,
                Some(Event::Start(Tag::Table(alignments))) => {
                    if let Some(table) = self.parse_table(alignments) {
                        blocks.push(Block::Table(table));
                    }
                }
                Some(Event::Start(Tag::HtmlBlock)) => {
                    let mut raw_html = String::new();
                    loop {
                        match self.iter.peek() {
                            Some(Event::End(TagEnd::HtmlBlock)) => {
                                self.iter.next();
                                break;
                            }
                            None => break,
                            _ => {}
                        }
                        if let Some(Event::Html(t) | Event::InlineHtml(t)) = self.iter.next() {
                            raw_html.push_str(&t);
                        }
                    }
                    if self.html_depth > 0
                        && !raw_html
                            .trim_start()
                            .to_ascii_lowercase()
                            .starts_with("<img")
                    {
                        blocks.push(Block::Html(raw_html));
                    } else {
                        blocks.extend(self.parse_html_block(&raw_html));
                    }
                }
                Some(event) => {
                    blocks.extend(self.parse_event_blocks(event));
                }
            }
        }
        blocks
    }

    fn parse_html_block(&mut self, raw: &str) -> Vec<Block> {
        let trimmed = raw.trim();
        if trimmed.is_empty() {
            return Vec::new();
        }

        if trimmed.starts_with("<!--") && trimmed.ends_with("-->") {
            return Vec::new();
        }

        if super::flatten::is_empty_anchor_html(trimmed) {
            return vec![Block::Html(raw.to_string())];
        }

        if trimmed.eq_ignore_ascii_case("<hr>")
            || trimmed.eq_ignore_ascii_case("<hr/>")
            || trimmed.eq_ignore_ascii_case("<hr />")
        {
            return vec![Block::HorizontalRule];
        }

        if trimmed.eq_ignore_ascii_case("<br>")
            || trimmed.eq_ignore_ascii_case("<br/>")
            || trimmed.eq_ignore_ascii_case("<br />")
        {
            return Vec::new();
        }

        if let Some((align_center, parsed_items)) = super::html::parse_p_inline_flow_html(trimmed) {
            if parsed_items.len() == 1 {
                if let Some(super::html::ParsedFlowItem::Image(img)) =
                    parsed_items.into_iter().next()
                {
                    let resolved =
                        crate::features::markdown::vault::resolve_image_path(&img.src, self.parent);
                    self.images.push(ImageRef {
                        alt_text: img.alt.clone(),
                        path: resolved.clone(),
                    });
                    return vec![Block::Image {
                        alt: img.alt,
                        path: resolved,
                        link_url: None,
                        width: img.width,
                        height: img.height,
                    }];
                }
                return Vec::new();
            }

            let items = parsed_items
                .into_iter()
                .map(|item| match item {
                    super::html::ParsedFlowItem::Text(text) => {
                        super::FlowItem::Text(vec![super::Inline::Text(text)])
                    }
                    super::html::ParsedFlowItem::Image(img) => {
                        let resolved = crate::features::markdown::vault::resolve_image_path(
                            &img.src,
                            self.parent,
                        );
                        self.images.push(ImageRef {
                            alt_text: img.alt.clone(),
                            path: resolved.clone(),
                        });
                        super::FlowItem::Image(super::ImageRowItem {
                            alt: img.alt,
                            path: resolved,
                            link_url: None,
                            width: img.width,
                            width_percent: img.width_percent,
                            height: img.height,
                        })
                    }
                })
                .collect();

            return vec![Block::InlineFlow {
                items,
                align_center,
            }];
        }

        let lower = trimmed.to_ascii_lowercase();
        if lower.starts_with("<audio")
            && let Some((src, title)) = super::html::parse_audio_tag_attrs(trimmed)
        {
            let resolved = resolve_media_src(&src, self.parent);
            return vec![Block::Audio {
                src: resolved,
                title,
            }];
        }
        if lower.starts_with("<video")
            && let Some((src, title, poster)) = super::html::parse_video_tag_attrs(trimmed)
        {
            let resolved = resolve_media_src(&src, self.parent);
            let resolved_poster = poster.map(|p| resolve_media_src(&p, self.parent));
            return vec![Block::Video {
                src: resolved,
                title,
                poster: resolved_poster,
            }];
        }
        if lower.starts_with("<img")
            && let Some(img) = super::html::parse_img_tag_attrs(trimmed)
        {
            let resolved =
                crate::features::markdown::vault::resolve_image_path(&img.src, self.parent);

            self.images.push(ImageRef {
                alt_text: img.alt.clone(),
                path: resolved.clone(),
            });

            return vec![Block::Image {
                alt: img.alt,
                path: resolved,
                link_url: None,
                width: img.width,
                height: img.height,
            }];
        }

        let open_divs = lower.matches("<div").count();
        let close_divs = lower.matches("</div").count();
        let open_tag_slice = trimmed.find('>').map(|i| &trimmed[..=i]).unwrap_or(trimmed);
        let has_center_attr = super::html::extract_html_attribute(open_tag_slice, "align")
            .is_some_and(|a| a.trim().eq_ignore_ascii_case("center"));
        let is_centered = has_center_attr || self.center_div_depth > 0;
        if (has_center_attr || self.center_div_depth > 0) && open_divs > close_divs {
            self.center_div_depth += open_divs - close_divs;
        } else if self.center_div_depth > 0 && close_divs > open_divs {
            self.center_div_depth = self.center_div_depth.saturating_sub(close_divs - open_divs);
        }

        let has_rich_sub_elements = [
            "<img", "<table", "<a ", "<h1", "<h2", "<h3", "<h4", "<h5", "<h6", "<ul", "<ol",
            "<pre", "<code",
        ]
        .iter()
        .any(|pat| lower.contains(pat));

        if !has_rich_sub_elements
            && let Some(inline_css) = super::html::extract_html_attribute(open_tag_slice, "style")
        {
            use crate::features::common::parser::css::{
                Display, ElementNode, ParsedStylesheet, TextAlign, TextTransform,
                parse_inline_style, resolve_style,
            };
            let decls = parse_inline_style(&inline_css);
            let mut computed = resolve_style(
                &ParsedStylesheet::default(),
                &ElementNode::default(),
                None,
                &decls,
            );
            if computed.align == TextAlign::Left && is_centered {
                computed.align = TextAlign::Center;
            } else if computed.align == TextAlign::Left
                && let Some(align_attr) =
                    super::html::extract_html_attribute(open_tag_slice, "align")
            {
                computed.align = match align_attr.trim().to_ascii_lowercase().as_str() {
                    "center" => TextAlign::Center,
                    "right" => TextAlign::Right,
                    "justify" => TextAlign::Justify,
                    _ => TextAlign::Left,
                };
            }
            if computed.display == Display::None || computed.is_hidden {
                return Vec::new();
            }
            let plain = strip_html_tags_plain(trimmed);
            if plain.is_empty() {
                return Vec::new();
            }
            let text = match computed.text_transform {
                TextTransform::None => plain,
                TextTransform::Uppercase => plain.to_uppercase(),
                TextTransform::Lowercase => plain.to_lowercase(),
                TextTransform::Capitalize => plain
                    .split_inclusive(char::is_whitespace)
                    .map(|word| {
                        let mut chars = word.chars();
                        match chars.next() {
                            Some(first) => format!("{}{}", first.to_uppercase(), chars.as_str()),
                            None => String::new(),
                        }
                    })
                    .collect(),
            };
            return vec![Block::StyledHtml {
                text,
                style: Box::new(computed),
            }];
        }

        let md = convert_html_to_markdown(raw);
        let md_trimmed = md.trim();
        if md_trimmed.is_empty() {
            return Vec::new();
        }

        if md_trimmed == trimmed {
            return vec![Block::Html(raw.to_string())];
        }

        let mut sub_stream = if let Some(parent) = self.parent {
            EventStream::new_with_parent(md_trimmed, parent)
        } else {
            EventStream::new(md_trimmed)
        };
        sub_stream.html_depth = self.html_depth + 1;
        let mut sub_blocks = sub_stream.parse_blocks();
        self.images.extend(sub_stream.images);

        if is_centered {
            sub_blocks = center_blocks(sub_blocks);
        }

        if sub_blocks.is_empty() {
            vec![Block::Html(raw.to_string())]
        } else {
            sub_blocks
        }
    }

    fn parse_blocks_until(&mut self, end: TagEnd) -> Vec<Block> {
        let mut blocks = Vec::new();
        loop {
            match self.iter.peek() {
                None => break,
                Some(Event::End(tag)) if *tag == end => {
                    self.iter.next();
                    break;
                }
                _ => {}
            }
            match self.iter.next() {
                None => break,
                Some(event) => {
                    blocks.extend(self.parse_event_blocks(event));
                }
            }
        }
        blocks
    }

    fn parse_event_blocks(&mut self, event: Event) -> Vec<Block> {
        match event {
            Event::Start(Tag::Paragraph) => {
                let content = self.parse_inlines();
                let _ = self.iter.next();
                let blocks = split_inlines(content);
                if self.center_div_depth > 0 {
                    center_blocks(blocks)
                } else {
                    blocks
                }
            }

            Event::Start(Tag::Heading { level, .. }) => {
                let lvl = match level {
                    HeadingLevel::H1 => 1,
                    HeadingLevel::H2 => 2,
                    HeadingLevel::H3 => 3,
                    HeadingLevel::H4 => 4,
                    HeadingLevel::H5 => 5,
                    HeadingLevel::H6 => 6,
                };
                let content = self.parse_inlines();
                let _ = self.iter.next();

                // Drop empty headings (e.g. `<h1 class="block"><br/></h1>` in EPUB)
                // so they don't produce empty blocks with orphan dividers
                let is_empty = content.is_empty()
                    || content.iter().all(|inline| match inline {
                        Inline::Text(t) => t.trim().is_empty(),
                        Inline::SoftBreak | Inline::HardBreak => true,
                        _ => false,
                    });

                if is_empty {
                    Vec::new()
                } else {
                    vec![Block::Heading {
                        level: lvl,
                        content,
                        align_center: false,
                    }]
                }
            }
            Event::Start(Tag::CodeBlock(kind)) => {
                let block = self.parse_code_block(kind);
                vec![block]
            }
            Event::Start(Tag::List(first_num)) => {
                let ordered = first_num.is_some();
                let start_number = first_num.unwrap_or(1);
                let items = self.parse_list_items();
                vec![Block::List {
                    ordered,
                    start_number,
                    items,
                }]
            }
            Event::Start(Tag::BlockQuote(kind)) => {
                let quotes = self.parse_blocks_until(TagEnd::BlockQuote(kind));
                let alert_opt = match kind {
                    Some(pulldown_cmark::BlockQuoteKind::Note) => {
                        Some((AlertKind::Note, quotes.clone()))
                    }
                    Some(pulldown_cmark::BlockQuoteKind::Tip) => {
                        Some((AlertKind::Tip, quotes.clone()))
                    }
                    Some(pulldown_cmark::BlockQuoteKind::Important) => {
                        Some((AlertKind::Important, quotes.clone()))
                    }
                    Some(pulldown_cmark::BlockQuoteKind::Warning) => {
                        Some((AlertKind::Warning, quotes.clone()))
                    }
                    Some(pulldown_cmark::BlockQuoteKind::Caution) => {
                        Some((AlertKind::Caution, quotes.clone()))
                    }
                    _ => detect_and_convert_alert(quotes.clone()),
                };
                if let Some((alert_kind, cleaned_blocks)) = alert_opt {
                    vec![Block::Alert {
                        kind: alert_kind,
                        content: cleaned_blocks,
                    }]
                } else {
                    vec![Block::Quote(quotes)]
                }
            }
            Event::Start(Tag::FootnoteDefinition(label)) => {
                let content = self.parse_blocks_until(TagEnd::FootnoteDefinition);
                vec![Block::FootnoteDefinition {
                    label: label.to_string(),
                    content,
                }]
            }
            Event::Rule => vec![Block::HorizontalRule],
            Event::Html(text) | Event::InlineHtml(text) => self.parse_html_block(&text),
            Event::DisplayMath(t) => vec![Block::Math(t.to_string())],
            Event::InlineMath(t) => {
                vec![Block::Paragraph(vec![Inline::InlineMath(t.to_string())])]
            }
            _ => Vec::new(),
        }
    }

    fn parse_code_block(&mut self, kind: CodeBlockKind) -> Block {
        let (lang, title) = match kind {
            CodeBlockKind::Fenced(info) => {
                let raw = info.trim();
                let parts: Vec<&str> = raw.splitn(2, ' ').collect();
                let lang = if parts[0].is_empty() {
                    None
                } else {
                    Some(parts[0].to_string())
                };
                let title = parts.get(1).and_then(|s| {
                    let s = s.trim();
                    if let Some(rest) = s.strip_prefix("title=\"") {
                        rest.strip_suffix('"').map(|t| t.to_string())
                    } else if !s.is_empty() {
                        Some(s.to_string())
                    } else {
                        None
                    }
                });
                (lang, title)
            }
            CodeBlockKind::Indented => (None, None),
        };

        let mut code = String::new();
        let mut base_indent = None;

        loop {
            match self.iter.peek() {
                Some(Event::End(TagEnd::CodeBlock)) => {
                    self.iter.next();
                    break;
                }
                Some(_) => match self.iter.next() {
                    Some(Event::Text(t)) => {
                        let mut first = true;
                        for line in t.lines() {
                            if !first {
                                code.push('\n');
                            }
                            first = false;
                            let current_base = *base_indent
                                .get_or_insert_with(|| line.len() - line.trim_start().len());
                            let trimmed_line = line
                                .char_indices()
                                .nth(current_base)
                                .map(|(idx, _)| &line[idx..])
                                .unwrap_or(line.trim_start());
                            code.push_str(trimmed_line);
                        }
                        if t.ends_with('\n') {
                            code.push('\n');
                            base_indent = None;
                        }
                    }
                    Some(Event::SoftBreak) | Some(Event::HardBreak) => {
                        base_indent = None;
                        code.push('\n');
                    }
                    _ => {}
                },
                None => break,
            }
        }

        if lang.as_deref() == Some("mermaid") {
            Block::Mermaid {
                lines: code.lines().map(|l| l.trim().to_string()).collect(),
                rendered: None,
            }
        } else if lang
            .as_deref()
            .is_some_and(|l| l.eq_ignore_ascii_case("svg") || l.eq_ignore_ascii_case("svg+xml"))
        {
            Block::Svg {
                code,
                rendered: None,
            }
        } else if lang.as_deref() == Some("math")
            || lang.as_deref() == Some("latex")
            || lang.as_deref() == Some("katex")
        {
            Block::Math(code)
        } else {
            Block::CodeBlock { lang, title, code }
        }
    }

    fn parse_list_items(&mut self) -> Vec<ListItem> {
        let mut items = Vec::new();
        loop {
            match self.iter.peek() {
                Some(Event::End(TagEnd::List(_))) => {
                    self.iter.next();
                    break;
                }
                Some(Event::Start(Tag::Item)) => {
                    self.iter.next();
                    let item = self.parse_single_item();
                    items.push(item);
                }
                _ => break,
            }
        }
        items
    }

    fn parse_single_item(&mut self) -> ListItem {
        let mut is_task = None;
        let mut content = Vec::new();
        let mut sub_blocks = Vec::new();
        loop {
            match self.iter.peek() {
                Some(Event::End(TagEnd::Item)) => {
                    self.iter.next();
                    break;
                }
                Some(Event::End(TagEnd::List(_))) => break,
                _ => {}
            }
            match self.iter.next() {
                Some(Event::TaskListMarker(checked)) => {
                    is_task = Some(checked);
                }
                Some(Event::Start(Tag::Paragraph)) => {
                    let inlines = self.parse_inlines();
                    let _ = self.iter.next();
                    let has_non_image = inlines.iter().any(|i| match i {
                        Inline::Image { .. } | Inline::SoftBreak | Inline::HardBreak => false,
                        Inline::Text(t) => !t.trim().is_empty(),
                        Inline::Link { text, .. } if super::split::is_single_linked_image(text) => {
                            false
                        }
                        _ => true,
                    });
                    let item_blocks = if has_non_image {
                        split_inlines_by_display_math(inlines)
                    } else {
                        split_inlines(inlines)
                    };
                    for b in item_blocks {
                        match b {
                            Block::Paragraph(p_inlines) => {
                                if content.is_empty() {
                                    content = p_inlines;
                                } else {
                                    sub_blocks.push(Block::Paragraph(p_inlines));
                                }
                            }
                            other => {
                                sub_blocks.push(other);
                            }
                        }
                    }
                }
                Some(Event::Start(Tag::List(first_num))) => {
                    let ordered = first_num.is_some();
                    let start_number = first_num.unwrap_or(1);
                    let items = self.parse_list_items();
                    sub_blocks.push(Block::List {
                        ordered,
                        start_number,
                        items,
                    });
                }
                Some(Event::Text(t)) => {
                    content.push(Inline::Text(decode_entity_if_present(&t)));
                }
                Some(Event::Code(t)) => content.push(Inline::Code(t.to_string())),
                Some(Event::SoftBreak) => {
                    content.push(Inline::SoftBreak);
                }
                Some(Event::HardBreak) => {
                    content.push(Inline::HardBreak);
                }
                Some(Event::Start(Tag::Strong)) => {
                    let c = self.parse_inlines();
                    let _ = self.iter.next();
                    content.push(Inline::Bold(c));
                }
                Some(Event::Start(Tag::Emphasis)) => {
                    let c = self.parse_inlines();
                    let _ = self.iter.next();
                    content.push(Inline::Italic(c));
                }
                Some(Event::Start(Tag::Strikethrough)) => {
                    let c = self.parse_inlines();
                    let _ = self.iter.next();
                    content.push(Inline::Strikethrough(c));
                }
                Some(Event::Start(Tag::Link { dest_url, .. })) => {
                    let url = dest_url.to_string();
                    let text = self.parse_inlines();
                    let _ = self.iter.next();
                    content.push(Inline::Link { text, url });
                }
                Some(Event::Start(Tag::Image { dest_url, .. })) => {
                    let url = dest_url.to_string();
                    let mut alt = String::new();
                    loop {
                        match self.iter.peek() {
                            Some(Event::End(TagEnd::Image)) => break,
                            Some(Event::Text(t)) => alt.push_str(t),
                            _ => {}
                        }
                        self.iter.next();
                    }
                    let _ = self.iter.next();
                    let resolved =
                        crate::features::markdown::vault::resolve_image_path(&url, self.parent);
                    let (final_alt, width, height) =
                        crate::features::markdown::vault::extract_image_dimensions(&alt, &url);
                    self.images.push(ImageRef {
                        alt_text: final_alt.clone(),
                        path: resolved.clone(),
                    });
                    content.push(Inline::Image {
                        alt: final_alt,
                        url: resolved,
                        width,
                        height,
                    });
                }
                Some(Event::Start(Tag::CodeBlock(kind))) => {
                    let block = self.parse_code_block(kind);
                    sub_blocks.push(block);
                }
                Some(Event::InlineMath(t)) => {
                    content.push(Inline::InlineMath(t.to_string()));
                }
                Some(Event::DisplayMath(t)) => {
                    sub_blocks.push(Block::Math(t.to_string()));
                }
                Some(Event::InlineHtml(t)) | Some(Event::Html(t)) => {
                    self.handle_inline_html(&t, &mut content);
                }
                _ => {}
            }
        }
        if content
            .iter()
            .any(|i| matches!(i, Inline::Image { .. } | Inline::DisplayMath(_)))
        {
            let split = split_inlines(std::mem::take(&mut content));
            for b in split {
                match b {
                    Block::Paragraph(p) => {
                        if content.is_empty() {
                            content = p;
                        } else {
                            sub_blocks.push(Block::Paragraph(p));
                        }
                    }
                    other => sub_blocks.push(other),
                }
            }
        }
        ListItem {
            is_task,
            content,
            sub_blocks,
        }
    }

    fn parse_table(&mut self, alignments: Vec<pulldown_cmark::Alignment>) -> Option<TableBlock> {
        let mut headers = Vec::new();
        let mut rows = Vec::new();

        loop {
            match self.iter.peek() {
                Some(Event::End(TagEnd::Table)) => {
                    self.iter.next();
                    break;
                }
                None => break,
                _ => {}
            }
            match self.iter.next()? {
                Event::Start(Tag::TableHead) => {
                    headers = self.parse_table_row_cells();
                }
                Event::Start(Tag::TableRow) => {
                    let row_cells = self.parse_table_row_cells();
                    if !row_cells.is_empty() {
                        rows.push(row_cells);
                    }
                }
                _ => {}
            }
        }

        let column_weights = super::layout::calculate_column_weights(&headers, &rows);
        Some(TableBlock {
            headers,
            rows,
            column_weights,
            alignments,
        })
    }

    fn parse_table_row_cells(&mut self) -> Vec<TableCell> {
        let mut cells = Vec::new();
        loop {
            match self.iter.peek() {
                Some(Event::End(TagEnd::TableHead)) | Some(Event::End(TagEnd::TableRow)) => {
                    self.iter.next();
                    break;
                }
                Some(Event::End(TagEnd::Table)) => break,
                _ => {}
            }
            if let Some(Event::Start(Tag::TableCell)) = self.iter.next() {
                let content = self.parse_inlines();
                let _ = self.iter.next();
                cells.push(TableCell { content });
            }
        }
        cells
    }
}

pub fn parse_to_blocks(content: &str) -> Vec<Block> {
    let (frontmatter, rest) = extract_frontmatter(content);
    let normalized = super::table_preprocess::preprocess_multiline_table_fences(rest);
    let mut stream = EventStream::new(&normalized);
    let mut blocks = stream.parse_blocks();
    if let Some(entries) = frontmatter {
        blocks.insert(0, Block::Frontmatter(entries));
    }
    blocks
}

fn center_blocks(blocks: Vec<Block>) -> Vec<Block> {
    blocks
        .into_iter()
        .map(|b| match b {
            Block::Heading { level, content, .. } => Block::Heading {
                level,
                content,
                align_center: true,
            },
            Block::Paragraph(inlines) => Block::InlineFlow {
                items: vec![super::types::FlowItem::Text(inlines)],
                align_center: true,
            },
            Block::Image {
                alt,
                path,
                link_url,
                width,
                height,
            } => Block::InlineFlow {
                items: vec![super::types::FlowItem::Image(super::types::ImageRowItem {
                    alt,
                    path,
                    link_url,
                    width,
                    height,
                    width_percent: None,
                })],
                align_center: true,
            },
            Block::InlineFlow { items, .. } => Block::InlineFlow {
                items,
                align_center: true,
            },
            other => other,
        })
        .collect()
}

fn resolve_media_src(src: &str, parent: Option<&std::path::Path>) -> String {
    let trimmed = src.trim();
    if trimmed.starts_with("http://")
        || trimmed.starts_with("https://")
        || trimmed.starts_with("HTTP://")
        || trimmed.starts_with("HTTPS://")
        || trimmed.starts_with("epub-media://")
    {
        trimmed.to_string()
    } else {
        crate::features::markdown::vault::resolve_image_path(trimmed, parent)
    }
}

fn strip_html_tags_plain(input: &str) -> String {
    let mut out = String::with_capacity(input.len());
    let mut chars = input.char_indices().peekable();
    while let Some((idx, ch)) = chars.next() {
        if ch == '<' {
            let start = idx;
            let mut end = None;
            for (j, c2) in chars.by_ref() {
                if c2 == '>' {
                    end = Some(j);
                    break;
                }
            }
            if let Some(end_idx) = end {
                let tag = input[start + 1..end_idx].trim().to_ascii_lowercase();
                let is_break_tag = tag == "br"
                    || tag.starts_with("br ")
                    || tag.starts_with("br/")
                    || matches!(
                        tag.as_str(),
                        "/p" | "/div"
                            | "/li"
                            | "/blockquote"
                            | "/tr"
                            | "/h1"
                            | "/h2"
                            | "/h3"
                            | "/h4"
                            | "/h5"
                            | "/h6"
                    );
                if is_break_tag && !out.is_empty() && !out.ends_with('\n') {
                    out.push('\n');
                }
            }
        } else {
            out.push(ch);
        }
    }
    let decoded = crate::features::common::parser::html::decode_html_entities(&out);
    decoded
        .lines()
        .map(str::trim)
        .filter(|line| !line.is_empty())
        .collect::<Vec<_>>()
        .join("\n")
}

pub fn parse_markdown(content: &str, parent: &Path) -> (Vec<Block>, Vec<ImageRef>) {
    let (frontmatter, rest) = extract_frontmatter(content);
    let normalized = super::table_preprocess::preprocess_multiline_table_fences(rest);
    let mut stream = EventStream::new_with_parent(&normalized, parent);
    let mut blocks = stream.parse_blocks();
    if let Some(entries) = frontmatter {
        blocks.insert(0, Block::Frontmatter(entries));
    }
    let images = stream.images;
    (blocks, images)
}
