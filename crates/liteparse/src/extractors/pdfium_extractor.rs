use crate::error::LiteParseError;
use crate::extractors::DocumentExtractor;
use crate::types::ExtractionResult;
use pdfium::Library;
use std::sync::Arc;

pub struct PdfiumExtractor;

impl PdfiumExtractor {
    pub fn new() -> Arc<Self> {
        Arc::new(Self)
    }
}

impl DocumentExtractor for PdfiumExtractor {
    fn name(&self) -> &str {
        "pdfium"
    }

    fn supported_mime_types(&self) -> &[&str] {
        &["application/pdf"]
    }

    fn priority(&self) -> i32 {
        100
    }

    fn extract(&self, content: &[u8], mime_type: &str) -> Result<ExtractionResult, LiteParseError> {
        let lib = Library::init();
        let document = lib
            .load_document_from_bytes(content, None)
            .map_err(|e| LiteParseError::ExtractorFailed("pdfium".into(), e.to_string()))?;

        let m = document.metadata();
        let metadata = crate::types::DocumentMetadata {
            title: m.title,
            author: m.author,
            subject: m.subject,
            keywords: m.keywords,
            creator: m.creator,
            producer: m.producer,
            creation_date: m.creation_date,
            mod_date: m.mod_date,
        };

        let mut texts = Vec::new();
        let page_count = document.page_count();
        for i in 0..page_count {
            let page = document
                .page(i)
                .map_err(|e| LiteParseError::ExtractorFailed("pdfium".into(), e.to_string()))?;
            let text_page = page
                .text()
                .map_err(|e| LiteParseError::ExtractorFailed("pdfium".into(), e.to_string()))?;
            let count = text_page.char_count();
            let text = text_page.get_text(0, count);
            texts.push(text);
        }
        let text = texts.join("\n\n");

        Ok(ExtractionResult {
            text,
            mime_type: mime_type.to_string(),
            source_extractor: "pdfium".into(),
            metadata: Some(metadata),
            tables: vec![],
        })
    }
}
