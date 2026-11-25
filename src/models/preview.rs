//! Preview payload produced by the file-system service.

pub enum PreviewData {
    Text(String),
    /// Binary files such as zip/Office/installer packages: only the metadata
    /// card is shown (same behaviour as folders and .zip).
    Binary,
    Error(String),
}
