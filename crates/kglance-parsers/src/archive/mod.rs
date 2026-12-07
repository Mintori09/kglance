pub mod seven_zip;
pub mod tar;
pub mod types;
pub mod zip;

pub const MAX_EXTRACT_BYTES: u64 = 100 * 1024 * 1024; // 100 MB
