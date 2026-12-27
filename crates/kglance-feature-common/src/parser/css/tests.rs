use super::*;

#[test]
fn test_parse_stylesheet_and_specificity() {
    let css = r#"
        p { color: #112233; text-align: left; }
        .intro { color: rgb(255, 0, 0); text-align: center; font-weight: bold; }
        #lead { color: #00ff00; }
    "#;
    let sheet = parse_stylesheet(css, false);
    let node = ElementNode {
        tag: "p",
        id: Some("lead"),
        classes: &["intro"],
    };
    let style = resolve_style(&sheet, &node, None, &[]);
    assert_eq!(
        style,
        ComputedStyle {
            color: Some([0, 255, 0, 255]),
            align: TextAlign::Center,
            is_bold: true,
            ..Default::default()
        }
    );
}

#[test]
fn test_important_and_inline_override() {
    let css = r#"
        p { color: #ff0000 !important; margin: 10px 20px; background: #111111; }
    "#;
    let sheet = parse_stylesheet(css, false);
    let node = ElementNode {
        tag: "p",
        id: None,
        classes: &[],
    };

    // Normal inline beats normal stylesheet (background), but stylesheet !important beats normal inline (color).
    let inline = parse_inline_style("color: #0000ff; background: #222222; padding-left: 8px;");
    let style = resolve_style(&sheet, &node, None, &inline);
    assert_eq!(
        style,
        ComputedStyle {
            color: Some([255, 0, 0, 255]),
            background_color: Some([34, 34, 34, 255]),
            margin: BoxSpacing {
                top: Some(10.0),
                right: Some(20.0),
                bottom: Some(10.0),
                left: Some(20.0),
            },
            padding: BoxSpacing {
                left: Some(8.0),
                ..Default::default()
            },
            ..Default::default()
        }
    );

    // Inline !important beats stylesheet !important.
    let inline_imp = parse_inline_style("color: #00ff00 !important;");
    let style_imp = resolve_style(&sheet, &node, None, &inline_imp);
    assert_eq!(style_imp.color, Some([0, 255, 0, 255]));
}

#[test]
fn test_inheritance_and_media_prefers_color_scheme() {
    let css = r#"
        @media (prefers-color-scheme: dark) {
            body { color: #eeeeee; font-style: italic; }
        }
        @media (prefers-color-scheme: light) {
            body { color: #111111; }
        }
    "#;
    let dark_sheet = parse_stylesheet(css, true);
    let body_style = resolve_style(
        &dark_sheet,
        &ElementNode {
            tag: "body",
            id: None,
            classes: &[],
        },
        None,
        &[],
    );
    let child_style = resolve_style(
        &dark_sheet,
        &ElementNode {
            tag: "p",
            id: None,
            classes: &[],
        },
        Some(&body_style),
        &[],
    );
    assert_eq!(
        child_style,
        ComputedStyle {
            color: Some([238, 238, 238, 255]),
            is_italic: true,
            ..Default::default()
        }
    );
}

#[test]
fn test_unsupported_selectors_are_skipped_not_match_all() {
    let css = r#"
        [hidden] { display: none; }
        a:hover { color: #ff0000; }
        p::before { color: #00ff00; }
        div p { color: #0000ff; }
    "#;
    let sheet = parse_stylesheet(css, false);
    let p_node = ElementNode {
        tag: "p",
        id: None,
        classes: &[],
    };
    let div_node = ElementNode {
        tag: "div",
        id: None,
        classes: &[],
    };
    assert_eq!(
        resolve_style(&sheet, &p_node, None, &[]),
        ComputedStyle::default()
    );
    assert_eq!(
        resolve_style(&sheet, &div_node, None, &[]),
        ComputedStyle::default()
    );
}

#[test]
fn test_font_family_border_none_text_decoration_reset_and_dimensions() {
    let sheet = parse_stylesheet("p { text-decoration: underline line-through; }", false);
    let inline = parse_inline_style(
        r#"font-family: "Georgia", serif; border: none; text-decoration: none; width: 200px; max-width: 400px; height: 50px;"#,
    );
    let node = ElementNode {
        tag: "p",
        id: None,
        classes: &[],
    };
    let style = resolve_style(&sheet, &node, None, &inline);
    assert_eq!(
        style,
        ComputedStyle {
            font_family: Some("Georgia".to_string()),
            border: BorderStyle {
                width: Some(0.0),
                color: None,
                radius: None,
            },
            is_underline: false,
            is_strikethrough: false,
            width: Some(200.0),
            max_width: Some(400.0),
            height: Some(50.0),
            ..Default::default()
        }
    );

    // Percentage widths should not be misconverted against the 16px font base.
    let pct_inline = parse_inline_style("width: 100%; max-width: 80%; height: 50%;");
    let pct_style = resolve_style(&ParsedStylesheet::default(), &node, None, &pct_inline);
    assert_eq!(pct_style, ComputedStyle::default());
}

#[test]
fn test_error_recovery_and_media_print_filtering() {
    let css = r#"
        @media print {
            p { color: #ff0000; }
        }
        .broken { color: ???invalid; font-weight: bold; }
        p { color: #00aa55; bogus-prop: 123px; }
    "#;
    let sheet = parse_stylesheet(css, false);
    let p_node = ElementNode {
        tag: "p",
        id: None,
        classes: &["broken"],
    };
    let inline = parse_inline_style("bad-prop: !!!; text-align: center; color: #123456;");
    let style = resolve_style(&sheet, &p_node, None, &inline);
    assert_eq!(
        style,
        ComputedStyle {
            color: Some([0x12, 0x34, 0x56, 255]),
            align: TextAlign::Center,
            is_bold: true,
            ..Default::default()
        }
    );
}

#[test]
fn test_single_side_border_none_and_percentage_box_spacing() {
    let inline = parse_inline_style(
        "border: 1px solid #333333; border-bottom: none; padding: 5%; margin-left: 10%; border-radius: 50%; text-indent: 5%;",
    );
    let node = ElementNode {
        tag: "div",
        id: None,
        classes: &[],
    };
    let style = resolve_style(&ParsedStylesheet::default(), &node, None, &inline);
    assert_eq!(
        style,
        ComputedStyle {
            border: BorderStyle {
                width: Some(1.0),
                color: Some([0x33, 0x33, 0x33, 255]),
                radius: None,
            },
            ..Default::default()
        }
    );
}
