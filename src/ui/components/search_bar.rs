use iced::Element;
use iced::widget::Id;
pub use kglance_ui::search_bar::{
    FOLDER_SEARCH_INPUT_ID, GOTO_LINE_INPUT_ID, GRID_SEARCH_INPUT_ID, GotoLineBarProps,
    JSON_SEARCH_INPUT_ID, MD_SEARCH_INPUT_ID, SS_SEARCH_INPUT_ID, SearchBarProps,
    TXT_SEARCH_INPUT_ID,
};

use crate::app::Message;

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
            Self::Pdf => crate::features::pdf::SEARCH_INPUT_ID,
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
                Box::new(|q| crate::app::messages::TextMsg::SearchQueryChanged(q).into()),
                Some(crate::app::messages::TextMsg::SearchNext.into()),
                Some(crate::app::messages::TextMsg::SearchPrev.into()),
                crate::app::messages::TextMsg::SearchClosed.into(),
            ),
            Self::Markdown => (
                Box::new(|q| crate::app::messages::MarkdownMsg::SearchQueryChanged(q).into()),
                Some(crate::app::messages::MarkdownMsg::SearchNext.into()),
                Some(crate::app::messages::MarkdownMsg::SearchPrev.into()),
                crate::app::messages::MarkdownMsg::SearchClosed.into(),
            ),
            Self::Json => (
                Box::new(|q| crate::app::messages::JsonMsg::SearchQueryChanged(q).into()),
                Some(crate::app::messages::JsonMsg::SearchNext.into()),
                Some(crate::app::messages::JsonMsg::SearchPrev.into()),
                crate::app::messages::JsonMsg::SearchClosed.into(),
            ),
            Self::Spreadsheet => (
                Box::new(|q| crate::app::messages::SpreadsheetMsg::SearchQueryChanged(q).into()),
                Some(crate::app::messages::SpreadsheetMsg::SearchNext.into()),
                Some(crate::app::messages::SpreadsheetMsg::SearchPrev.into()),
                crate::app::messages::SpreadsheetMsg::SearchClosed.into(),
            ),
            Self::Grid => (
                Box::new(|q| crate::app::messages::GridMsg::SearchQueryChanged(q).into()),
                None,
                None,
                crate::app::messages::GridMsg::SearchClosed.into(),
            ),
            Self::Folder => (
                Box::new(|q| crate::app::messages::FolderMsg::SearchQueryChanged(q).into()),
                None,
                None,
                crate::app::messages::FolderMsg::SearchClosed.into(),
            ),
            Self::Pdf => (
                Box::new(|q| crate::app::messages::PdfMsg::SearchQueryChanged(q).into()),
                Some(crate::app::messages::PdfMsg::SearchNext.into()),
                Some(crate::app::messages::PdfMsg::SearchPrev.into()),
                crate::app::messages::PdfMsg::SearchClose.into(),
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
    kglance_ui::search_bar::search_bar(kind.to_props(query, info))
}

pub fn goto_line_bar<'a>(query: &'a str, total_lines: usize) -> Element<'a, Message> {
    kglance_ui::search_bar::goto_line_bar(GotoLineBarProps {
        input_id: Id::from(GOTO_LINE_INPUT_ID),
        query,
        total_lines,
        on_query_change: Box::new(|q| {
            crate::app::messages::TextMsg::GotoLineQueryChanged(q).into()
        }),
        on_submit: crate::app::messages::TextMsg::GotoLineSubmitted.into(),
        on_close: crate::app::messages::TextMsg::GotoLineClosed.into(),
    })
}
