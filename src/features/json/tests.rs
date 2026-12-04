use crate::app::test_util::test_app;
use crate::core::scroll::GestureState;
use crate::features::json::update::{handle_smooth_scroll_tick, handle_wheel_scrolled};
use iced::mouse::ScrollDelta;

fn create_json_test_app() -> crate::app::KglanceApp {
    let mut app = test_app(Some(crate::core::PreviewData::Json {
        nodes: vec![],
        content: "{}".to_string(),
        pretty: "{}".to_string(),
        has_parse_error: false,
    }));
    app.state.config.ui.json_tree_view = true;
    app.state.json.viewport_height = 800.0;
    app.state.json.total_content_height = 4000.0;
    app.state.json.scroll_y = 100.0;
    app
}

#[test]
fn test_json_tree_handle_wheel_scrolled_lines_and_pixels() {
    let mut app = create_json_test_app();

    // 1. Lines: Mouse wheel discrete step (-1 notch down)
    let delta_lines = ScrollDelta::Lines { x: 0.0, y: -1.0 };
    let _ = handle_wheel_scrolled(&mut app, delta_lines);
    assert_eq!(app.state.json.smooth_scroll.target_y, 220.0);
    assert!(app.state.json.smooth_scroll.is_animating);

    // 2. Pixels: Touchpad gesture produces direct displacement
    let delta_pixels = ScrollDelta::Pixels { x: 0.0, y: -20.0 };
    let _ = handle_wheel_scrolled(&mut app, delta_pixels);
    assert_eq!(app.state.json.scroll_y, 150.0);
    assert_eq!(
        app.state.json.scroll_controller.state(),
        GestureState::Dragging
    );

    // 3. Fast swipe in rapid succession
    std::thread::sleep(std::time::Duration::from_millis(15));
    let delta_pixels_fast = ScrollDelta::Pixels { x: 0.0, y: -30.0 };
    let _ = handle_wheel_scrolled(&mut app, delta_pixels_fast);
    assert_eq!(app.state.json.scroll_y, 225.0);
    assert_eq!(
        app.state.json.scroll_controller.state(),
        GestureState::Dragging
    );

    // 4. Instant fling on gesture release (zero delta)
    let delta_pixels_zero = ScrollDelta::Pixels { x: 0.0, y: 0.0 };
    let _ = handle_wheel_scrolled(&mut app, delta_pixels_zero);
    assert!(app.state.json.scroll_controller.is_animating());
    assert_eq!(
        app.state.json.scroll_controller.state(),
        GestureState::Flinging
    );

    // 5. Ctrl held down suppresses wheel scrolling
    app.ctrl_held = true;
    let old_target = app.state.json.smooth_scroll.target_y;
    let _ = handle_wheel_scrolled(&mut app, delta_lines);
    assert_eq!(app.state.json.smooth_scroll.target_y, old_target);
}

#[test]
fn test_json_tree_handle_smooth_scroll_tick() {
    let mut app = create_json_test_app();
    app.state
        .json
        .smooth_scroll
        .start_navigation(100.0, 500.0, 3000.0);

    let now1 = std::time::Instant::now();
    let _ = handle_smooth_scroll_tick(&mut app, now1);

    let now2 = now1 + std::time::Duration::from_millis(100);
    let _ = handle_smooth_scroll_tick(&mut app, now2);
    assert!(app.state.json.scroll_y > 100.0);
}

#[test]
fn test_json_wheel_scroll_interrupts_active_kinetic_scroll() {
    let mut app = create_json_test_app();
    app.state.json.viewport_height = 800.0;
    app.state.json.total_content_height = 5000.0;
    app.state.json.scroll_y = 100.0;

    // 1. Start kinetic fling
    app.state
        .json
        .scroll_controller
        .start_kinetic(100.0, 1500.0, 4200.0);
    assert!(app.state.json.scroll_controller.is_animating());

    // 2. User turns the mouse wheel (Lines)
    let delta = iced::mouse::ScrollDelta::Lines { x: 0.0, y: -2.0 };
    let _ = handle_wheel_scrolled(&mut app, delta);

    // Active kinetic fling must be cancelled
    assert!(!app.state.json.scroll_controller.is_animating());
    assert!(app.state.json.smooth_scroll.is_animating);

    // 3. Frame tick must advance smooth scroll, NOT kinetic fling
    let now = std::time::Instant::now();
    let _ = handle_smooth_scroll_tick(&mut app, now);
    assert!(!app.state.json.scroll_controller.is_animating());
    assert!(app.state.json.scroll_y > 100.0);
}

#[test]
fn test_json_wheel_scrolled_when_smooth_scroll_disabled() {
    let mut app = create_json_test_app();
    app.state.config.scroll.smooth_scroll_enabled = false;
    app.state.apply_scroll_controllers();

    // Lines: 1 notch down (-1.0) with viewport_height = 800.0, initial scroll_y = 100.0 (step = 120.0px) -> scroll_y: 220.0
    let delta_lines = ScrollDelta::Lines { x: 0.0, y: -1.0 };
    let _ = handle_wheel_scrolled(&mut app, delta_lines);

    assert_eq!(app.state.json.scroll_y, 220.0);
    assert!(!app.state.json.smooth_scroll.is_animating());
    assert_eq!(app.state.json.smooth_scroll.position_y(), 220.0);

    // Clamping: Scroll up past the top boundary clamps to 0.0
    let delta_up_excess = ScrollDelta::Lines { x: 0.0, y: 10.0 };
    let _ = handle_wheel_scrolled(&mut app, delta_up_excess);
    assert_eq!(app.state.json.scroll_y, 0.0);
    assert!(!app.state.json.smooth_scroll.is_animating());
    assert_eq!(app.state.json.smooth_scroll.position_y(), 0.0);
}

#[test]
fn test_json_toggle_mode_applies_scroll_config_to_raw_text() {
    let mut app = create_json_test_app();
    app.state.json.pretty_content = "{\n  \"key\": \"value\"\n}".to_string();
    app.state.config.scroll.smooth_scroll_enabled = false;
    app.state.apply_scroll_controllers();

    let _ = crate::features::json::update::handle_toggle_mode(&mut app);

    assert!(!app.state.config.ui.json_tree_view);
    assert!(!app.state.json.raw_text.scroll_controller.smooth_enabled);
    assert!(!app.state.json.raw_text.smooth_scroll.smooth_enabled);
}
