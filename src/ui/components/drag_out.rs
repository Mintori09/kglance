use iced::advanced::graphics::core::event::Event;
use iced::advanced::graphics::core::layout::{self, Layout};
use iced::advanced::graphics::core::mouse;
use iced::advanced::graphics::core::renderer;
use iced::advanced::graphics::core::widget::{self, Tree, Widget};
use iced::advanced::graphics::core::{Clipboard, Shell};
use iced::{Element, Length, Point, Rectangle, Size, Vector};

const GLOBAL_DRAG_OUT_THRESHOLD_SQ: f32 = 64.0;
const HANDLE_DRAG_OUT_THRESHOLD_SQ: f32 = 16.0;

#[derive(Debug, Clone, Copy, Default)]
enum PressState {
    #[default]
    Idle,
    PendingCtrlDrag {
        origin: Point,
    },
}

#[derive(Debug, Clone, Copy, Default)]
struct DragOutFilterState {
    press: PressState,
    ctrl_override: Option<bool>,
}

impl DragOutFilterState {
    fn is_ctrl_active(&self, fallback: bool) -> bool {
        self.ctrl_override.unwrap_or(fallback)
    }
}

/// Transparent wrapper widget that intercepts `Ctrl + Left Drag` (>= 8px) anywhere in the
/// preview window to initiate a native outgoing file drag-and-drop without triggering child
/// selection, scrolling, or seeking. Short `Ctrl + Click` (< 8px) replays the deferred press
/// and release so links and buttons keep working.
pub struct DragOutFilter<'a, Message, Theme = iced::Theme, Renderer = iced::Renderer> {
    content: Element<'a, Message, Theme, Renderer>,
    ctrl_held: bool,
    can_drag_out: bool,
    on_drag_out: Option<Box<dyn Fn() -> Message + 'a>>,
}

struct ForwardContext<'a, 'b, Message, Renderer> {
    child_tree: &'a mut Tree,
    layout: Layout<'a>,
    cursor: mouse::Cursor,
    renderer: &'a Renderer,
    clipboard: &'a mut dyn Clipboard,
    shell: &'a mut Shell<'b, Message>,
    viewport: &'a Rectangle,
}

impl<'a, Message, Theme, Renderer> DragOutFilter<'a, Message, Theme, Renderer> {
    pub fn new(content: impl Into<Element<'a, Message, Theme, Renderer>>) -> Self {
        Self {
            content: content.into(),
            ctrl_held: false,
            can_drag_out: true,
            on_drag_out: None,
        }
    }

    pub fn ctrl_held(mut self, ctrl_held: bool) -> Self {
        self.ctrl_held = ctrl_held;
        self
    }

    pub fn enabled(mut self, enabled: bool) -> Self {
        self.can_drag_out = enabled;
        self
    }

    pub fn on_drag_out(mut self, f: impl Fn() -> Message + 'a) -> Self {
        self.on_drag_out = Some(Box::new(f));
        self
    }

    fn replay_press_and_forward(
        &mut self,
        origin: Point,
        next_event: &Event,
        ctx: ForwardContext<'_, '_, Message, Renderer>,
    ) where
        Renderer: renderer::Renderer,
    {
        let press_event = Event::Mouse(mouse::Event::ButtonPressed(mouse::Button::Left));
        let mut press_messages = Vec::new();
        let mut press_shell = Shell::new(&mut press_messages);
        self.content.as_widget_mut().update(
            ctx.child_tree,
            &press_event,
            ctx.layout,
            mouse::Cursor::Available(origin),
            ctx.renderer,
            ctx.clipboard,
            &mut press_shell,
            ctx.viewport,
        );

        let mut next_messages = Vec::new();
        let mut next_shell = Shell::new(&mut next_messages);
        self.content.as_widget_mut().update(
            ctx.child_tree,
            next_event,
            ctx.layout,
            ctx.cursor,
            ctx.renderer,
            ctx.clipboard,
            &mut next_shell,
            ctx.viewport,
        );

        ctx.shell.merge(press_shell, std::convert::identity);
        ctx.shell.merge(next_shell, std::convert::identity);
    }
}

impl<'a, Message, Theme, Renderer> Widget<Message, Theme, Renderer>
    for DragOutFilter<'a, Message, Theme, Renderer>
where
    Renderer: renderer::Renderer,
{
    fn tag(&self) -> widget::tree::Tag {
        widget::tree::Tag::of::<DragOutFilterState>()
    }

    fn state(&self) -> widget::tree::State {
        widget::tree::State::new(DragOutFilterState::default())
    }

    fn size(&self) -> Size<Length> {
        self.content.as_widget().size()
    }

    fn size_hint(&self) -> Size<Length> {
        self.content.as_widget().size_hint()
    }

    fn layout(
        &mut self,
        tree: &mut Tree,
        renderer: &Renderer,
        limits: &layout::Limits,
    ) -> layout::Node {
        self.content
            .as_widget_mut()
            .layout(&mut tree.children[0], renderer, limits)
    }

    fn draw(
        &self,
        tree: &Tree,
        renderer: &mut Renderer,
        theme: &Theme,
        style: &renderer::Style,
        layout: Layout<'_>,
        cursor: mouse::Cursor,
        viewport: &Rectangle,
    ) {
        self.content.as_widget().draw(
            &tree.children[0],
            renderer,
            theme,
            style,
            layout,
            cursor,
            viewport,
        );
    }

    fn children(&self) -> Vec<Tree> {
        vec![Tree::new(&self.content)]
    }

    fn diff(&self, tree: &mut Tree) {
        tree.diff_children(std::slice::from_ref(&self.content));
    }

    fn operate(
        &mut self,
        tree: &mut Tree,
        layout: Layout<'_>,
        renderer: &Renderer,
        operation: &mut dyn iced::advanced::widget::Operation,
    ) {
        self.content
            .as_widget_mut()
            .operate(&mut tree.children[0], layout, renderer, operation);
    }

    fn update(
        &mut self,
        tree: &mut Tree,
        event: &Event,
        layout: Layout<'_>,
        cursor: mouse::Cursor,
        renderer: &Renderer,
        clipboard: &mut dyn Clipboard,
        shell: &mut Shell<'_, Message>,
        viewport: &Rectangle,
    ) {
        let state = tree.state.downcast_mut::<DragOutFilterState>();

        match event {
            Event::Keyboard(iced::keyboard::Event::ModifiersChanged(modifiers)) => {
                let ctrl = modifiers.control();
                state.ctrl_override = Some(ctrl);
                if !ctrl && let PressState::PendingCtrlDrag { origin } = state.press {
                    state.press = PressState::Idle;
                    self.replay_press_and_forward(
                        origin,
                        event,
                        ForwardContext {
                            child_tree: &mut tree.children[0],
                            layout,
                            cursor,
                            renderer,
                            clipboard,
                            shell,
                            viewport,
                        },
                    );
                    return;
                }
            }

            Event::Window(iced::window::Event::Unfocused) => {
                state.ctrl_override = Some(false);
                state.press = PressState::Idle;
            }

            Event::Mouse(mouse::Event::CursorLeft) => {
                state.press = PressState::Idle;
            }

            Event::Mouse(mouse::Event::ButtonPressed(mouse::Button::Left)) => {
                if self.can_drag_out
                    && state.is_ctrl_active(self.ctrl_held)
                    && let Some(origin) = cursor.position_over(layout.bounds())
                {
                    state.press = PressState::PendingCtrlDrag { origin };
                    shell.capture_event();
                    return;
                }
                state.press = PressState::Idle;
            }

            Event::Mouse(mouse::Event::CursorMoved { position }) => {
                if let PressState::PendingCtrlDrag { origin } = state.press {
                    if !self.can_drag_out {
                        state.press = PressState::Idle;
                    } else {
                        let dx = position.x - origin.x;
                        let dy = position.y - origin.y;
                        if dx * dx + dy * dy >= GLOBAL_DRAG_OUT_THRESHOLD_SQ {
                            state.press = PressState::Idle;
                            if let Some(ref on_drag_out) = self.on_drag_out {
                                shell.publish(on_drag_out());
                            }
                        }
                        shell.capture_event();
                        return;
                    }
                }
            }

            Event::Mouse(mouse::Event::ButtonReleased(mouse::Button::Left)) => {
                if let PressState::PendingCtrlDrag { origin } = state.press {
                    state.press = PressState::Idle;
                    self.replay_press_and_forward(
                        origin,
                        event,
                        ForwardContext {
                            child_tree: &mut tree.children[0],
                            layout,
                            cursor,
                            renderer,
                            clipboard,
                            shell,
                            viewport,
                        },
                    );
                    return;
                }
            }

            _ => {}
        }

        self.content.as_widget_mut().update(
            &mut tree.children[0],
            event,
            layout,
            cursor,
            renderer,
            clipboard,
            shell,
            viewport,
        );
    }

    fn mouse_interaction(
        &self,
        tree: &Tree,
        layout: Layout<'_>,
        cursor: mouse::Cursor,
        viewport: &Rectangle,
        renderer: &Renderer,
    ) -> mouse::Interaction {
        let state = tree.state.downcast_ref::<DragOutFilterState>();
        if matches!(state.press, PressState::PendingCtrlDrag { .. }) {
            return mouse::Interaction::Grabbing;
        }
        self.content.as_widget().mouse_interaction(
            &tree.children[0],
            layout,
            cursor,
            viewport,
            renderer,
        )
    }

    fn overlay<'b>(
        &'b mut self,
        tree: &'b mut Tree,
        layout: Layout<'b>,
        renderer: &Renderer,
        viewport: &Rectangle,
        translation: Vector,
    ) -> Option<iced::advanced::overlay::Element<'b, Message, Theme, Renderer>> {
        self.content.as_widget_mut().overlay(
            &mut tree.children[0],
            layout,
            renderer,
            viewport,
            translation,
        )
    }
}

impl<'a, Message: 'a, Theme: 'a, Renderer: 'a> From<DragOutFilter<'a, Message, Theme, Renderer>>
    for Element<'a, Message, Theme, Renderer>
where
    Renderer: renderer::Renderer,
{
    fn from(filter: DragOutFilter<'a, Message, Theme, Renderer>) -> Self {
        Element::new(filter)
    }
}

#[derive(Debug, Clone, Copy, Default)]
struct DragHandleState {
    press_origin: Option<Point>,
}

/// Compact drag-out chip widget (no modifier key required) that initiates outgoing file DnD
/// once dragged past a short movement threshold.
pub struct DragHandle<'a, Message, Theme = iced::Theme, Renderer = iced::Renderer> {
    content: Element<'a, Message, Theme, Renderer>,
    on_drag_out: Option<Box<dyn Fn() -> Message + 'a>>,
}

impl<'a, Message, Theme, Renderer> DragHandle<'a, Message, Theme, Renderer> {
    pub fn new(content: impl Into<Element<'a, Message, Theme, Renderer>>) -> Self {
        Self {
            content: content.into(),
            on_drag_out: None,
        }
    }

    pub fn on_drag_out(mut self, f: impl Fn() -> Message + 'a) -> Self {
        self.on_drag_out = Some(Box::new(f));
        self
    }
}

impl<'a, Message, Theme, Renderer> Widget<Message, Theme, Renderer>
    for DragHandle<'a, Message, Theme, Renderer>
where
    Renderer: renderer::Renderer,
{
    fn tag(&self) -> widget::tree::Tag {
        widget::tree::Tag::of::<DragHandleState>()
    }

    fn state(&self) -> widget::tree::State {
        widget::tree::State::new(DragHandleState::default())
    }

    fn size(&self) -> Size<Length> {
        self.content.as_widget().size()
    }

    fn size_hint(&self) -> Size<Length> {
        self.content.as_widget().size_hint()
    }

    fn layout(
        &mut self,
        tree: &mut Tree,
        renderer: &Renderer,
        limits: &layout::Limits,
    ) -> layout::Node {
        self.content
            .as_widget_mut()
            .layout(&mut tree.children[0], renderer, limits)
    }

    fn draw(
        &self,
        tree: &Tree,
        renderer: &mut Renderer,
        theme: &Theme,
        style: &renderer::Style,
        layout: Layout<'_>,
        cursor: mouse::Cursor,
        viewport: &Rectangle,
    ) {
        self.content.as_widget().draw(
            &tree.children[0],
            renderer,
            theme,
            style,
            layout,
            cursor,
            viewport,
        );
    }

    fn children(&self) -> Vec<Tree> {
        vec![Tree::new(&self.content)]
    }

    fn diff(&self, tree: &mut Tree) {
        tree.diff_children(std::slice::from_ref(&self.content));
    }

    fn operate(
        &mut self,
        tree: &mut Tree,
        layout: Layout<'_>,
        renderer: &Renderer,
        operation: &mut dyn iced::advanced::widget::Operation,
    ) {
        self.content
            .as_widget_mut()
            .operate(&mut tree.children[0], layout, renderer, operation);
    }

    fn update(
        &mut self,
        tree: &mut Tree,
        event: &Event,
        layout: Layout<'_>,
        cursor: mouse::Cursor,
        renderer: &Renderer,
        clipboard: &mut dyn Clipboard,
        shell: &mut Shell<'_, Message>,
        viewport: &Rectangle,
    ) {
        let state = tree.state.downcast_mut::<DragHandleState>();

        match event {
            Event::Mouse(mouse::Event::ButtonPressed(mouse::Button::Left)) => {
                if let Some(origin) = cursor.position_over(layout.bounds()) {
                    state.press_origin = Some(origin);
                    shell.capture_event();
                    return;
                }
            }

            Event::Mouse(mouse::Event::CursorMoved { position }) => {
                if let Some(origin) = state.press_origin {
                    let dx = position.x - origin.x;
                    let dy = position.y - origin.y;
                    if dx * dx + dy * dy >= HANDLE_DRAG_OUT_THRESHOLD_SQ {
                        state.press_origin = None;
                        if let Some(ref on_drag_out) = self.on_drag_out {
                            shell.publish(on_drag_out());
                        }
                    }
                    shell.capture_event();
                    return;
                }
            }

            Event::Mouse(mouse::Event::ButtonReleased(mouse::Button::Left))
            | Event::Mouse(mouse::Event::CursorLeft)
            | Event::Window(iced::window::Event::Unfocused) => {
                state.press_origin = None;
            }

            _ => {}
        }

        self.content.as_widget_mut().update(
            &mut tree.children[0],
            event,
            layout,
            cursor,
            renderer,
            clipboard,
            shell,
            viewport,
        );
    }

    fn mouse_interaction(
        &self,
        tree: &Tree,
        layout: Layout<'_>,
        cursor: mouse::Cursor,
        _viewport: &Rectangle,
        _renderer: &Renderer,
    ) -> mouse::Interaction {
        let state = tree.state.downcast_ref::<DragHandleState>();
        if state.press_origin.is_some() {
            mouse::Interaction::Grabbing
        } else if cursor.is_over(layout.bounds()) {
            mouse::Interaction::Grab
        } else {
            mouse::Interaction::Idle
        }
    }

    fn overlay<'b>(
        &'b mut self,
        tree: &'b mut Tree,
        layout: Layout<'b>,
        renderer: &Renderer,
        viewport: &Rectangle,
        translation: Vector,
    ) -> Option<iced::advanced::overlay::Element<'b, Message, Theme, Renderer>> {
        self.content.as_widget_mut().overlay(
            &mut tree.children[0],
            layout,
            renderer,
            viewport,
            translation,
        )
    }
}

impl<'a, Message: 'a, Theme: 'a, Renderer: 'a> From<DragHandle<'a, Message, Theme, Renderer>>
    for Element<'a, Message, Theme, Renderer>
where
    Renderer: renderer::Renderer,
{
    fn from(handle: DragHandle<'a, Message, Theme, Renderer>) -> Self {
        Element::new(handle)
    }
}

#[cfg(test)]
#[path = "drag_out_tests.rs"]
mod tests;
