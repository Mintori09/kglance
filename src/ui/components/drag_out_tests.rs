use super::*;
use iced::advanced::graphics::core::clipboard::Null as NullClipboard;
use iced::advanced::layout::Node;
use std::cell::RefCell;
use std::rc::Rc;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum TestMsg {
    DragOut,
    ChildClicked,
}

struct RecordingChild {
    events: Rc<RefCell<Vec<Event>>>,
    is_pressed: bool,
}

impl RecordingChild {
    fn new(events: Rc<RefCell<Vec<Event>>>) -> Self {
        Self {
            events,
            is_pressed: false,
        }
    }
}

impl Widget<TestMsg, iced::Theme, ()> for RecordingChild {
    fn size(&self) -> Size<Length> {
        Size::new(Length::Fill, Length::Fill)
    }

    fn layout(&mut self, _tree: &mut Tree, _renderer: &(), limits: &layout::Limits) -> Node {
        Node::new(limits.max())
    }

    fn draw(
        &self,
        _tree: &Tree,
        _renderer: &mut (),
        _theme: &iced::Theme,
        _style: &renderer::Style,
        _layout: Layout<'_>,
        _cursor: mouse::Cursor,
        _viewport: &Rectangle,
    ) {
    }

    fn update(
        &mut self,
        _tree: &mut Tree,
        event: &Event,
        _layout: Layout<'_>,
        _cursor: mouse::Cursor,
        _renderer: &(),
        _clipboard: &mut dyn Clipboard,
        shell: &mut Shell<'_, TestMsg>,
        _viewport: &Rectangle,
    ) {
        if shell.is_event_captured() {
            return;
        }
        self.events.borrow_mut().push(event.clone());
        match event {
            Event::Mouse(mouse::Event::ButtonPressed(mouse::Button::Left)) => {
                self.is_pressed = true;
                shell.capture_event();
            }
            Event::Mouse(mouse::Event::ButtonReleased(mouse::Button::Left)) if self.is_pressed => {
                self.is_pressed = false;
                shell.publish(TestMsg::ChildClicked);
                shell.capture_event();
            }
            _ => {}
        }
    }
}

fn dispatch_filter_event(
    filter: &mut DragOutFilter<'_, TestMsg, iced::Theme, ()>,
    tree: &mut Tree,
    event: Event,
    cursor: mouse::Cursor,
    messages: &mut Vec<TestMsg>,
) -> iced::event::Status {
    let bounds = Rectangle::new(Point::ORIGIN, Size::new(400.0, 400.0));
    let node = Node::new(bounds.size());
    let layout = Layout::new(&node);
    let mut clipboard = NullClipboard;
    let mut shell = Shell::new(messages);
    filter.update(
        tree,
        &event,
        layout,
        cursor,
        &(),
        &mut clipboard,
        &mut shell,
        &bounds,
    );
    shell.event_status()
}

#[test]
fn ctrl_drag_past_threshold_triggers_drag_out_without_forwarding_press() {
    let recorded = Rc::new(RefCell::new(Vec::new()));
    let child: Element<'_, TestMsg, iced::Theme, ()> =
        Element::new(RecordingChild::new(Rc::clone(&recorded)));
    let mut filter = DragOutFilter::new(child)
        .ctrl_held(true)
        .enabled(true)
        .on_drag_out(|| TestMsg::DragOut);
    let mut tree = Tree::new(&filter as &dyn Widget<TestMsg, iced::Theme, ()>);
    let mut messages = Vec::new();

    let press_status = dispatch_filter_event(
        &mut filter,
        &mut tree,
        Event::Mouse(mouse::Event::ButtonPressed(mouse::Button::Left)),
        mouse::Cursor::Available(Point::new(50.0, 50.0)),
        &mut messages,
    );
    assert_eq!(press_status, iced::event::Status::Captured);
    assert!(recorded.borrow().is_empty());
    assert!(messages.is_empty());

    let move_status = dispatch_filter_event(
        &mut filter,
        &mut tree,
        Event::Mouse(mouse::Event::CursorMoved {
            position: Point::new(62.0, 50.0),
        }),
        mouse::Cursor::Available(Point::new(62.0, 50.0)),
        &mut messages,
    );
    assert_eq!(move_status, iced::event::Status::Captured);
    assert_eq!(messages, vec![TestMsg::DragOut]);
    assert!(recorded.borrow().is_empty());
}

#[test]
fn ctrl_click_without_drag_replays_press_and_fires_capturing_child() {
    let recorded = Rc::new(RefCell::new(Vec::new()));
    let child: Element<'_, TestMsg, iced::Theme, ()> =
        Element::new(RecordingChild::new(Rc::clone(&recorded)));
    let mut filter = DragOutFilter::new(child)
        .ctrl_held(true)
        .enabled(true)
        .on_drag_out(|| TestMsg::DragOut);
    let mut tree = Tree::new(&filter as &dyn Widget<TestMsg, iced::Theme, ()>);
    let mut messages = Vec::new();

    dispatch_filter_event(
        &mut filter,
        &mut tree,
        Event::Mouse(mouse::Event::ButtonPressed(mouse::Button::Left)),
        mouse::Cursor::Available(Point::new(40.0, 40.0)),
        &mut messages,
    );
    let release_status = dispatch_filter_event(
        &mut filter,
        &mut tree,
        Event::Mouse(mouse::Event::ButtonReleased(mouse::Button::Left)),
        mouse::Cursor::Available(Point::new(41.0, 41.0)),
        &mut messages,
    );

    assert_eq!(release_status, iced::event::Status::Captured);
    assert_eq!(messages, vec![TestMsg::ChildClicked]);
    let events = recorded.borrow();
    assert_eq!(events.len(), 2);
    assert!(matches!(
        events[0],
        Event::Mouse(mouse::Event::ButtonPressed(mouse::Button::Left))
    ));
    assert!(matches!(
        events[1],
        Event::Mouse(mouse::Event::ButtonReleased(mouse::Button::Left))
    ));
}

#[test]
fn releasing_ctrl_mid_press_transitions_cleanly_to_capturing_child() {
    let recorded = Rc::new(RefCell::new(Vec::new()));
    let child: Element<'_, TestMsg, iced::Theme, ()> =
        Element::new(RecordingChild::new(Rc::clone(&recorded)));
    let mut filter = DragOutFilter::new(child)
        .ctrl_held(true)
        .enabled(true)
        .on_drag_out(|| TestMsg::DragOut);
    let mut tree = Tree::new(&filter as &dyn Widget<TestMsg, iced::Theme, ()>);
    let mut messages = Vec::new();

    dispatch_filter_event(
        &mut filter,
        &mut tree,
        Event::Mouse(mouse::Event::ButtonPressed(mouse::Button::Left)),
        mouse::Cursor::Available(Point::new(20.0, 20.0)),
        &mut messages,
    );
    dispatch_filter_event(
        &mut filter,
        &mut tree,
        Event::Keyboard(iced::keyboard::Event::ModifiersChanged(
            iced::keyboard::Modifiers::empty(),
        )),
        mouse::Cursor::Available(Point::new(20.0, 20.0)),
        &mut messages,
    );

    assert!(messages.is_empty());
    let events = recorded.borrow();
    assert_eq!(events.len(), 2);
    assert!(matches!(
        events[0],
        Event::Mouse(mouse::Event::ButtonPressed(mouse::Button::Left))
    ));
    assert!(matches!(
        events[1],
        Event::Keyboard(iced::keyboard::Event::ModifiersChanged(_))
    ));
}

#[test]
fn disabling_filter_mid_press_cancels_pending_drag_out() {
    let recorded = Rc::new(RefCell::new(Vec::new()));
    let child: Element<'_, TestMsg, iced::Theme, ()> =
        Element::new(RecordingChild::new(Rc::clone(&recorded)));
    let mut filter = DragOutFilter::new(child)
        .ctrl_held(true)
        .enabled(true)
        .on_drag_out(|| TestMsg::DragOut);
    let mut tree = Tree::new(&filter as &dyn Widget<TestMsg, iced::Theme, ()>);
    let mut messages = Vec::new();

    dispatch_filter_event(
        &mut filter,
        &mut tree,
        Event::Mouse(mouse::Event::ButtonPressed(mouse::Button::Left)),
        mouse::Cursor::Available(Point::new(50.0, 50.0)),
        &mut messages,
    );

    filter.can_drag_out = false;
    dispatch_filter_event(
        &mut filter,
        &mut tree,
        Event::Mouse(mouse::Event::CursorMoved {
            position: Point::new(80.0, 50.0),
        }),
        mouse::Cursor::Available(Point::new(80.0, 50.0)),
        &mut messages,
    );

    assert!(messages.is_empty());
}

#[test]
fn drag_handle_triggers_on_short_drag_without_ctrl() {
    let recorded = Rc::new(RefCell::new(Vec::new()));
    let child: Element<'_, TestMsg, iced::Theme, ()> =
        Element::new(RecordingChild::new(Rc::clone(&recorded)));
    let mut handle = DragHandle::new(child).on_drag_out(|| TestMsg::DragOut);
    let mut tree = Tree::new(&handle as &dyn Widget<TestMsg, iced::Theme, ()>);
    let bounds = Rectangle::new(Point::ORIGIN, Size::new(24.0, 24.0));
    let node = Node::new(bounds.size());
    let layout = Layout::new(&node);
    let mut clipboard = NullClipboard;
    let mut messages = Vec::new();

    {
        let mut shell = Shell::new(&mut messages);
        handle.update(
            &mut tree,
            &Event::Mouse(mouse::Event::ButtonPressed(mouse::Button::Left)),
            layout,
            mouse::Cursor::Available(Point::new(10.0, 10.0)),
            &(),
            &mut clipboard,
            &mut shell,
            &bounds,
        );
    }
    assert!(messages.is_empty());

    {
        let mut shell = Shell::new(&mut messages);
        handle.update(
            &mut tree,
            &Event::Mouse(mouse::Event::CursorMoved {
                position: Point::new(16.0, 10.0),
            }),
            layout,
            mouse::Cursor::Available(Point::new(16.0, 10.0)),
            &(),
            &mut clipboard,
            &mut shell,
            &bounds,
        );
    }
    assert_eq!(messages, vec![TestMsg::DragOut]);
}
