use std::path::Path;

use crate::parser::Inline;
use kglance_core::shared_types::ImageRef;
use kglance_feature_common::parser::html::decode_html_entities;

pub(crate) fn extract_html_attribute(tag: &str, attr: &str) -> Option<String> {
    let lower_tag = tag.to_ascii_lowercase();
    let lower_attr = attr.to_ascii_lowercase();
    let mut search_start = 0;
    while let Some(attr_idx) = lower_tag[search_start..].find(&lower_attr) {
        let abs_idx = search_start + attr_idx;
        let valid_prefix = abs_idx == 0
            || lower_tag.as_bytes()[abs_idx - 1].is_ascii_whitespace()
            || lower_tag.as_bytes()[abs_idx - 1] == b'<'
            || lower_tag.as_bytes()[abs_idx - 1] == b'/';
        if !valid_prefix {
            search_start = abs_idx + lower_attr.len();
            continue;
        }

        let after_attr = &lower_tag[abs_idx + lower_attr.len()..];
        let trimmed_after = after_attr.trim_start();
        if !trimmed_after.starts_with('=') {
            search_start = abs_idx + lower_attr.len();
            continue;
        }

        let eq_idx_in_remainder = after_attr.find('=')?;
        let val_slice_lower = &after_attr[eq_idx_in_remainder + 1..];
        let leading_spaces = val_slice_lower.len() - val_slice_lower.trim_start().len();

        let val_start_abs = abs_idx + lower_attr.len() + eq_idx_in_remainder + 1 + leading_spaces;
        let remainder = &tag[val_start_abs..];
        let quote_char = remainder.chars().next()?;
        if quote_char == '"' || quote_char == '\'' {
            let after_quote = &remainder[1..];
            let end_pos = after_quote.find(quote_char)?;
            return Some(after_quote[..end_pos].to_string());
        } else {
            let end_pos = remainder
                .find(|c: char| c.is_whitespace() || c == '>' || c == '/')
                .unwrap_or(remainder.len());
            return Some(remainder[..end_pos].to_string());
        }
    }
    None
}

pub(crate) fn parse_percent_str(val: &str) -> Option<f32> {
    let trimmed = val.trim();
    let num_str = trimmed.strip_suffix('%')?.trim();
    num_str
        .parse::<f32>()
        .ok()
        .filter(|&f| f > 0.0 && f <= 100.0)
}

pub(crate) struct ParsedImgAttrs {
    pub src: String,
    pub alt: String,
    pub width: Option<u32>,
    pub width_percent: Option<f32>,
    pub height: Option<u32>,
}

pub(crate) fn parse_audio_tag_attrs(html: &str) -> Option<(String, Option<String>)> {
    let src = extract_html_attribute(html, "src").filter(|s| !s.trim().is_empty())?;
    let title = extract_html_attribute(html, "title")
        .or_else(|| extract_html_attribute(html, "aria-label"))
        .or_else(|| extract_html_attribute(html, "alt"))
        .filter(|s| !s.trim().is_empty());
    Some((decode_html_entities(&src), title))
}

pub(crate) fn parse_video_tag_attrs(
    html: &str,
) -> Option<(String, Option<String>, Option<String>)> {
    let src = extract_html_attribute(html, "src").filter(|s| !s.trim().is_empty())?;
    let title = extract_html_attribute(html, "title")
        .or_else(|| extract_html_attribute(html, "aria-label"))
        .or_else(|| extract_html_attribute(html, "alt"))
        .filter(|s| !s.trim().is_empty());
    let poster = extract_html_attribute(html, "poster")
        .filter(|s| !s.trim().is_empty())
        .map(|p| decode_html_entities(&p));
    Some((decode_html_entities(&src), title, poster))
}

pub(crate) fn parse_img_tag_attrs(tag: &str) -> Option<ParsedImgAttrs> {
    let src = extract_html_attribute(tag, "src").unwrap_or_default();
    if src.is_empty() {
        return None;
    }
    let alt = extract_html_attribute(tag, "alt").unwrap_or_default();
    let width_attr = extract_html_attribute(tag, "width");
    let style_attr = extract_html_attribute(tag, "style");
    let style_width = style_attr
        .as_deref()
        .and_then(|s| extract_css_property(s, "width"));

    let width = width_attr
        .as_deref()
        .and_then(parse_dimension_str)
        .or_else(|| style_width.as_deref().and_then(parse_dimension_str));
    let width_percent = width_attr
        .as_deref()
        .and_then(parse_percent_str)
        .or_else(|| style_width.as_deref().and_then(parse_percent_str));

    let height = extract_html_attribute(tag, "height")
        .as_deref()
        .and_then(parse_dimension_str)
        .or_else(|| {
            style_attr
                .as_deref()
                .and_then(|s| extract_css_property(s, "height"))
                .as_deref()
                .and_then(parse_dimension_str)
        });

    Some(ParsedImgAttrs {
        src,
        alt,
        width,
        width_percent,
        height,
    })
}

/// Parses `<p ...><img ... /><img ... /></p>` when the paragraph contains only `<img>` tags
/// (plus optional whitespace or `<br>` tags). Returns `(align_center, images)` if valid.
pub(crate) enum ParsedFlowItem {
    Text(String),
    Image(ParsedImgAttrs),
}

pub(crate) fn parse_p_inline_flow_html(trimmed: &str) -> Option<(bool, Vec<ParsedFlowItem>)> {
    let lower = trimmed.to_ascii_lowercase();
    if !lower.starts_with("<p") || !lower.ends_with("</p>") {
        return None;
    }
    let after_p = lower.as_bytes().get(2).copied()?;
    if after_p != b'>' && !after_p.is_ascii_whitespace() {
        return None;
    }

    let open_end = trimmed.find('>')?;
    let open_tag = &trimmed[..=open_end];
    let inner = &trimmed[open_end + 1..trimmed.len() - 4];

    let align_center = extract_html_attribute(open_tag, "align")
        .is_some_and(|a| a.trim().eq_ignore_ascii_case("center"))
        || extract_html_attribute(open_tag, "style")
            .and_then(|s| extract_css_property(&s, "text-align"))
            .is_some_and(|a| a.trim().eq_ignore_ascii_case("center"));

    let mut items = Vec::new();
    let mut has_image = false;
    let mut rest = inner.trim();
    while !rest.is_empty() {
        if !rest.starts_with('<') {
            let text_end = rest.find('<').unwrap_or(rest.len());
            let text = &rest[..text_end];
            if !text.trim().is_empty() {
                items.push(ParsedFlowItem::Text(text.to_string()));
            }
            rest = &rest[text_end..];
            continue;
        }
        let rest_lower = rest.to_ascii_lowercase();
        if rest_lower.starts_with("<br>") {
            rest = rest[4..].trim_start();
            continue;
        }
        if rest_lower.starts_with("<br/>") {
            rest = rest[5..].trim_start();
            continue;
        }
        if rest_lower.starts_with("<br />") {
            rest = rest[6..].trim_start();
            continue;
        }
        if !rest_lower.starts_with("<img") {
            return None;
        }
        let tag_end = find_tag_end(rest)?;
        let tag = &rest[..=tag_end];
        let attrs = parse_img_tag_attrs(tag)?;
        has_image = true;
        items.push(ParsedFlowItem::Image(attrs));
        rest = &rest[tag_end + 1..];
        if rest.trim_start().starts_with('<') {
            rest = rest.trim_start();
        }
    }

    if !has_image {
        None
    } else {
        Some((align_center, items))
    }
}

fn find_tag_end(s: &str) -> Option<usize> {
    let mut quote: Option<u8> = None;
    for (i, b) in s.bytes().enumerate() {
        match quote {
            Some(q) if b == q => quote = None,
            Some(_) => {}
            None if b == b'"' || b == b'\'' => quote = Some(b),
            None if b == b'>' => return Some(i),
            None => {}
        }
    }
    None
}

pub(crate) fn parse_dimension_str(val: &str) -> Option<u32> {
    let trimmed = val.trim();
    let num_str = trimmed
        .strip_suffix("px")
        .or_else(|| trimmed.strip_suffix("pt"))
        .unwrap_or(trimmed)
        .trim();
    num_str.parse::<f32>().ok().and_then(|f| {
        if f > 0.0 && f <= 10000.0 {
            Some(f.round() as u32)
        } else {
            None
        }
    })
}

pub(crate) fn extract_css_property(style: &str, prop: &str) -> Option<String> {
    for decl in style.split(';') {
        if let Some((k, v)) = decl.split_once(':')
            && k.trim().eq_ignore_ascii_case(prop)
        {
            return Some(v.trim().to_string());
        }
    }
    None
}

pub(crate) fn decode_entity_if_present(s: &str) -> String {
    if s.contains('&') {
        decode_html_entities(s)
    } else {
        s.to_string()
    }
}

pub(super) fn handle_inline_html<F>(
    html: &str,
    result: &mut Vec<Inline>,
    parent: Option<&Path>,
    images: &mut Vec<ImageRef>,
    mut parse_until: F,
) where
    F: FnMut(&[&str]) -> Vec<Inline>,
{
    let trimmed = html.trim();
    let lower = trimmed.to_ascii_lowercase();

    if lower == "<br>" || lower == "<br/>" || lower == "<br />" {
        result.push(Inline::HardBreak);
        return;
    }

    if lower.starts_with("<!--") && lower.ends_with("-->") {
        return;
    }

    if lower.starts_with("<b") && (lower == "<b>" || lower.starts_with("<b "))
        || lower.starts_with("<strong") && (lower == "<strong>" || lower.starts_with("<strong "))
    {
        let content = parse_until(&["</b>", "</strong>"]);
        result.push(Inline::Bold(content));
        return;
    }

    if lower.starts_with("<i") && (lower == "<i>" || lower.starts_with("<i "))
        || lower.starts_with("<em") && (lower == "<em>" || lower.starts_with("<em "))
    {
        let content = parse_until(&["</i>", "</em>"]);
        result.push(Inline::Italic(content));
        return;
    }

    if lower.starts_with("<del") && (lower == "<del>" || lower.starts_with("<del "))
        || lower.starts_with("<s") && (lower == "<s>" || lower.starts_with("<s "))
        || lower.starts_with("<strike") && (lower == "<strike>" || lower.starts_with("<strike "))
    {
        let content = parse_until(&["</del>", "</s>", "</strike>"]);
        result.push(Inline::Strikethrough(content));
        return;
    }

    if lower.starts_with("<u") && (lower == "<u>" || lower.starts_with("<u ")) {
        let content = parse_until(&["</u>"]);
        result.push(Inline::Underline(content));
        return;
    }

    if lower.starts_with("<code") && (lower == "<code>" || lower.starts_with("<code "))
        || lower.starts_with("<kbd") && (lower == "<kbd>" || lower.starts_with("<kbd "))
        || lower.starts_with("<tt") && (lower == "<tt>" || lower.starts_with("<tt "))
        || lower.starts_with("<samp") && (lower == "<samp>" || lower.starts_with("<samp "))
    {
        let content = parse_until(&["</code>", "</kbd>", "</tt>", "</samp>"]);
        let text = super::flatten::flatten_inlines_plain(&content);
        result.push(Inline::Code(text));
        return;
    }

    if lower.starts_with("<a") && (lower == "<a>" || lower.starts_with("<a ")) {
        let href = extract_html_attribute(trimmed, "href");
        let id = extract_html_attribute(trimmed, "id")
            .or_else(|| extract_html_attribute(trimmed, "name"));
        let content = parse_until(&["</a>"]);
        if let Some(url) = href {
            result.push(Inline::Link { text: content, url });
        } else if let Some(id_val) = id {
            result.push(Inline::Text(format!("<a id=\"{id_val}\"></a>")));
            if !content.is_empty() {
                result.extend(content);
            }
        } else if !content.is_empty() {
            result.extend(content);
        }
        return;
    }

    if lower.starts_with("<img") {
        let src = extract_html_attribute(trimmed, "src").unwrap_or_default();
        let alt = extract_html_attribute(trimmed, "alt").unwrap_or_default();
        let width = extract_html_attribute(trimmed, "width")
            .as_deref()
            .and_then(parse_dimension_str)
            .or_else(|| {
                extract_html_attribute(trimmed, "style")
                    .as_deref()
                    .and_then(|s| extract_css_property(s, "width"))
                    .as_deref()
                    .and_then(parse_dimension_str)
            });
        let height = extract_html_attribute(trimmed, "height")
            .as_deref()
            .and_then(parse_dimension_str)
            .or_else(|| {
                extract_html_attribute(trimmed, "style")
                    .as_deref()
                    .and_then(|s| extract_css_property(s, "height"))
                    .as_deref()
                    .and_then(parse_dimension_str)
            });

        if !src.is_empty() {
            let resolved = crate::vault::resolve_image_path(&src, parent);

            images.push(ImageRef {
                alt_text: alt.clone(),
                path: resolved.clone(),
            });

            result.push(Inline::Image {
                alt,
                url: resolved,
                width,
                height,
            });
        }
        return;
    }

    if lower == "</a>"
        || lower == "</b>"
        || lower == "</strong>"
        || lower == "</i>"
        || lower == "</em>"
        || lower == "</code>"
        || lower == "</kbd>"
        || lower == "</del>"
        || lower == "</s>"
        || lower == "</strike>"
        || lower == "</u>"
        || lower == "</span>"
        || lower == "</mark>"
        || lower == "</font>"
        || lower == "</div>"
        || lower == "</p>"
        || lower.starts_with("</ruby")
        || lower.starts_with("</rt")
        || lower.starts_with("</rp")
        || lower.starts_with("</rb")
    {
        return;
    }

    if lower.starts_with("<span") && (lower == "<span>" || lower.starts_with("<span "))
        || lower.starts_with("<mark") && (lower == "<mark>" || lower.starts_with("<mark "))
        || lower.starts_with("<font") && (lower == "<font>" || lower.starts_with("<font "))
    {
        let mut color = None;
        let mut background = None;

        if lower.starts_with("<mark") {
            background = Some([255, 255, 0, 255]);
        }

        if let Some(style_attr) = extract_html_attribute(trimmed, "style") {
            for decl in style_attr.split(';') {
                if let Some((k, v)) = decl.split_once(':') {
                    let k = k.trim().to_ascii_lowercase();
                    let v = v.trim();
                    if k == "color"
                        && let Some(c) =
                            kglance_feature_common::parser::epub_css::parse_css_color(v)
                    {
                        color = Some(c);
                    } else if (k == "background-color" || k == "background")
                        && let Some(c) =
                            kglance_feature_common::parser::epub_css::parse_css_color(v)
                    {
                        background = Some(c);
                    }
                }
            }
        }

        if let Some(c_attr) = extract_html_attribute(trimmed, "color")
            && let Some(c) = kglance_feature_common::parser::epub_css::parse_css_color(&c_attr)
        {
            color = Some(c);
        }

        let stop_tags = if lower.starts_with("<mark") {
            &["</mark>"][..]
        } else if lower.starts_with("<font") {
            &["</font>"][..]
        } else {
            &["</span>"][..]
        };

        let content = parse_until(stop_tags);
        if color.is_some() || background.is_some() {
            result.push(Inline::Styled {
                color,
                background,
                content,
            });
        } else {
            result.extend(content);
        }
        return;
    }

    if lower.starts_with("<div") || lower.starts_with("<p") || lower.starts_with("<small") {
        return;
    }

    if trimmed.starts_with('&') && trimmed.ends_with(';') {
        let decoded = decode_html_entities(trimmed);
        result.push(Inline::Text(decoded));
        return;
    }

    result.push(Inline::Text(trimmed.to_string()));
}

pub(super) fn parse_ruby_string(raw: &str) -> Vec<Inline> {
    let mut results = Vec::new();
    let mut current_base = String::new();
    let mut current_ruby = String::new();
    let mut in_rt = false;
    let mut in_rp = false;

    let flush_pair = |base: &mut String, ruby: &mut String, res: &mut Vec<Inline>| {
        let b_trimmed = base.trim();
        let r_trimmed = ruby.trim();
        if !b_trimmed.is_empty() && !r_trimmed.is_empty() {
            res.push(Inline::Ruby {
                text: decode_entity_if_present(b_trimmed),
                ruby: decode_entity_if_present(r_trimmed),
            });
        } else if !b_trimmed.is_empty() {
            let decoded = decode_entity_if_present(b_trimmed);
            let mut text = String::new();
            if base.starts_with(char::is_whitespace) {
                text.push(' ');
            }
            text.push_str(&decoded);
            if base.ends_with(char::is_whitespace) {
                text.push(' ');
            }
            res.push(Inline::Text(text));
        }
        base.clear();
        ruby.clear();
    };

    let mut i = 0;
    let bytes = raw.as_bytes();
    while i < bytes.len() {
        if bytes[i] == b'<' {
            if let Some(tag_end) = raw[i..].find('>') {
                let tag = &raw[i..i + tag_end + 1];
                let tag_lower = tag.to_ascii_lowercase();
                if tag_lower.starts_with("<ruby") || tag_lower.starts_with("</ruby") {
                    flush_pair(&mut current_base, &mut current_ruby, &mut results);
                    in_rt = false;
                    in_rp = false;
                } else if tag_lower.starts_with("<rt") {
                    in_rt = true;
                    in_rp = false;
                } else if tag_lower.starts_with("</rt") {
                    in_rt = false;
                } else if tag_lower.starts_with("<rp") {
                    in_rp = true;
                } else if tag_lower.starts_with("</rp") {
                    in_rp = false;
                } else if tag_lower.starts_with("<rb") {
                    if !current_ruby.is_empty() {
                        flush_pair(&mut current_base, &mut current_ruby, &mut results);
                    }
                    in_rt = false;
                    in_rp = false;
                }
                i += tag_end + 1;
                continue;
            } else {
                // Unterminated tag, advance
            }
        }

        let ch = raw[i..].chars().next().unwrap_or(' ');
        if !in_rp {
            if in_rt {
                current_ruby.push(ch);
            } else {
                if !current_ruby.is_empty() {
                    flush_pair(&mut current_base, &mut current_ruby, &mut results);
                }
                current_base.push(ch);
            }
        }
        i += ch.len_utf8();
    }

    flush_pair(&mut current_base, &mut current_ruby, &mut results);

    results
}
