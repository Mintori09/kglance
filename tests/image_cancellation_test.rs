use std::sync::atomic::Ordering;

#[test]
fn test_handle_decoded_ignores_stale_load_id() {
    let mut app = kglance::app::KglanceApp::default();
    app.state.image.load_id.store(5, Ordering::Relaxed);

    let dummy_handle = iced::widget::image::Handle::from_bytes(vec![0u8; 10]);
    let stale_load_id = 4;

    let _ = kglance::features::image::handle_decoded(
        &mut app,
        stale_load_id,
        dummy_handle,
        None,
        100,
        100,
    );

    // State should not be updated to Ready or have handle set
    assert_ne!(
        app.state.image.load_state,
        kglance::features::image::ImageLoadState::Ready
    );
    assert!(app.state.image.handle.is_none());
    assert_eq!(app.state.image.display_width, 0);
    assert_eq!(app.state.image.display_height, 0);
}

#[test]
fn test_handle_decoded_accepts_matching_load_id() {
    let mut app = kglance::app::KglanceApp::default();
    app.state.image.load_id.store(5, Ordering::Relaxed);

    let dummy_handle = iced::widget::image::Handle::from_bytes(vec![0u8; 10]);
    let matching_load_id = 5;

    let _ = kglance::features::image::handle_decoded(
        &mut app,
        matching_load_id,
        dummy_handle,
        None,
        100,
        100,
    );

    assert_eq!(
        app.state.image.load_state,
        kglance::features::image::ImageLoadState::Ready
    );
    assert!(app.state.image.handle.is_some());
    assert_eq!(app.state.image.display_width, 100);
    assert_eq!(app.state.image.display_height, 100);
}

#[test]
fn test_generation_id_invalidation_increments_state() {
    let app = kglance::app::KglanceApp::default();
    let initial_gen = app.state.generation_id.load(Ordering::Relaxed);

    app.invalidate_render_generations();
    let new_gen = app.state.generation_id.load(Ordering::Relaxed);

    assert_ne!(initial_gen, new_gen);
    assert_eq!(new_gen, initial_gen + 1);
}
