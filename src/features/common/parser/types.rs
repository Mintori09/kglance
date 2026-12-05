use crate::features::{
    archive::types::ArchiveEntry,
    folder::types::DirEntry,
    image::types::{ImageFormat, ImageMetadata, ImageRef},
    json::parser::types::JsonNode,
    markdown::parser::Block,
    office::types::SheetData,
    pdf::{
        parser::PdfTocEntry,
        types::{PageData, PageDimensions},
    },
};

pub type ParsedEpubChapter = (String, u8, Option<String>, String, Vec<Block>);

#[derive(Debug)]
pub enum ParsedContent {
    Text {
        content: String,
        language: String,
        line_count: usize,
    },
    Image {
        data: Vec<u8>,
        width: u32,
        height: u32,
        format: ImageFormat,
        exif: Option<Box<ImageMetadata>>,
    },
    Pdf {
        page_count: u32,
        first_page: PageData,
        outline: Vec<PdfTocEntry>,
        page_dimensions: Vec<PageDimensions>,
        first_page_text: Option<crate::features::pdf::PdfPageText>,
    },
    Typst {
        source: String,
        page_count: u32,
        first_page: PageData,
        error: Option<String>,
        outline: Vec<PdfTocEntry>,
        page_dimensions: Vec<PageDimensions>,
        first_page_text: Option<crate::features::pdf::PdfPageText>,
    },
    Archive {
        entries: Vec<ArchiveEntry>,
        total_files: usize,
    },
    Folder {
        entries: Vec<DirEntry>,
        distribution: crate::features::folder::distribution::FolderDistribution,
    },
    Markdown {
        content: String,
        images: Vec<ImageRef>,
        blocks: Vec<Block>,
    },
    Video {
        path: String,
        duration: f64,
        thumbnail: Vec<u8>,
        width: u32,
        height: u32,
    },
    Audio {
        path: String,
        title: String,
        artist: String,
        album: String,
        duration_secs: u64,
        metadata: String,
        cover_art: Option<Vec<u8>>,
        waveform: Vec<u8>,
        waveform_width: u32,
        waveform_height: u32,
    },
    Json {
        content: String,
        pretty: String,
        nodes: Vec<JsonNode>,
        has_parse_error: bool,
    },
    Epub {
        title: String,
        author: String,
        chapters: Vec<ParsedEpubChapter>,
        images: std::collections::HashMap<String, Vec<u8>>,
    },
    Spreadsheet {
        sheets: Vec<SheetData>,
    },
    Font {
        name: String,
        family: String,
        post_script_name: Option<String>,
        weight: u16,
        is_italic: bool,
        metadata: String,
        sample: Vec<u8>,
        sample_width: u32,
        sample_height: u32,
        data: Vec<u8>,
    },
    Model3d(crate::features::model3d::types::Model3dMesh),
    Notebook(crate::features::notebook::types::NotebookData),
    Comic {
        metadata: crate::features::comic::ComicMetadata,
        pages: Vec<crate::features::comic::ComicPageInfo>,
        first_page_data: Vec<u8>,
        first_page_name: String,
    },
    Unsupported(UnsupportedFileInfo),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct UnsupportedFileInfo {
    pub file_name: String,
    pub file_size: u64,
    pub file_type: String,
    pub modified: Option<std::time::SystemTime>,
    pub location: String,
    pub is_binary: bool,
}
