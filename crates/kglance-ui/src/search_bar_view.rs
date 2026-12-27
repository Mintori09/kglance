pub use crate::search_bar::{
    FOLDER_SEARCH_INPUT_ID, GOTO_LINE_INPUT_ID, GRID_SEARCH_INPUT_ID, GotoLineBarProps,
    JSON_SEARCH_INPUT_ID, MD_SEARCH_INPUT_ID, SS_SEARCH_INPUT_ID, SearchBarProps,
    TXT_SEARCH_INPUT_ID,
};
use iced::Element;
use iced::widget::Id;
use kglance_messages::Message;

const PDF_SEARCH_INPUT_ID: &str = "pdf_search_input";

pub enum SearchKind {
    Text,
    Markdown,
    Json,
    Spreadsheet,
    Grid,
    Folder,
    Pdf,
}

impl SearchKind {
    fn placeholder(&self) -> &'static str {
        match self {
            Self::Text => "Search...",
            Self::Markdown => "Search markdown...",
            Self::Json => "Search key or value...",
            Self::Spreadsheet => "Search spreadsheet...",
            Self::Grid => "Search files...",
            Self::Folder => "Search files and folders...",
            Self::Pdf => "Search PDF...",
        }
    }

    fn input_id(&self) -> &'static str {
        match self {
            Self::Text => TXT_SEARCH_INPUT_ID,
            Self::Markdown => MD_SEARCH_INPUT_ID,
            Self::Json => JSON_SEARCH_INPUT_ID,
            Self::Spreadsheet => SS_SEARCH_INPUT_ID,
            Self::Grid => GRID_SEARCH_INPUT_ID,
            Self::Folder => FOLDER_SEARCH_INPUT_ID,
            Self::Pdf => PDF_SEARCH_INPUT_ID,
        }
    }

    fn to_props<'a>(
        &self,
        query: &'a str,
        match_status: Option<&'a str>,
    ) -> SearchBarProps<'a, Message> {
        type SearchCallbacks<'a> = (
            Box<dyn Fn(String) -> Message + 'a>,
            Option<Message>,
            Option<Message>,
            Message,
        );
        let (on_query_change, on_next, on_prev, on_close): SearchCallbacks<'a> = match self {
            Self::Text => (
                Box::new(|q| kglance_messages::TextMsg::SearchQueryChanged(q).into()),
                Some(kglance_messages::TextMsg::SearchNext.into()),
                Some(kglance_messages::TextMsg::SearchPrev.into()),
                kglance_messages::TextMsg::SearchClosed.into(),
            ),
            Self::Markdown => (
                Box::new(|q| kglance_messages::MarkdownMsg::SearchQueryChanged(q).into()),
                Some(kglance_messages::MarkdownMsg::SearchNext.into()),
                Some(kglance_messages::MarkdownMsg::SearchPrev.into()),
                kglance_messages::MarkdownMsg::SearchClosed.into(),
            ),
            Self::Json => (
                Box::new(|q| kglance_messages::JsonMsg::SearchQueryChanged(q).into()),
                Some(kglance_messages::JsonMsg::SearchNext.into()),
                Some(kglance_messages::JsonMsg::SearchPrev.into()),
                kglance_messages::JsonMsg::SearchClosed.into(),
            ),
            Self::Spreadsheet => (
                Box::new(|q| kglance_messages::SpreadsheetMsg::SearchQueryChanged(q).into()),
                Some(kglance_messages::SpreadsheetMsg::SearchNext.into()),
                Some(kglance_messages::SpreadsheetMsg::SearchPrev.into()),
                kglance_messages::SpreadsheetMsg::SearchClosed.into(),
            ),
            Self::Grid => (
                Box::new(|q| kglance_messages::GridMsg::SearchQueryChanged(q).into()),
                None,
                None,
                kglance_messages::GridMsg::SearchClosed.into(),
            ),
            Self::Folder => (
                Box::new(|q| kglance_messages::FolderMsg::SearchQueryChanged(q).into()),
                None,
                None,
                kglance_messages::FolderMsg::SearchClosed.into(),
            ),
            Self::Pdf => (
                Box::new(|q| kglance_messages::PdfMsg::SearchQueryChanged(q).into()),
                Some(kglance_messages::PdfMsg::SearchNext.into()),
                Some(kglance_messages::PdfMsg::SearchPrev.into()),
                kglance_messages::PdfMsg::SearchClose.into(),
            ),
        };

        SearchBarProps {
            input_id: Id::from(self.input_id()),
            query,
            placeholder: self.placeholder(),
            match_status,
            on_query_change,
            on_next,
            on_prev,
            on_close,
        }
    }
}

pub fn search_bar<'a>(
    kind: SearchKind,
    query: &'a str,
    info: Option<&'a str>,
) -> Element<'a, Message> {
    crate::search_bar::search_bar(kind.to_props(query, info))
}

pub fn goto_line_bar<'a>(query: &'a str, total_lines: usize) -> Element<'a, Message> {
    crate::search_bar::goto_line_bar(GotoLineBarProps {
        input_id: Id::from(GOTO_LINE_INPUT_ID),
        query,
        total_lines,
        on_query_change: Box::new(|q| kglance_messages::TextMsg::GotoLineQueryChanged(q).into()),
        on_submit: kglance_messages::TextMsg::GotoLineSubmitted.into(),
        on_close: kglance_messages::TextMsg::GotoLineClosed.into(),
    })
}
