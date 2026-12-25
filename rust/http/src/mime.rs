//! A file's media type as `ResourceHttpRequestHandler.getMediaType` finds it (ResourceHttpRequestHandler.java:648):
//! the servlet context's mapping of its extension first, Spring Boot's table (`MimeMappings.DEFAULT`, its
//! `mime-mappings.properties`, which TomcatServletWebServerFactory.java:345 gives the context) and the website's own
//! additions (`SiteIcons`' `webmanifest`); where that has none or says `application/octet-stream`, Spring's
//! `MediaTypeFactory` table (`mime.types`), its first type for the extension (MediaTypeFactory.java:68).

use std::collections::HashMap;
use std::sync::OnceLock;

static BOOT: &str = include_str!("mime-mappings.properties");
static SPRING: &str = include_str!("mime.types");

/// The servlet context's mappings: extension, lower-cased, to type.
fn context() -> &'static HashMap<String, String> {
    static TABLE: OnceLock<HashMap<String, String>> = OnceLock::new();
    TABLE.get_or_init(|| {
        let mut m = HashMap::new();
        for line in BOOT.lines() {
            let line = line.trim();
            if line.is_empty() || line.starts_with('#') {
                continue;
            }
            if let Some((ext, kind)) = line.split_once('=') {
                m.insert(ext.trim().to_ascii_lowercase(), kind.trim().to_string());
            }
        }
        m
    })
}

/// `MediaTypeFactory`'s table: extension, lower-cased, to its types in the file's order.
fn spring() -> &'static HashMap<String, Vec<String>> {
    static TABLE: OnceLock<HashMap<String, Vec<String>>> = OnceLock::new();
    TABLE.get_or_init(|| {
        let mut m: HashMap<String, Vec<String>> = HashMap::new();
        for line in SPRING.lines() {
            if line.is_empty() || line.starts_with('#') {
                continue;
            }
            let mut tokens = line.split([' ', '\t', '\n', '\x0b', '\x0c', '\r']).filter(|t| !t.is_empty());
            let Some(kind) = tokens.next() else { continue };
            for ext in tokens {
                m.entry(ext.to_ascii_lowercase()).or_default().push(kind.to_string());
            }
        }
        m
    })
}

/// The extension of a file name as `StringUtils.getFilenameExtension` takes it: after the last `.`, none when a `/`
/// follows it.
pub fn extension(filename: &str) -> Option<&str> {
    let dot = filename.rfind('.')?;
    if filename[dot..].contains('/') {
        return None;
    }
    Some(&filename[dot + 1..])
}

/// The media type a resource of `filename` is served as, `extra` the context's added mappings; none where neither
/// table knows its extension.
pub fn media_type(filename: &str, extra: &[(String, String)]) -> Option<String> {
    let context_type = extension_for_context(filename).and_then(|ext| {
        let ext = ext.to_ascii_lowercase();
        extra
            .iter()
            .rev()
            .find(|(e, _)| e.eq_ignore_ascii_case(&ext))
            .map(|(_, t)| t.clone())
            .or_else(|| context().get(&ext).cloned())
    });
    let context_type = context_type.filter(|t| !t.trim().is_empty());
    if context_type.as_deref().is_some_and(|t| !t.eq_ignore_ascii_case("application/octet-stream")) {
        return context_type;
    }
    let from_spring = extension(filename)
        .and_then(|ext| spring().get(&ext.to_ascii_lowercase()))
        .and_then(|types| types.first().cloned());
    from_spring.or(context_type)
}

/// The extension `ApplicationContext.getMimeType` reads: after the last `.` of the name (ApplicationContext.java's
/// `getMimeType`), none for a name without one.
fn extension_for_context(filename: &str) -> Option<&str> {
    let dot = filename.rfind('.')?;
    Some(&filename[dot + 1..])
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn common_types() {
        assert_eq!(media_type("a.js", &[]).as_deref(), Some("text/javascript"));
        assert_eq!(media_type("a.CSS", &[]).as_deref(), Some("text/css"));
        assert_eq!(media_type("a.wasm", &[]).as_deref(), Some("application/wasm"));
        assert_eq!(media_type("LICENSE", &[]), None);
        let extra = [("webmanifest".to_string(), "application/manifest+json".to_string())];
        assert_eq!(media_type("manifest.webmanifest", &extra).as_deref(), Some("application/manifest+json"));
    }
}
