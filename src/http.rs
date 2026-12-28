use std::collections::HashMap;
use std::net::{IpAddr, Ipv4Addr, SocketAddr};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use axum::Json;
use axum::Router;
use axum::extract::{ConnectInfo, Request, State};
use axum::http::{HeaderValue, StatusCode, header};
use axum::middleware::{self, Next};
use axum::response::{IntoResponse, Response};
use axum::routing::get;
use rmcp::transport::streamable_http_server::session::local::LocalSessionManager;
use rmcp::transport::streamable_http_server::{StreamableHttpServerConfig, StreamableHttpService};
use serde_json::json;
use tokio::sync::{OwnedSemaphorePermit, Semaphore};

use crate::config::Config;
use crate::server::DiavgeiaServer;

/// Above this many tracked client IPs, stale buckets are pruned.
const MAX_TRACKED_CLIENTS: usize = 4096;
/// Buckets unused for this long are discarded during pruning.
const BUCKET_IDLE_TTL: Duration = Duration::from_secs(600);

/// Why a request was rejected before reaching the MCP service.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LimitRejection {
    /// The per-IP token bucket is empty.
    RateLimited { retry_after: Duration },
    /// The concurrent request cap is saturated.
    Busy,
}

struct Bucket {
    tokens: f64,
    updated: Instant,
}

struct ClientLimiter {
    per_minute: u32,
    burst: u32,
    max_concurrent: usize,
    buckets: Mutex<HashMap<IpAddr, Bucket>>,
    in_flight: Arc<Semaphore>,
}

/// Per-client-IP token bucket plus an optional global concurrency cap.
#[derive(Clone)]
pub struct RateLimiter {
    inner: Arc<ClientLimiter>,
}

impl RateLimiter {
    pub fn new(per_minute: u32, burst: u32, max_concurrent: usize) -> Self {
        let burst = burst.max(1);
        let permits = if max_concurrent == 0 {
            Semaphore::MAX_PERMITS
        } else {
            max_concurrent
        };
        Self {
            inner: Arc::new(ClientLimiter {
                per_minute,
                burst,
                max_concurrent,
                buckets: Mutex::new(HashMap::new()),
                in_flight: Arc::new(Semaphore::new(permits)),
            }),
        }
    }

    pub fn enabled(&self) -> bool {
        self.inner.per_minute > 0 || self.inner.max_concurrent > 0
    }

    /// Charge one request to `ip` and reserve a concurrency slot.
    ///
    /// The returned permit (if any) must be held for the duration of the
    /// request. A token is consumed even if the concurrency check fails.
    pub fn try_acquire(&self, ip: IpAddr) -> Result<Option<OwnedSemaphorePermit>, LimitRejection> {
        if self.inner.per_minute > 0 {
            self.take_token(ip)?;
        }
        if self.inner.max_concurrent == 0 {
            return Ok(None);
        }
        match Arc::clone(&self.inner.in_flight).try_acquire_owned() {
            Ok(permit) => Ok(Some(permit)),
            Err(_) => Err(LimitRejection::Busy),
        }
    }

    fn take_token(&self, ip: IpAddr) -> Result<(), LimitRejection> {
        let now = Instant::now();
        let refill_per_second = f64::from(self.inner.per_minute) / 60.0;
        let burst = f64::from(self.inner.burst);

        let mut buckets = self
            .inner
            .buckets
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        if buckets.len() > MAX_TRACKED_CLIENTS {
            buckets.retain(|_, bucket| {
                now.saturating_duration_since(bucket.updated) < BUCKET_IDLE_TTL
            });
        }
        let bucket = buckets.entry(ip).or_insert(Bucket {
            tokens: burst,
            updated: now,
        });
        let elapsed = now.saturating_duration_since(bucket.updated).as_secs_f64();
        bucket.tokens = (bucket.tokens + elapsed * refill_per_second).min(burst);
        bucket.updated = now;

        if bucket.tokens >= 1.0 {
            bucket.tokens -= 1.0;
            return Ok(());
        }
        let missing = 1.0 - bucket.tokens;
        let wait = (missing / refill_per_second).max(0.0);
        Err(LimitRejection::RateLimited {
            retry_after: Duration::from_secs_f64(wait),
        })
    }
}

/// Prefer the client address reported by the reverse proxy, then the socket peer.
fn client_ip(request: &Request) -> IpAddr {
    let forwarded = request
        .headers()
        .get("x-forwarded-for")
        .and_then(|value| value.to_str().ok())
        .and_then(|value| value.split(',').next())
        .and_then(|first| first.trim().parse::<IpAddr>().ok());
    if let Some(ip) = forwarded {
        return ip;
    }
    request
        .extensions()
        .get::<ConnectInfo<SocketAddr>>()
        .map(|info| info.0.ip())
        .unwrap_or(IpAddr::V4(Ipv4Addr::UNSPECIFIED))
}

async fn rate_limit_middleware(
    State(limiter): State<RateLimiter>,
    request: Request,
    next: Next,
) -> Response {
    let ip = client_ip(&request);
    match limiter.try_acquire(ip) {
        Ok(permit) => {
            let response = next.run(request).await;
            drop(permit);
            response
        }
        Err(LimitRejection::RateLimited { retry_after }) => {
            let seconds = retry_after.as_secs().max(1);
            let mut response = (
                StatusCode::TOO_MANY_REQUESTS,
                Json(json!({"error": "rate limit exceeded", "retry_after_seconds": seconds})),
            )
                .into_response();
            if let Ok(value) = HeaderValue::from_str(&seconds.to_string()) {
                response.headers_mut().insert(header::RETRY_AFTER, value);
            }
            response
        }
        Err(LimitRejection::Busy) => (
            StatusCode::SERVICE_UNAVAILABLE,
            [(header::RETRY_AFTER, "2")],
            Json(json!({"error": "server busy, try again shortly"})),
        )
            .into_response(),
    }
}

/// Build the HTTP router: `/healthz` (unauthenticated, outside the rate limit)
/// and the MCP endpoint at `/mcp`.
pub fn build_router(server: DiavgeiaServer, config: &Config) -> Router {
    let mut http_config = StreamableHttpServerConfig::default();
    if !config.allowed_hosts.is_empty() {
        http_config = http_config.with_allowed_hosts(config.allowed_hosts.iter().cloned());
    }
    let service = StreamableHttpService::new(
        move || Ok(server.clone()),
        Arc::new(LocalSessionManager::default()),
        http_config,
    );

    let mut mcp = Router::new().nest_service("/mcp", service);
    let limiter = RateLimiter::new(
        config.rate_limit_per_minute,
        config.rate_burst,
        config.max_concurrent,
    );
    if limiter.enabled() {
        mcp = mcp.layer(middleware::from_fn_with_state(
            limiter,
            rate_limit_middleware,
        ));
    }

    let version = env!("CARGO_PKG_VERSION").to_string();
    let base_url = config.base_url.to_string();
    let health = move || {
        let version = version.clone();
        let base_url = base_url.clone();
        async move {
            Json(json!({
                "status": "ok",
                "version": version,
                "base_url": base_url,
            }))
        }
    };

    Router::new().route("/healthz", get(health)).merge(mcp)
}

/// Serve MCP over Streamable HTTP until a shutdown signal arrives.
pub async fn serve(server: DiavgeiaServer, config: &Config) -> anyhow::Result<()> {
    let app = build_router(server, config);
    let addr = SocketAddr::new(config.host, config.port);
    let listener = tokio::net::TcpListener::bind(addr).await?;
    tracing::info!(%addr, "serving MCP over Streamable HTTP at http://{addr}/mcp");
    axum::serve(
        listener,
        app.into_make_service_with_connect_info::<SocketAddr>(),
    )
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

#[cfg(test)]
mod tests {
    use std::sync::Arc;

    use axum::body::Body;
    use axum::http::{Request, StatusCode};
    use tower::ServiceExt;

    use super::*;
    use crate::client::DiavgeiaClient;
    use crate::config::parse_base_url;

    fn test_config() -> Config {
        Config {
            base_url: parse_base_url("https://diavgeia.gov.gr/luminapi/opendata").expect("base"),
            timeout: Duration::from_secs(5),
            max_retries: 0,
            min_interval: Duration::ZERO,
            user_agent: "diavgeia-mcp/test".to_string(),
            http: true,
            host: "127.0.0.1".parse().expect("ip"),
            port: 0,
            allowed_hosts: vec!["diavgeia-mcp.mariosant.dev".to_string()],
            rate_limit_per_minute: 0,
            rate_burst: 30,
            max_concurrent: 0,
            warm_cache: false,
        }
    }

    fn test_router(config: &Config) -> Router {
        let client = Arc::new(DiavgeiaClient::new(config).expect("client"));
        build_router(DiavgeiaServer::new(client), config)
    }

    #[tokio::test]
    async fn healthz_reports_version_and_base_url() {
        let app = test_router(&test_config());
        let response = app
            .oneshot(
                Request::builder()
                    .uri("/healthz")
                    .body(Body::empty())
                    .expect("request"),
            )
            .await
            .expect("response");
        assert_eq!(response.status(), StatusCode::OK);
        let body = axum::body::to_bytes(response.into_body(), 4096)
            .await
            .expect("body");
        let json: serde_json::Value = serde_json::from_slice(&body).expect("json");
        assert_eq!(json["status"], "ok");
        assert_eq!(json["version"], env!("CARGO_PKG_VERSION"));
        assert!(
            json["base_url"]
                .as_str()
                .is_some_and(|url| url.starts_with("https://diavgeia.gov.gr/"))
        );
    }

    #[tokio::test]
    async fn middleware_rate_limits_per_forwarded_ip() {
        let limiter = RateLimiter::new(60, 1, 0);
        let app = Router::new().route("/x", get(|| async { "ok" })).layer(
            middleware::from_fn_with_state(limiter, rate_limit_middleware),
        );

        let request = |ip: &str| {
            Request::builder()
                .uri("/x")
                .header("x-forwarded-for", format!("{ip}, 10.0.0.1"))
                .body(Body::empty())
                .expect("request")
        };

        let first = app
            .clone()
            .oneshot(request("203.0.113.7"))
            .await
            .expect("first");
        assert_eq!(first.status(), StatusCode::OK);

        let second = app
            .clone()
            .oneshot(request("203.0.113.7"))
            .await
            .expect("second");
        assert_eq!(second.status(), StatusCode::TOO_MANY_REQUESTS);
        assert!(second.headers().get(header::RETRY_AFTER).is_some());

        // Another client is unaffected.
        let other = app.oneshot(request("203.0.113.8")).await.expect("other");
        assert_eq!(other.status(), StatusCode::OK);
    }

    #[test]
    fn tokens_refill_over_time() {
        let limiter = RateLimiter::new(1200, 2, 0); // 20 req/s, burst 2
        let ip: IpAddr = "203.0.113.9".parse().expect("ip");
        assert!(limiter.try_acquire(ip).is_ok());
        assert!(limiter.try_acquire(ip).is_ok());
        match limiter.try_acquire(ip) {
            Err(LimitRejection::RateLimited { retry_after }) => {
                assert!(retry_after <= Duration::from_millis(60));
            }
            other => panic!("expected rate limit, got {other:?}"),
        }
        std::thread::sleep(Duration::from_millis(70));
        assert!(limiter.try_acquire(ip).is_ok());
    }

    #[test]
    fn concurrency_cap_rejects_when_saturated() {
        let limiter = RateLimiter::new(0, 1, 1);
        let ip: IpAddr = "203.0.113.10".parse().expect("ip");
        let permit = limiter
            .try_acquire(ip)
            .expect("first slot")
            .expect("permit");
        assert!(matches!(limiter.try_acquire(ip), Err(LimitRejection::Busy)));
        drop(permit);
        assert!(limiter.try_acquire(ip).is_ok());
    }
}
