use iced::widget::{Id, button, container, row, text, text_input};
use iced::{Element, Length};
use kglance_theme::{default_button, default_text_input};

const DEFAULT_SPACING: f32 = 10.0;
const DEFAULT_PADDING: u16 = 5;
const INFO_TEXT_SIZE: f32 = 14.0;

const LABEL_NEXT: &str = "Next";
const LABEL_PREV: &str = "Prev";
const LABEL_CLOSE: &str = "Close";

pub const TXT_SEARCH_INPUT_ID: &str = "txt_search_input";
pub const MD_SEARCH_INPUT_ID: &str = "md_search_input";
pub const JSON_SEARCH_INPUT_ID: &str = "json_search_input";
pub const SS_SEARCH_INPUT_ID: &str = "ss_search_input";
pub const GRID_SEARCH_INPUT_ID: &str = "grid_search_input";
pub const FOLDER_SEARCH_INPUT_ID: &str = "folder_search_input";
pub const GOTO_LINE_INPUT_ID: &str = "txt_goto_line_input";

pub struct SearchBarProps<'a, Message> {
    pub input_id: Id,
    pub query: &'a str,
    pub placeholder: &'a str,
    pub match_status: Option<&'a str>,
    pub on_query_change: Box<dyn Fn(String) -> Message + 'a>,
    pub on_next: Option<Message>,
    pub on_prev: Option<Message>,
    pub on_close: Message,
}

pub struct GotoLineBarProps<'a, Message> {
    pub input_id: Id,
    pub query: &'a str,
    pub total_lines: usize,
    pub on_query_change: Box<dyn Fn(String) -> Message + 'a>,
    pub on_submit: Message,
    pub on_close: Message,
}

pub fn search_bar<'a, Message: Clone + 'static>(
    props: SearchBarProps<'a, Message>,
) -> Element<'a, Message> {
    let mut query_input = text_input(props.placeholder, props.query)
        .id(props.input_id)
        .on_input(props.on_query_change)
        .style(default_text_input)
        .width(Length::Fill);

    if let Some(next_msg) = props.on_next.clone() {
        query_input = query_input.on_submit(next_msg);
    }

    let mut elements: Vec<Element<'a, Message>> = vec![query_input.into()];

    if let Some(next_msg) = props.on_next {
        elements.push(build_action_button(LABEL_NEXT, next_msg));
    }

    if let Some(prev_msg) = props.on_prev {
        elements.push(build_action_button(LABEL_PREV, prev_msg));
    }

    if let Some(info_text) = props.match_status {
        elements.push(text(info_text).size(INFO_TEXT_SIZE).into());
    }

    elements.push(build_action_button(LABEL_CLOSE, props.on_close));

    container(
        row(elements)
            .spacing(DEFAULT_SPACING)
            .padding(DEFAULT_PADDING),
    )
    .width(Length::Fill)
    .into()
}

pub fn goto_line_bar<'a, Message: Clone + 'static>(
    props: GotoLineBarProps<'a, Message>,
) -> Element<'a, Message> {
    let placeholder = format!("Go to line (1–{})...", props.total_lines);

    let line_input: Element<'a, Message> = text_input(&placeholder, props.query)
        .id(props.input_id)
        .on_input(props.on_query_change)
        .on_submit(props.on_submit.clone())
        .style(default_text_input)
        .width(Length::Fill)
        .into();

    let go_button = build_action_button("Go", props.on_submit);
    let close_button = build_action_button(LABEL_CLOSE, props.on_close);

    container(
        row([line_input, go_button, close_button])
            .spacing(DEFAULT_SPACING)
            .padding(DEFAULT_PADDING),
    )
    .width(Length::Fill)
    .into()
}

fn build_action_button<'a, Message: Clone + 'static>(
    label: &'static str,
    on_press: Message,
) -> Element<'a, Message> {
    button(text(label))
        .on_press(on_press)
        .style(default_button)
        .into()
}
