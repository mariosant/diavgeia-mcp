mod cache;
mod cli;
mod client;
mod config;
mod error;
mod http;
mod models;
mod schema;
mod server;
mod tools;
mod util;

use std::sync::Arc;
use std::time::Duration;

use clap::Parser;
use rmcp::ServiceExt;
use rmcp::transport::stdio;
use tracing_subscriber::EnvFilter;

use crate::cli::Cli;
use crate::client::DiavgeiaClient;
use crate::config::{Config, parse_base_url};
use crate::server::DiavgeiaServer;

#[tokio::main]
async fn main() -> anyhow::Result<()> {
    let cli = Cli::parse();
    init_tracing(&cli.log_level);
    let config = resolve_config(&cli)?;

    tracing::info!(
        base_url = %config.base_url,
        transport = if config.http { "http" } else { "stdio" },
        tools = DiavgeiaServer::tool_names().len(),
        "starting diavgeia-mcp"
    );

    let client = Arc::new(DiavgeiaClient::new(&config)?);
    let server = DiavgeiaServer::new(client);

    if config.warm_cache {
        let warmer = server.clone();
        tokio::spawn(async move {
            if let Err(error) = warmer.warm_caches().await {
                tracing::warn!(%error, "cache warm-up failed");
            }
        });
    }

    if config.http {
        http::serve(server, &config).await
    } else {
        serve_stdio(server).await
    }
}

fn init_tracing(level: &str) {
    let filter = EnvFilter::try_new(level).unwrap_or_else(|_| EnvFilter::new("warn"));
    let _ = tracing_subscriber::fmt()
        .with_env_filter(filter)
        .with_writer(std::io::stderr)
        .with_ansi(false)
        .try_init();
}

fn resolve_config(cli: &Cli) -> anyhow::Result<Config> {
    let base_url = parse_base_url(&cli.base_url).map_err(|message| anyhow::anyhow!(message))?;
    if cli.timeout_secs == 0 {
        anyhow::bail!("--timeout-secs must be greater than zero");
    }
    Ok(Config {
        base_url,
        timeout: Duration::from_secs(cli.timeout_secs),
        max_retries: cli.max_retries,
        min_interval: Duration::from_millis(cli.min_interval_ms),
        user_agent: cli.user_agent.clone(),
        http: cli.http,
        host: cli.host,
        port: cli.port,
        allowed_hosts: cli.allowed_hosts.clone(),
        rate_limit_per_minute: cli.rate_limit_per_minute,
        rate_burst: cli.rate_burst,
        max_concurrent: cli.max_concurrent,
        warm_cache: cli.warm_cache,
    })
}

async fn serve_stdio(server: DiavgeiaServer) -> anyhow::Result<()> {
    let service = server.serve(stdio()).await?;
    service.waiting().await?;
    Ok(())
}
