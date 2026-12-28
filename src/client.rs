use std::sync::Arc;
use std::time::Duration;

use reqwest::header::{ACCEPT, RETRY_AFTER};
use serde::de::DeserializeOwned;
use tokio::sync::Mutex;
use tokio::time::Instant;
use url::Url;

use crate::config::Config;
use crate::error::ApiError;

/// Upper bound for a single wait, including server supplied `Retry-After`.
const MAX_RETRY_WAIT: Duration = Duration::from_secs(30);

/// Backoff before retry number `attempt` (0-based): 300ms, 600ms, 1.2s, ...
fn backoff(attempt: u32) -> Duration {
    Duration::from_millis(300 * 2u64.saturating_pow(attempt.min(6))).min(MAX_RETRY_WAIT)
}

fn is_retryable_status(status: reqwest::StatusCode) -> bool {
    status == reqwest::StatusCode::TOO_MANY_REQUESTS || status.is_server_error()
}

/// Parse a `Retry-After` header given either as delay-seconds or an HTTP date.
fn parse_retry_after(value: &str) -> Option<Duration> {
    let trimmed = value.trim();
    if let Ok(seconds) = trimmed.parse::<u64>() {
        return Some(Duration::from_secs(seconds).min(MAX_RETRY_WAIT));
    }
    let date = chrono::DateTime::parse_from_rfc2822(trimmed).ok()?;
    let delta = date.with_timezone(&chrono::Utc) - chrono::Utc::now();
    let wait = delta.to_std().unwrap_or(Duration::ZERO);
    Some(wait.min(MAX_RETRY_WAIT))
}

/// Minimal async client for the Diavgeia OpenData API.
///
/// Requests are paced so consecutive calls are at least `min_interval` apart,
/// and retryable responses honour `Retry-After` when the server sends one.
#[derive(Debug, Clone)]
pub struct DiavgeiaClient {
    http: reqwest::Client,
    base: Url,
    max_retries: u32,
    min_interval: Duration,
    next_slot: Arc<Mutex<Instant>>,
}

impl DiavgeiaClient {
    pub fn new(config: &Config) -> Result<Self, ApiError> {
        let http = reqwest::Client::builder()
            .timeout(config.timeout)
            .user_agent(config.user_agent.clone())
            .build()
            .map_err(|source| ApiError::Transport {
                url: config.base_url.to_string(),
                source,
            })?;
        Ok(Self {
            http,
            base: config.base_url.clone(),
            max_retries: config.max_retries,
            min_interval: config.min_interval,
            next_slot: Arc::new(Mutex::new(Instant::now())),
        })
    }

    /// Reserve the next request slot and wait until it starts. Concurrent
    /// callers get consecutive slots, so the spacing holds under load.
    async fn pace(&self) {
        if self.min_interval.is_zero() {
            return;
        }
        let slot = {
            let mut next = self.next_slot.lock().await;
            let now = Instant::now();
            let slot = if *next > now { *next } else { now };
            *next = slot + self.min_interval;
            slot
        };
        tokio::time::sleep_until(slot).await;
    }

    /// Build a request URL by appending `path` segments relative to the base
    /// URL. Segments are percent-encoded (Greek ADAs included) and any path
    /// prefix on the base URL is preserved.
    pub fn build_url(&self, path: &[&str], query: &[(&str, String)]) -> Result<Url, ApiError> {
        let mut url = self.base.clone();
        url.path_segments_mut()
            .map_err(|_| ApiError::InvalidBaseUrl(self.base.to_string()))?
            .pop_if_empty()
            .extend(path.iter().copied());
        if !query.is_empty() {
            let mut pairs = url.query_pairs_mut();
            for (key, value) in query {
                pairs.append_pair(key, value);
            }
        }
        Ok(url)
    }

    /// Issue a GET request and deserialize the JSON body into `T`.
    pub async fn get_json<T: DeserializeOwned>(
        &self,
        path: &[&str],
        query: &[(&str, String)],
    ) -> Result<T, ApiError> {
        let url = self.build_url(path, query)?;
        let body = self.get_bytes(&url).await?;
        serde_json::from_slice(&body).map_err(|source| ApiError::Decode {
            url: url.to_string(),
            source,
        })
    }

    async fn get_bytes(&self, url: &Url) -> Result<Vec<u8>, ApiError> {
        let mut attempt: u32 = 0;
        loop {
            self.pace().await;
            let response = self
                .http
                .get(url.clone())
                .header(ACCEPT, "application/json")
                .send()
                .await;

            let (error, retry_after) =
                match response {
                    Ok(response) if response.status().is_success() => {
                        return response.bytes().await.map(|bytes| bytes.to_vec()).map_err(
                            |source| ApiError::Transport {
                                url: url.to_string(),
                                source,
                            },
                        );
                    }
                    Ok(response) => {
                        let status = response.status();
                        let retry_after = response
                            .headers()
                            .get(RETRY_AFTER)
                            .and_then(|value| value.to_str().ok())
                            .and_then(parse_retry_after);
                        let body = response.text().await.unwrap_or_default();
                        let error = ApiError::from_response(status, &body);
                        if !is_retryable_status(status) {
                            return Err(error);
                        }
                        (error, retry_after)
                    }
                    Err(source) => {
                        let retryable = source.is_timeout() || source.is_connect();
                        let error = ApiError::Transport {
                            url: url.to_string(),
                            source,
                        };
                        if !retryable {
                            return Err(error);
                        }
                        (error, None)
                    }
                };

            if attempt >= self.max_retries {
                return Err(error);
            }
            let wait = retry_after.unwrap_or_else(|| backoff(attempt));
            tracing::debug!(attempt, ?wait, url = %url, error = %error, "retrying Diavgeia request");
            tokio::time::sleep(wait).await;
            attempt += 1;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::config::{Config, parse_base_url};

    fn client(base: &str) -> DiavgeiaClient {
        let config = Config {
            base_url: parse_base_url(base).expect("valid base"),
            timeout: Duration::from_secs(5),
            max_retries: 0,
            min_interval: Duration::ZERO,
            user_agent: "diavgeia-mcp/test".to_string(),
            http: false,
            host: "127.0.0.1".parse().expect("ip"),
            port: 8080,
            allowed_hosts: Vec::new(),
            rate_limit_per_minute: 0,
            rate_burst: 30,
            max_concurrent: 0,
            warm_cache: false,
        };
        DiavgeiaClient::new(&config).expect("client")
    }

    #[test]
    fn preserves_base_path_and_trailing_slash() {
        let c = client("https://diavgeia.gov.gr/luminapi/opendata/");
        let url = c
            .build_url(&["decisions", "ΡΒΠΕ7ΛΞ-Ν1Ζ"], &[])
            .expect("url");
        assert_eq!(
            url.as_str(),
            "https://diavgeia.gov.gr/luminapi/opendata/decisions/%CE%A1%CE%92%CE%A0%CE%957%CE%9B%CE%9E-%CE%9D1%CE%96"
        );
    }

    #[test]
    fn works_with_host_only_base() {
        let c = client("http://127.0.0.1:9000");
        let url = c.build_url(&["types"], &[]).expect("url");
        assert_eq!(url.as_str(), "http://127.0.0.1:9000/types");
    }

    #[test]
    fn encodes_query_values() {
        let c = client("https://example.test/opendata");
        let url = c
            .build_url(
                &["search"],
                &[
                    ("term", "προϋπολογισμού".to_string()),
                    ("size", "5".to_string()),
                ],
            )
            .expect("url");
        assert!(url.as_str().contains("term=%CF%80%CF%81%CE%BF"));
        assert!(url.as_str().contains("&size=5"));
    }

    #[test]
    fn parses_retry_after_seconds_and_caps_it() {
        assert_eq!(parse_retry_after("2"), Some(Duration::from_secs(2)));
        assert_eq!(parse_retry_after(" 0 "), Some(Duration::ZERO));
        assert_eq!(parse_retry_after("999"), Some(MAX_RETRY_WAIT));
        assert_eq!(parse_retry_after("not-a-date"), None);
        let past = chrono::Utc::now() - chrono::Duration::seconds(5);
        let formatted = past.format("%a, %d %b %Y %H:%M:%S GMT").to_string();
        assert_eq!(parse_retry_after(&formatted), Some(Duration::ZERO));
    }

    #[tokio::test]
    async fn paces_concurrent_requests() {
        use wiremock::matchers::method;
        use wiremock::{Mock, MockServer, ResponseTemplate};

        let mock = MockServer::start().await;
        Mock::given(method("GET"))
            .respond_with(ResponseTemplate::new(200).set_body_json(serde_json::json!({"ok": true})))
            .mount(&mock)
            .await;
        let config = Config {
            base_url: parse_base_url(&mock.uri()).expect("base"),
            timeout: Duration::from_secs(5),
            max_retries: 0,
            min_interval: Duration::from_millis(120),
            user_agent: "diavgeia-mcp/test".to_string(),
            http: false,
            host: "127.0.0.1".parse().expect("ip"),
            port: 0,
            allowed_hosts: Vec::new(),
            rate_limit_per_minute: 0,
            rate_burst: 30,
            max_concurrent: 0,
            warm_cache: false,
        };
        let client = DiavgeiaClient::new(&config).expect("client");
        let started = std::time::Instant::now();
        let (first, second): (
            Result<serde_json::Value, ApiError>,
            Result<serde_json::Value, ApiError>,
        ) = tokio::join!(client.get_json(&["a"], &[]), client.get_json(&["b"], &[]),);
        let elapsed = started.elapsed();
        first.expect("first");
        second.expect("second");
        assert!(
            elapsed >= Duration::from_millis(100),
            "requests were not paced: {elapsed:?}"
        );
    }

    #[tokio::test]
    async fn honours_retry_after_on_503() {
        use wiremock::matchers::{method, path};
        use wiremock::{Mock, MockServer, ResponseTemplate};

        let mock = MockServer::start().await;
        Mock::given(method("GET"))
            .and(path("/flaky"))
            .respond_with(
                ResponseTemplate::new(503)
                    .insert_header("Retry-After", "1")
                    .set_body_string("busy"),
            )
            .up_to_n_times(1)
            .mount(&mock)
            .await;
        Mock::given(method("GET"))
            .and(path("/flaky"))
            .respond_with(ResponseTemplate::new(200).set_body_json(serde_json::json!({"ok": true})))
            .mount(&mock)
            .await;
        let config = Config {
            base_url: parse_base_url(&mock.uri()).expect("base"),
            timeout: Duration::from_secs(5),
            max_retries: 1,
            min_interval: Duration::ZERO,
            user_agent: "diavgeia-mcp/test".to_string(),
            http: false,
            host: "127.0.0.1".parse().expect("ip"),
            port: 0,
            allowed_hosts: Vec::new(),
            rate_limit_per_minute: 0,
            rate_burst: 30,
            max_concurrent: 0,
            warm_cache: false,
        };
        let client = DiavgeiaClient::new(&config).expect("client");
        let started = std::time::Instant::now();
        let value: serde_json::Value = client.get_json(&["flaky"], &[]).await.expect("retried");
        assert_eq!(value["ok"], true);
        assert!(
            started.elapsed() >= Duration::from_millis(900),
            "Retry-After was ignored"
        );
        assert_eq!(mock.received_requests().await.expect("requests").len(), 2);
    }

    #[test]
    fn rejects_query_and_non_http_schemes() {
        assert!(parse_base_url("https://example.test/opendata?x=1").is_err());
        assert!(parse_base_url("ftp://example.test/opendata").is_err());
        assert!(parse_base_url("not a url").is_err());
    }
}
