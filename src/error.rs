use reqwest::StatusCode;
use serde::Deserialize;
use thiserror::Error;

/// Errors returned by the Diavgeia client.
#[derive(Debug, Error)]
pub enum ApiError {
    #[error("invalid base URL '{0}': it cannot have a query or fragment")]
    InvalidBaseUrl(String),

    #[error("request to {url} failed: {source}")]
    Transport {
        url: String,
        #[source]
        source: reqwest::Error,
    },

    #[error("{message}")]
    Service { status: StatusCode, message: String },

    #[error("could not decode response from {url}: {source}")]
    Decode {
        url: String,
        #[source]
        source: serde_json::Error,
    },
}

impl ApiError {
    /// HTTP status when the service answered, `None` for transport errors.
    pub fn status(&self) -> Option<StatusCode> {
        match self {
            Self::Service { status, .. } => Some(*status),
            Self::InvalidBaseUrl(_) | Self::Transport { .. } | Self::Decode { .. } => None,
        }
    }

    /// Build an error from a non-success HTTP response.
    pub fn from_response(status: StatusCode, body: &str) -> Self {
        let details = serde_json::from_str::<ErrorBody>(body).ok();
        let message = match details {
            Some(ref parsed) => parsed.describe(status),
            None => {
                let snippet = body.trim();
                let snippet = if snippet.chars().count() > 300 {
                    snippet.chars().take(300).collect::<String>() + "..."
                } else {
                    snippet.to_string()
                };
                if snippet.is_empty() {
                    format!("Diavgeia API error {status}")
                } else {
                    format!("Diavgeia API error {status}: {snippet}")
                }
            }
        };
        Self::Service { status, message }
    }
}

impl From<ApiError> for rmcp::ErrorData {
    fn from(error: ApiError) -> Self {
        let message = error.to_string();
        let client_error = error
            .status()
            .is_some_and(|status| status.is_client_error() || status == StatusCode::NOT_FOUND);
        if client_error {
            rmcp::ErrorData::invalid_params(message, None)
        } else {
            rmcp::ErrorData::internal_error(message, None)
        }
    }
}

/// Shortest snippet kept from a non-JSON error body.
const SNIPPET_LIMIT: usize = 300;

#[derive(Debug, Deserialize, Default)]
struct ErrorBody {
    #[serde(default)]
    description: Option<String>,
    #[serde(default)]
    exception: Option<String>,
    #[serde(default)]
    errors: Vec<ErrorItem>,
}

impl ErrorBody {
    fn describe(&self, status: StatusCode) -> String {
        let mut parts: Vec<String> = Vec::new();
        if let Some(description) = &self.description {
            parts.push(description.clone());
        }
        for item in &self.errors {
            match (&item.error_code, &item.error_message) {
                (Some(code), Some(message)) => parts.push(format!("{code}: {message}")),
                (None, Some(message)) => parts.push(message.clone()),
                (Some(code), None) => parts.push(code.clone()),
                (None, None) => {}
            }
        }
        if parts.is_empty()
            && let Some(exception) = &self.exception
        {
            parts.push(exception.clone());
        }
        if parts.is_empty() {
            return format!("Diavgeia API error {status}");
        }
        let description = parts.join("; ");
        let description: String = description.chars().take(SNIPPET_LIMIT).collect();
        format!("Diavgeia API error {status}: {description}")
    }
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
struct ErrorItem {
    #[serde(default)]
    error_code: Option<String>,
    #[serde(default)]
    error_message: Option<String>,
}
