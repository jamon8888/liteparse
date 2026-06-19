use crate::error::LiteParseError;
use crate::types::ExtractionResult;
use infer;
use std::collections::{BTreeMap, HashMap};
use std::sync::{Arc, OnceLock};

mod pdfium_extractor;
pub use pdfium_extractor::PdfiumExtractor;

#[cfg(feature = "extractous-native")]
mod extractous_extractor;
#[cfg(feature = "extractous-native")]
pub use extractous_extractor::ExtractousExtractor;

/// Trait that all document extractors must implement.
/// Follows the same pattern as the existing OcrEngine trait.
pub trait DocumentExtractor: Send + Sync {
    /// Human-readable name for logging.
    fn name(&self) -> &str;

    /// MIME types this extractor can handle.
    /// Used for registry routing. Each extractor declares what it handles.
    fn supported_mime_types(&self) -> &[&str];

    /// Priority when multiple extractors support the same MIME type.
    /// Higher = preferred. PDFium=100 for application/pdf, extractous=10.
    fn priority(&self) -> i32 {
        0
    }

    /// Extract text and metadata from document bytes.
    fn extract(&self, content: &[u8], mime_type: &str) -> Result<ExtractionResult, LiteParseError>;
}

/// Detect MIME type from content bytes and optional file extension.
pub fn detect_mime_type(content: &[u8], extension: Option<&str>) -> Option<String> {
    if let Some(kind) = infer::get(content) {
        return Some(kind.mime_type().to_string());
    }
    extension.and_then(|ext| ext_to_mime_map().get(ext).map(|s| s.to_string()))
}

fn ext_to_mime_map() -> &'static HashMap<&'static str, &'static str> {
    static MAP: OnceLock<HashMap<&'static str, &'static str>> = OnceLock::new();
    MAP.get_or_init(|| {
        let mut m = HashMap::new();
        m.insert(
            "docx",
            "application/vnd.openxmlformats-officedocument.wordprocessingml.document",
        );
        m.insert(
            "pptx",
            "application/vnd.openxmlformats-officedocument.presentationml.presentation",
        );
        m.insert(
            "xlsx",
            "application/vnd.openxmlformats-officedocument.spreadsheetml.sheet",
        );
        m.insert("doc", "application/msword");
        m.insert("ppt", "application/vnd.ms-powerpoint");
        m.insert("xls", "application/vnd.ms-excel");
        m.insert("odt", "application/vnd.oasis.opendocument.text");
        m.insert("odp", "application/vnd.oasis.opendocument.presentation");
        m.insert("ods", "application/vnd.oasis.opendocument.spreadsheet");
        m.insert("rtf", "application/rtf");
        m.insert("eml", "message/rfc822");
        m.insert("msg", "application/vnd.ms-outlook");
        m
    })
}

/// MIME-routed extractor registry. Maps MIME types to priority-ordered
/// extractor candidates. Modeled after Kreuzberg's plugin registry.
pub struct ExtractorRegistry {
    /// MIME type → BTreeMap<priority, extractor> (sorted ascending, highest priority last)
    by_mime: HashMap<String, BTreeMap<i32, Arc<dyn DocumentExtractor>>>,
}

impl ExtractorRegistry {
    pub fn new() -> Self {
        Self {
            by_mime: HashMap::new(),
        }
    }

    /// Register an extractor. Its supported MIME types are added to the routing table.
    pub fn register(&mut self, extractor: Arc<dyn DocumentExtractor>) {
        let priority = extractor.priority();
        for mime in extractor.supported_mime_types() {
            self.by_mime
                .entry(mime.to_string())
                .or_default()
                .insert(priority, Arc::clone(&extractor));
        }
    }

    /// Resolve extractors for a MIME type, ordered by priority (highest first).
    pub fn resolve(&self, mime_type: &str) -> Vec<Arc<dyn DocumentExtractor>> {
        self.by_mime
            .get(mime_type)
            .map(|tree| tree.values().rev().cloned().collect())
            .unwrap_or_default()
    }

    /// Check if any extractor is registered for this MIME type.
    pub fn supports(&self, mime_type: &str) -> bool {
        self.by_mime.contains_key(mime_type)
    }
}

/// Build the default extractor registry with all available extractors.
pub fn build_default_registry() -> ExtractorRegistry {
    let mut registry = ExtractorRegistry::new();
    registry.register(PdfiumExtractor::new());
    #[cfg(feature = "extractous-native")]
    {
        registry.register(crate::extractors::ExtractousExtractor::into_arc());
    }
    registry
}

/// Detect MIME type from bytes and extract using the registry.
pub fn extract_with_registry(
    registry: &ExtractorRegistry,
    content: &[u8],
    extension: Option<&str>,
) -> Result<ExtractionResult, LiteParseError> {
    let mime = detect_mime_type(content, extension).ok_or_else(|| {
        LiteParseError::UnsupportedMime(extension.unwrap_or("unknown").to_string())
    })?;

    let candidates = registry.resolve(&mime);
    if candidates.is_empty() {
        return Err(LiteParseError::UnsupportedMime(mime));
    }

    let mut last_err = None;
    for extractor in &candidates {
        match extractor.extract(content, &mime) {
            Ok(result) => return Ok(result),
            Err(e) => {
                eprintln!("[liteparse] extractor '{}' failed: {}", extractor.name(), e);
                last_err = Some(e);
            }
        }
    }

    Err(last_err.unwrap_or_else(|| LiteParseError::UnsupportedMime(mime)))
}

#[cfg(test)]
mod tests {
    use super::*;

    struct MockExtractor {
        name: &'static str,
        mimes: Vec<&'static str>,
        prio: i32,
    }
    impl DocumentExtractor for MockExtractor {
        fn name(&self) -> &str {
            self.name
        }
        fn supported_mime_types(&self) -> &[&str] {
            &self.mimes
        }
        fn priority(&self) -> i32 {
            self.prio
        }
        fn extract(&self, _: &[u8], _: &str) -> Result<ExtractionResult, LiteParseError> {
            Ok(ExtractionResult {
                source_extractor: self.name.into(),
                ..Default::default()
            })
        }
    }

    #[test]
    fn registry_routes_by_mime() {
        let mut reg = ExtractorRegistry::new();
        reg.register(Arc::new(MockExtractor {
            name: "a",
            mimes: vec!["application/pdf"],
            prio: 100,
        }));
        reg.register(Arc::new(MockExtractor {
            name: "b",
            mimes: vec!["application/pdf"],
            prio: 10,
        }));
        let candidates = reg.resolve("application/pdf");
        assert_eq!(candidates.len(), 2);
        assert_eq!(candidates[0].name(), "a"); // highest priority first
        assert_eq!(candidates[1].name(), "b");
    }

    #[test]
    fn registry_unknown_mime_returns_empty() {
        let reg = ExtractorRegistry::new();
        assert!(reg.resolve("application/unknown").is_empty());
    }
}
