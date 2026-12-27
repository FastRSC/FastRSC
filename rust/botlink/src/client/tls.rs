//! TLS for the website and the links: rustls on the platform's trust (the system's roots, or `SSL_CERT_FILE` where the
//! system has no store of its own).

use std::sync::{Arc, OnceLock};

#[allow(deprecated)]
fn provider() -> Arc<rustls::crypto::CryptoProvider> {
    Arc::new(rustls::crypto::ring::default_provider())
}

fn config(alpn: &[&[u8]]) -> Arc<rustls::ClientConfig> {
    use rustls_platform_verifier::BuilderVerifierExt;
    let mut c = rustls::ClientConfig::builder_with_provider(provider())
        .with_safe_default_protocol_versions()
        .expect("TLS versions")
        .with_platform_verifier()
        .expect("the platform's certificate verifier")
        .with_no_client_auth();
    c.alpn_protocols = alpn.iter().map(|p| p.to_vec()).collect();
    Arc::new(c)
}

/// HTTP/1.1 over TLS: the website, a WebSocket's opening.
pub fn http() -> Arc<rustls::ClientConfig> {
    static C: OnceLock<Arc<rustls::ClientConfig>> = OnceLock::new();
    C.get_or_init(|| config(&[b"http/1.1"])).clone()
}

/// A `tls://` link: no ALPN.
pub fn raw() -> Arc<rustls::ClientConfig> {
    static C: OnceLock<Arc<rustls::ClientConfig>> = OnceLock::new();
    C.get_or_init(|| config(&[])).clone()
}

pub fn server_name(host: &str) -> Result<rustls::pki_types::ServerName<'static>, String> {
    let h = host.trim_start_matches('[').trim_end_matches(']');
    rustls::pki_types::ServerName::try_from(h.to_string()).map_err(|e| format!("{}: {}", host, e))
}
