use std::collections::HashMap;

use kglance_feature_common::parser::epub_css as css;
use kglance_markdown::parser::Block;

use crate::types::EpubChapterInfo;

#[derive(Debug)]
pub enum EpubParseError {
    ParseFailed(String),
}

impl std::fmt::Display for EpubParseError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::ParseFailed(msg) => write!(f, "parse failed: {msg}"),
        }
    }
}

impl std::error::Error for EpubParseError {}

pub type ParsedEpubChapter = (String, u8, Option<String>, String, Vec<Block>);

#[derive(Debug)]
pub struct ParsedEpub {
    pub title: String,
    pub author: String,
    pub chapters: Vec<ParsedEpubChapter>,
    pub images: HashMap<String, Vec<u8>>,
}

pub type LoadedChapterContent = (
    Vec<Block>,
    HashMap<String, Vec<u8>>,
    HashMap<usize, css::BlockStyle>,
);

pub type LoadedAllChaptersContent = (
    Vec<EpubChapterInfo>,
    HashMap<String, Vec<u8>>,
    HashMap<usize, css::BlockStyle>,
);
