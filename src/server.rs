use std::sync::Arc;
use std::time::Duration;

use rmcp::{ServerHandler, tool_handler};

use crate::cache::TtlCache;
use crate::client::DiavgeiaClient;
use crate::error::ApiError;
use crate::models::{
    DecisionType, DecisionTypesResponse, DictionariesResponse, DictionaryRef, Organization,
    OrganizationsResponse, Term, TermsResponse,
};

const CACHE_TTL: Duration = Duration::from_secs(60 * 60);

/// Shared MCP server state. Cloning is cheap and shares the caches and HTTP
/// client, which lets the HTTP transport build one service per session.
#[derive(Clone)]
pub struct DiavgeiaServer {
    pub(crate) client: Arc<DiavgeiaClient>,
    orgs: TtlCache<Vec<Organization>>,
    types: TtlCache<Vec<DecisionType>>,
    all_terms: TtlCache<Vec<Term>>,
    common_terms: TtlCache<Vec<Term>>,
    dictionaries: TtlCache<Vec<DictionaryRef>>,
}

impl DiavgeiaServer {
    pub fn new(client: Arc<DiavgeiaClient>) -> Self {
        Self {
            client,
            orgs: TtlCache::new(CACHE_TTL),
            types: TtlCache::new(CACHE_TTL),
            all_terms: TtlCache::new(CACHE_TTL),
            common_terms: TtlCache::new(CACHE_TTL),
            dictionaries: TtlCache::new(CACHE_TTL),
        }
    }

    pub fn tool_names() -> Vec<String> {
        Self::tool_router()
            .list_all()
            .into_iter()
            .map(|tool| tool.name.to_string())
            .collect()
    }

    /// Organizations list. Only the unfiltered request is cached because the
    /// full list is a few megabytes.
    pub(crate) async fn organizations(
        &self,
        status: Option<&str>,
        category: Option<&str>,
    ) -> Result<Vec<Organization>, ApiError> {
        let unfiltered = status.is_none() && category.is_none();
        if unfiltered && let Some(cached) = self.orgs.get() {
            return Ok((*cached).clone());
        }
        let query = build_query([
            ("status", status.map(str::to_string)),
            ("category", category.map(str::to_string)),
        ]);
        let response: OrganizationsResponse =
            self.client.get_json(&["organizations"], &query).await?;
        if unfiltered {
            self.orgs.set(Arc::new(response.organizations.clone()));
        }
        Ok(response.organizations)
    }

    /// Prefetch the reference data caches (used by `--warm-cache`).
    pub async fn warm_caches(&self) -> Result<(), ApiError> {
        self.types().await?;
        self.terms().await?;
        self.common_terms().await?;
        self.dictionaries().await?;
        let organizations = self.organizations(None, None).await?;
        tracing::info!(
            organizations = organizations.len(),
            "reference caches warmed"
        );
        Ok(())
    }

    pub(crate) async fn types(&self) -> Result<Arc<Vec<DecisionType>>, ApiError> {
        if let Some(cached) = self.types.get() {
            return Ok(cached);
        }
        let response: DecisionTypesResponse = self.client.get_json(&["types"], &[]).await?;
        let types = Arc::new(response.decision_types);
        self.types.set(Arc::clone(&types));
        Ok(types)
    }

    pub(crate) async fn terms(&self) -> Result<Arc<Vec<Term>>, ApiError> {
        if let Some(cached) = self.all_terms.get() {
            return Ok(cached);
        }
        let response: TermsResponse = self.client.get_json(&["search", "terms"], &[]).await?;
        let terms = Arc::new(response.terms);
        self.all_terms.set(Arc::clone(&terms));
        Ok(terms)
    }

    pub(crate) async fn common_terms(&self) -> Result<Arc<Vec<Term>>, ApiError> {
        if let Some(cached) = self.common_terms.get() {
            return Ok(cached);
        }
        let response: TermsResponse = self
            .client
            .get_json(&["search", "terms", "common"], &[])
            .await?;
        let terms = Arc::new(response.terms);
        self.common_terms.set(Arc::clone(&terms));
        Ok(terms)
    }

    pub(crate) async fn dictionaries(&self) -> Result<Arc<Vec<DictionaryRef>>, ApiError> {
        if let Some(cached) = self.dictionaries.get() {
            return Ok(cached);
        }
        let response: DictionariesResponse = self.client.get_json(&["dictionaries"], &[]).await?;
        let dictionaries = Arc::new(response.dictionaries);
        self.dictionaries.set(Arc::clone(&dictionaries));
        Ok(dictionaries)
    }
}

/// Collect provided query parameters, preserving order and dropping `None`.
pub(crate) fn build_query<const N: usize>(
    pairs: [(&'static str, Option<String>); N],
) -> Vec<(&'static str, String)> {
    pairs
        .into_iter()
        .filter_map(|(key, value)| value.map(|v| (key, v)))
        .collect()
}

#[tool_handler(
    name = "diavgeia-mcp",
    instructions = "This server exposes read-only tools for Diavgeia (diavgeia.gov.gr), the Greek government transparency portal where public bodies publish administrative decisions (πράξεις). Use search_decisions for simple criteria, advanced_search for Lucene-style queries, get_decision for full metadata of one ADA, and the reference tools to resolve organization, unit, signer, decision-type, dictionary and search-term identifiers. Dates are YYYY-MM-DD. Search results are paginated (0-based page, max size 500) and the API limits date windows to about 180 days, so page through results or narrow the range. Decision documents are PDFs available at the document_url returned for each decision."
)]
impl ServerHandler for DiavgeiaServer {}
