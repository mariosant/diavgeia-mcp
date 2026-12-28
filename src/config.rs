use std::net::IpAddr;
use std::time::Duration;

use url::Url;

/// Default production base URL. Every read endpoint is reachable below it.
pub const DEFAULT_BASE_URL: &str = "https://diavgeia.gov.gr/luminapi/opendata";

/// Resolved runtime configuration.
#[derive(Debug, Clone)]
pub struct Config {
    pub base_url: Url,
    pub timeout: Duration,
    pub max_retries: u32,
    /// Minimum spacing between outgoing requests (0 disables pacing).
    pub min_interval: Duration,
    pub user_agent: String,
    pub http: bool,
    pub host: IpAddr,
    pub port: u16,
    pub allowed_hosts: Vec<String>,
    /// Per-client-IP requests per minute in HTTP mode (0 disables the limit).
    pub rate_limit_per_minute: u32,
    /// Token-bucket burst size for the per-IP rate limit.
    pub rate_burst: u32,
    /// Maximum concurrent HTTP requests (0 disables the cap).
    pub max_concurrent: usize,
    /// Prefetch reference data caches in the background at startup.
    pub warm_cache: bool,
}

/// Canonicalize the user supplied base URL.
///
/// Trailing slashes are removed so resource paths can be pushed as relative
/// segments while keeping any path prefix (for example `/luminapi/opendata`).
pub fn parse_base_url(input: &str) -> Result<Url, String> {
    let trimmed = input.trim().trim_end_matches('/');
    let url = Url::parse(trimmed).map_err(|e| format!("invalid base URL '{input}': {e}"))?;
    if !matches!(url.scheme(), "http" | "https") {
        return Err(format!(
            "invalid base URL '{input}': scheme must be http or https"
        ));
    }
    if url.host_str().is_none() {
        return Err(format!("invalid base URL '{input}': missing host"));
    }
    if url.query().is_some() || url.fragment().is_some() {
        return Err(format!(
            "invalid base URL '{input}': query strings and fragments are not allowed"
        ));
    }
    Ok(url)
}
