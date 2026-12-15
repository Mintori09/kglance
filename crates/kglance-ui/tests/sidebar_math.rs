use kglance_ui::sidebar::{
    DEFAULT_MAX_SIDEBAR_WIDTH, DEFAULT_MIN_SIDEBAR_WIDTH, PDF_MAX_SIDEBAR_WIDTH,
    PDF_MIN_SIDEBAR_WIDTH, apply_sidebar_drag, end_sidebar_drag, start_sidebar_drag,
};

#[test]
fn test_default_sidebar_drag_clamping() {
    let mut width = 240.0;
    let mut dragging = false;
    let mut drag_start_x = None;
    let mut drag_start_width = 0.0;

    start_sidebar_drag(
        &mut dragging,
        &mut drag_start_x,
        &mut drag_start_width,
        width,
    );
    assert!(dragging);

    // First call sets anchor
    apply_sidebar_drag(
        &mut drag_start_x,
        &mut drag_start_width,
        &mut width,
        100.0,
        DEFAULT_MIN_SIDEBAR_WIDTH,
        DEFAULT_MAX_SIDEBAR_WIDTH,
    );

    apply_sidebar_drag(
        &mut drag_start_x,
        &mut drag_start_width,
        &mut width,
        -1000.0,
        DEFAULT_MIN_SIDEBAR_WIDTH,
        DEFAULT_MAX_SIDEBAR_WIDTH,
    );
    assert_eq!(width, DEFAULT_MIN_SIDEBAR_WIDTH);

    apply_sidebar_drag(
        &mut drag_start_x,
        &mut drag_start_width,
        &mut width,
        5000.0,
        DEFAULT_MIN_SIDEBAR_WIDTH,
        DEFAULT_MAX_SIDEBAR_WIDTH,
    );
    assert_eq!(width, DEFAULT_MAX_SIDEBAR_WIDTH);

    end_sidebar_drag(&mut dragging);
    assert!(!dragging);
}

#[test]
fn test_pdf_sidebar_drag_clamping() {
    let mut width = 200.0;
    let mut dragging = false;
    let mut drag_start_x = None;
    let mut drag_start_width = 0.0;

    start_sidebar_drag(
        &mut dragging,
        &mut drag_start_x,
        &mut drag_start_width,
        width,
    );
    apply_sidebar_drag(
        &mut drag_start_x,
        &mut drag_start_width,
        &mut width,
        50.0,
        PDF_MIN_SIDEBAR_WIDTH,
        PDF_MAX_SIDEBAR_WIDTH,
    );

    apply_sidebar_drag(
        &mut drag_start_x,
        &mut drag_start_width,
        &mut width,
        -500.0,
        PDF_MIN_SIDEBAR_WIDTH,
        PDF_MAX_SIDEBAR_WIDTH,
    );
    assert_eq!(width, PDF_MIN_SIDEBAR_WIDTH);

    apply_sidebar_drag(
        &mut drag_start_x,
        &mut drag_start_width,
        &mut width,
        5000.0,
        PDF_MIN_SIDEBAR_WIDTH,
        PDF_MAX_SIDEBAR_WIDTH,
    );
    assert_eq!(width, PDF_MAX_SIDEBAR_WIDTH);
}
