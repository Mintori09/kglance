use kglance_markdown::parser::Block;

#[derive(Debug, Clone)]
pub struct EpubChapterInfo {
    pub title: String,
    pub level: u8,
    pub anchor: Option<String>,
    pub file_href: String,
    pub blocks: Vec<Block>,
}
