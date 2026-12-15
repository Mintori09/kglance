use kglance_ui::drag_out::DragOutFilter;

#[test]
fn test_drag_out_filter_builder() {
    let content: iced::Element<'_, ()> = iced::widget::text("test").into();
    let _filter = DragOutFilter::new(content)
        .ctrl_held(true)
        .enabled(true)
        .on_drag_out(|| ());
}
