mod cache;
mod cli;
mod client;
mod config;
mod error;
mod models;
mod schema;
mod server;
mod tools;
mod util;

use std::net::SocketAddr;
use std::sync::Arc;
use std::time::Duration;

use clap::Parser;
use rmcp::ServiceExt;
use rmcp::transport::stdio;
use rmcp::transport::streamable_http_server::session::local::LocalSessionManager;
use rmcp::transport::streamable_http_server::{StreamableHttpServerConfig, StreamableHttpService};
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

    if config.http {
        serve_http(server, &config).await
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
    })
}

async fn serve_stdio(server: DiavgeiaServer) -> anyhow::Result<()> {
    let service = server.serve(stdio()).await?;
    service.waiting().await?;
    Ok(())
}

async fn serve_http(server: DiavgeiaServer, config: &Config) -> anyhow::Result<()> {
    let mut http_config = StreamableHttpServerConfig::default();
    if !config.allowed_hosts.is_empty() {
        http_config = http_config.with_allowed_hosts(config.allowed_hosts.iter().cloned());
    }
    let service = StreamableHttpService::new(
        move || Ok(server.clone()),
        Arc::new(LocalSessionManager::default()),
        http_config,
    );
    let app = axum::Router::new().nest_service("/mcp", service);

    let addr = SocketAddr::new(config.host, config.port);
    let listener = tokio::net::TcpListener::bind(addr).await?;
    tracing::info!(%addr, "serving MCP over Streamable HTTP at http://{addr}/mcp");
    axum::serve(listener, app)
        .with_graceful_shutdown(shutdown_signal())
        .await?;
    Ok(())
}

async fn shutdown_signal() {
    let ctrl_c = async {
        let _ = tokio::signal::ctrl_c().await;
    };
    #[cfg(unix)]
    let terminate = async {
        match tokio::signal::unix::signal(tokio::signal::unix::SignalKind::terminate()) {
            Ok(mut signal) => {
                signal.recv().await;
            }
            Err(_) => std::future::pending::<()>().await,
        }
    };
    #[cfg(not(unix))]
    let terminate = std::future::pending::<()>();

    tokio::select! {
        _ = ctrl_c => {},
        _ = terminate => {},
    }
}
