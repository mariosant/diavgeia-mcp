use std::net::IpAddr;

use clap::Parser;

use crate::config::DEFAULT_BASE_URL;

/// MCP server for the Greek Diavgeia open-data API.
#[derive(Debug, Clone, Parser)]
#[command(name = "diavgeia-mcp", version, about, long_about = None)]
pub struct Cli {
    /// Base URL of the Diavgeia OpenData API.
    ///
    /// Point this at the pilot system, a proxy, or a local mock to redirect
    /// every request. Paths are appended relative to this URL.
    #[arg(long, env = "DIAVGEIA_BASE_URL", default_value = DEFAULT_BASE_URL)]
    pub base_url: String,

    /// Per-request timeout in seconds. The organizations list can take
    /// 20-25 seconds on a cold cache, so the default leaves headroom.
    #[arg(long, env = "DIAVGEIA_TIMEOUT_SECS", default_value_t = 60)]
    pub timeout_secs: u64,

    /// Number of retries on transient failures (429, 5xx, timeouts).
    #[arg(long, env = "DIAVGEIA_MAX_RETRIES", default_value_t = 2)]
    pub max_retries: u32,

    /// Minimum spacing between requests in milliseconds. Set to 0 to disable.
    #[arg(long, env = "DIAVGEIA_MIN_INTERVAL_MS", default_value_t = 250)]
    pub min_interval_ms: u64,

    /// User-Agent header sent with every request.
    #[arg(
        long,
        env = "DIAVGEIA_USER_AGENT",
        default_value = concat!("diavgeia-mcp/", env!("CARGO_PKG_VERSION"))
    )]
    pub user_agent: String,

    /// Serve MCP over Streamable HTTP instead of stdio.
    #[arg(long)]
    pub http: bool,

    /// Address to bind in HTTP mode.
    #[arg(long, default_value = "127.0.0.1")]
    pub host: IpAddr,

    /// Port to bind in HTTP mode.
    #[arg(long, default_value_t = 8080)]
    pub port: u16,

    /// Extra hostnames allowed in the Host header in HTTP mode.
    #[arg(long = "allowed-host", value_delimiter = ',')]
    pub allowed_hosts: Vec<String>,

    /// Per-client-IP rate limit in HTTP mode, in requests per minute (0 disables).
    #[arg(long, env = "DIAVGEIA_RATE_LIMIT_PER_MINUTE", default_value_t = 0)]
    pub rate_limit_per_minute: u32,

    /// Token-bucket burst size for the per-IP rate limit.
    #[arg(long, env = "DIAVGEIA_RATE_BURST", default_value_t = 30)]
    pub rate_burst: u32,

    /// Maximum concurrent HTTP requests (0 disables the cap).
    #[arg(long, env = "DIAVGEIA_MAX_CONCURRENT", default_value_t = 0)]
    pub max_concurrent: usize,

    /// Prefetch reference data (organizations, types, terms, dictionaries) in
    /// the background at startup.
    #[arg(long, env = "DIAVGEIA_WARM_CACHE")]
    pub warm_cache: bool,

    /// Log verbosity (error, warn, info, debug, trace). Logs go to stderr.
    #[arg(long, env = "DIAVGEIA_LOG_LEVEL", default_value = "warn")]
    pub log_level: String,
}
