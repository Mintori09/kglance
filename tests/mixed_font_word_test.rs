//! Regression test for the vendored cosmic-text patch: an ASCII word made of
//! spans with different fonts, such as `(` + inline code + `)`, must shape each
//! span with its own font.

use iced::advanced::graphics::text::cosmic_text::{
    Attrs, Buffer, Family, FontSystem, Metrics, Shaping, fontdb,
};

fn glyph_fonts(font_system: &mut FontSystem, spans: &[(&str, Attrs<'_>)]) -> Vec<fontdb::ID> {
    let mut buffer = Buffer::new(font_system, Metrics::new(14.0, 20.0));
    let default = Attrs::new().family(Family::SansSerif);
    buffer.set_rich_text(
        font_system,
        spans.iter().map(|(text, attrs)| (*text, attrs.clone())),
        &default,
        Shaping::Advanced,
        None,
    );
    buffer.shape_until_scroll(font_system, false);
    buffer
        .layout_runs()
        .flat_map(|run| run.glyphs.iter().map(|glyph| glyph.font_id))
        .collect()
}

#[test]
fn inline_code_inside_punctuation_keeps_monospace_font() {
    let mut font_system = FontSystem::new();
    let sans = Attrs::new().family(Family::SansSerif);
    let mono = Attrs::new().family(Family::Monospace);

    let mono_alone = glyph_fonts(&mut font_system, &[("code", mono.clone())]);
    let sans_alone = glyph_fonts(&mut font_system, &[("(", sans.clone())]);
    let mixed = glyph_fonts(
        &mut font_system,
        &[("(", sans.clone()), ("code", mono), (")", sans)],
    );

    assert_eq!(&mixed[..1], &sans_alone[..]);
    assert_eq!(&mixed[1..5], &mono_alone[..]);
}
