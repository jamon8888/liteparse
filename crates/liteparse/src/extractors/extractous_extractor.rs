use crate::error::LiteParseError;
use crate::extractors::DocumentExtractor;
use crate::types::{DocumentMetadata, ExtractionResult};
use std::sync::Arc;

pub struct ExtractousExtractor;

impl ExtractousExtractor {
    pub fn new() -> Arc<Self> {
        Arc::new(Self)
    }
}

impl DocumentExtractor for ExtractousExtractor {
    fn name(&self) -> &str {
        "extractous"
    }

    fn supported_mime_types(&self) -> &[&str] {
        &[
            "application/vnd.openxmlformats-officedocument.wordprocessingml.document",
            "application/vnd.openxmlformats-officedocument.presentationml.presentation",
            "application/vnd.openxmlformats-officedocument.spreadsheetml.sheet",
            "application/msword",
            "application/vnd.ms-powerpoint",
            "application/vnd.ms-excel",
            "application/vnd.oasis.opendocument.text",
            "application/vnd.oasis.opendocument.presentation",
            "application/vnd.oasis.opendocument.spreadsheet",
            "application/rtf",
            "message/rfc822",
            "application/vnd.ms-outlook",
        ]
    }

    fn priority(&self) -> i32 {
        10
    }

    fn extract(&self, content: &[u8], mime_type: &str) -> Result<ExtractionResult, LiteParseError> {
        let extractor = extractous::Extractor::new().set_extract_string_max_length(i32::MAX);
        let (text, metadata_map) = extractor
            .extract_bytes_to_string(content)
            .map_err(|e| LiteParseError::ExtractorFailed("extractous".into(), e.to_string()))?;

        let metadata = convert_metadata(metadata_map);

        Ok(ExtractionResult {
            text,
            mime_type: mime_type.to_string(),
            source_extractor: "extractous".into(),
            metadata: Some(metadata),
            tables: vec![],
        })
    }
}

fn convert_metadata(map: extractous::Metadata) -> DocumentMetadata {
    let get = |key: &str| -> Option<String> { map.get(key).and_then(|v| v.first().cloned()) };
    DocumentMetadata {
        title: get("title"),
        author: get("author"),
        subject: get("subject"),
        keywords: get("keywords"),
        creator: get("creator"),
        producer: get("producer"),
        creation_date: get("Creation-Date"),
        mod_date: get("Modification-Date"),
    }
}
