use super::mermaid::parse_svg_tree;
use kglance_core::log_debug;

/// Maximum rendered pixel edge for inline SVG blocks to avoid unbounded memory use.
const MAX_RENDER_EDGE_PX: f32 = 4096.0;
/// Render at 3.0x scale (Hi-DPI) so diagrams stay crisp in the lightbox, matching Mermaid.
const SCALE_FACTOR: f32 = 3.0;

#[must_use]
pub fn render_svg_to_png(
    svg_code: &str,
    background_color: Option<resvg::tiny_skia::Color>,
) -> Option<Vec<u8>> {
    if svg_code.trim().is_empty() {
        return None;
    }

    let render_tree = parse_svg_tree(svg_code)?;
    let base_size = render_tree.size();
    let base_w = base_size.width();
    let base_h = base_size.height();

    if base_w <= 0.0 || base_h <= 0.0 || !base_w.is_finite() || !base_h.is_finite() {
        return None;
    }

    let max_edge = (base_w * SCALE_FACTOR).max(base_h * SCALE_FACTOR);
    let scale = if max_edge > MAX_RENDER_EDGE_PX {
        SCALE_FACTOR * (MAX_RENDER_EDGE_PX / max_edge)
    } else {
        SCALE_FACTOR
    };

    let width = (base_w * scale).ceil().max(1.0) as u32;
    let height = (base_h * scale).ceil().max(1.0) as u32;

    let mut pixmap = resvg::tiny_skia::Pixmap::new(width, height)?;
    if let Some(color) = background_color {
        pixmap.fill(color);
    }

    let transform = resvg::usvg::Transform::from_scale(scale, scale);
    resvg::render(&render_tree, transform, &mut pixmap.as_mut());

    let png_bytes = pixmap.encode_png().ok()?;
    if png_bytes.is_empty() {
        return None;
    }

    log_debug!("SVG block render succeeded ({} bytes PNG)", png_bytes.len());
    Some(png_bytes)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn renders_valid_svg_to_png_with_background() {
        let svg = r#"<svg xmlns="http://www.w3.org/2000/svg" width="40" height="20"><rect width="40" height="20" fill="red"/></svg>"#;
        let bg = resvg::tiny_skia::Color::from_rgba8(24, 24, 28, 255);
        let png = render_svg_to_png(svg, Some(bg));
        assert!(png.is_some());
        let bytes = png.unwrap();
        assert!(bytes.starts_with(b"\x89PNG\r\n\x1a\n"));
    }

    #[test]
    fn returns_none_for_invalid_or_empty_svg() {
        assert!(render_svg_to_png("", None).is_none());
        assert!(render_svg_to_png("not svg at all", None).is_none());
    }

    #[test]
    fn clamps_oversized_svg_dimensions() {
        let svg = r#"<svg xmlns="http://www.w3.org/2000/svg" width="5000" height="2500"><rect width="5000" height="2500" fill="blue"/></svg>"#;
        let png = render_svg_to_png(svg, None).expect("oversized svg should still render");
        let img = image::load_from_memory(&png).expect("valid png");
        assert!(img.width() <= MAX_RENDER_EDGE_PX as u32);
        assert!(img.height() <= MAX_RENDER_EDGE_PX as u32);
    }
}
