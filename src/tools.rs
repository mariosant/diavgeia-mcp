use chrono::{Days, NaiveDate};
use rmcp::ErrorData;
use rmcp::handler::server::tool::IntoCallToolResult;
use rmcp::handler::server::wrapper::{Json, Parameters};
use rmcp::model::{CallToolResponse, CallToolResult, ContentBlock};
use rmcp::schemars::{self, JsonSchema};
use rmcp::{tool, tool_router};
use serde::{Deserialize, Deserializer, Serialize};
use serde_json::Value;

use crate::error::ApiError;
use crate::models::{
    Decision, DecisionDetail, DecisionHistoryOutput, DecisionTypeSummary, DictionaryRefSummary,
    DictionaryValues, DictionaryValuesOutput, Organization, OrganizationDetail,
    OrganizationSearchOutput, OrganizationSummary, PositionSummary, PositionsResponse,
    SearchOutput, SearchResponse, SignerSummary, SignersResponse, TermsOutput, TermsResponse,
    UnitSummary, UnitsResponse, VersionLog,
};
use crate::server::{DiavgeiaServer, build_query};
use crate::util::{fold_greek, normalize_ada, validate_date};

const DEFAULT_PAGE_SIZE: u32 = 10;
const MAX_PAGE_SIZE: u32 = 500;
const DEFAULT_ORG_LIMIT: u32 = 10;
const MAX_ORG_LIMIT: u32 = 50;

// ---------------------------------------------------------------------------
// Argument types
// ---------------------------------------------------------------------------

/// Accept a single scalar or an array for multi-value filters. Scalars may be
/// strings or numbers because schema-aware clients sometimes coerce numeric
/// identifiers to JSON numbers. Missing or null values become empty vectors.
fn pairs_or_single<'de, D>(deserializer: D) -> Result<Vec<String>, D::Error>
where
    D: Deserializer<'de>,
{
    fn scalar_to_string(value: Value) -> Result<String, String> {
        match value {
            Value::String(text) => Ok(text),
            Value::Number(number) => Ok(number.to_string()),
            Value::Null => Ok(String::new()),
            other => Err(format!(
                "expected a string or an array of strings, got {other}"
            )),
        }
    }

    let parsed = Option::<Value>::deserialize(deserializer)?;
    let items = match parsed {
        None | Some(Value::Null) => Vec::new(),
        Some(Value::String(text)) => vec![text],
        Some(Value::Number(number)) => vec![number.to_string()],
        Some(Value::Array(values)) => values
            .into_iter()
            .map(scalar_to_string)
            .collect::<Result<Vec<String>, String>>()
            .map_err(serde::de::Error::custom)?,
        Some(other) => {
            return Err(serde::de::Error::custom(format!(
                "expected a string or an array of strings, got {other}"
            )));
        }
    };
    Ok(items
        .into_iter()
        .filter(|item| !item.trim().is_empty())
        .collect())
}

/// Errors returned by tools.
///
/// Both variants become a tool result with `isError: true` and a readable text
/// message, so the calling model can read the reason and correct itself
/// instead of receiving a transport-level JSON-RPC failure.
#[derive(Debug)]
pub(crate) enum ToolError {
    /// The arguments failed validation before any request was made.
    Invalid(ErrorData),
    /// The upstream Diavgeia API failed or answered with an error.
    Api(ApiError),
}

impl ToolError {
    fn message(&self) -> String {
        match self {
            Self::Invalid(error) => error.message.to_string(),
            Self::Api(error) => error.to_string(),
        }
    }
}

impl From<ErrorData> for ToolError {
    fn from(error: ErrorData) -> Self {
        Self::Invalid(error)
    }
}

impl From<ApiError> for ToolError {
    fn from(error: ApiError) -> Self {
        Self::Api(error)
    }
}

impl IntoCallToolResult for ToolError {
    fn into_call_tool_result(self) -> Result<CallToolResponse, ErrorData> {
        let result = CallToolResult::error(vec![ContentBlock::text(self.message())]);
        Ok(result.into())
    }
}

#[derive(Debug, Clone, Copy, Deserialize, Serialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
#[schemars(rename_all = "snake_case")]
pub enum SearchStatus {
    Published,
    Revoked,
    PendingRevocation,
    All,
}

impl SearchStatus {
    fn as_str(self) -> &'static str {
        match self {
            Self::Published => "published",
            Self::Revoked => "revoked",
            Self::PendingRevocation => "pending_revocation",
            Self::All => "all",
        }
    }
}

#[derive(Debug, Clone, Copy, Deserialize, Serialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
#[schemars(rename_all = "snake_case")]
pub enum SortOrder {
    Recent,
    Relative,
}

impl SortOrder {
    fn as_str(self) -> &'static str {
        match self {
            Self::Recent => "recent",
            Self::Relative => "relative",
        }
    }
}

#[derive(Debug, Clone, Deserialize, JsonSchema)]
pub struct SearchDecisionsArgs {
    #[schemars(description = "Diavgeia decision identifier (ADA), e.g. ΨΘ82ΩΡΦ-7ΑΙ.")]
    #[schemars(with = "String")]
    pub ada: Option<String>,
    #[schemars(description = "Text that must appear in the decision subject.")]
    #[schemars(with = "String")]
    pub subject: Option<String>,
    #[schemars(description = "Protocol number of the decision, e.g. '258/2024'.")]
    #[schemars(with = "String")]
    pub protocol: Option<String>,
    #[schemars(description = "General free-text search term (searches subject and content).")]
    #[schemars(with = "String")]
    pub term: Option<String>,
    #[schemars(
        description = "Organization uid or latin name. Single value or an array of values (combined with OR).",
        schema_with = "crate::schema::string_or_array"
    )]
    #[serde(default, deserialize_with = "pairs_or_single")]
    pub org: Vec<String>,
    #[schemars(
        description = "Organizational unit uid. Single value or an array of values (combined with OR).",
        schema_with = "crate::schema::string_or_array"
    )]
    #[serde(default, deserialize_with = "pairs_or_single")]
    pub unit: Vec<String>,
    #[schemars(
        description = "Signer uid. Single value or an array of values (combined with OR).",
        schema_with = "crate::schema::string_or_array"
    )]
    #[serde(default, deserialize_with = "pairs_or_single")]
    pub signer: Vec<String>,
    #[schemars(
        description = "Decision type uid, e.g. 'Β.2.2' or 'Δ.1'. Single value or an array of values (combined with OR).",
        schema_with = "crate::schema::string_or_array"
    )]
    #[serde(default, deserialize_with = "pairs_or_single")]
    pub decision_type: Vec<String>,
    #[schemars(
        description = "Thematic category uid. Single value or an array of values (combined with OR).",
        schema_with = "crate::schema::string_or_array"
    )]
    #[serde(default, deserialize_with = "pairs_or_single")]
    pub tag: Vec<String>,
    #[schemars(description = "Last-modified from date, YYYY-MM-DD.")]
    #[schemars(with = "String")]
    pub from_date: Option<String>,
    #[schemars(description = "Last-modified to date, YYYY-MM-DD.")]
    #[schemars(with = "String")]
    pub to_date: Option<String>,
    #[schemars(description = "Issue date from, YYYY-MM-DD.")]
    #[schemars(with = "String")]
    pub from_issue_date: Option<String>,
    #[schemars(description = "Issue date to, YYYY-MM-DD.")]
    #[schemars(with = "String")]
    pub to_issue_date: Option<String>,
    #[serde(default)]
    #[schemars(description = "Decision status. Defaults to published.")]
    #[schemars(with = "SearchStatus")]
    pub status: Option<SearchStatus>,
    #[serde(default)]
    #[schemars(
        description = "Result page, 0-based. Defaults to 0.",
        schema_with = "crate::schema::uint"
    )]
    pub page: Option<u32>,
    #[serde(default)]
    #[schemars(
        description = "Page size, 1-500. Defaults to 10.",
        schema_with = "crate::schema::uint"
    )]
    pub size: Option<u32>,
    #[serde(default)]
    #[schemars(description = "Sort order. Defaults to recent (last modified first).")]
    #[schemars(with = "SortOrder")]
    pub sort: Option<SortOrder>,
}

#[derive(Debug, Clone, Deserialize, JsonSchema)]
pub struct AdvancedSearchArgs {
    #[schemars(
        description = "Full-text search inside decision documents (content field). Plain words, no query syntax."
    )]
    #[schemars(with = "String")]
    pub text: Option<String>,
    #[schemars(description = "Words that must appear in the decision subject. Plain text.")]
    #[schemars(with = "String")]
    pub subject: Option<String>,
    #[serde(default, deserialize_with = "pairs_or_single")]
    #[schemars(
        description = "Decision type uids, e.g. 'Δ.1'. Single value or array (values are OR-ed).",
        schema_with = "crate::schema::string_or_array"
    )]
    pub decision_type: Vec<String>,
    #[serde(default, deserialize_with = "pairs_or_single")]
    #[schemars(
        description = "Organization uids, e.g. '6013'. Single value or array (values are OR-ed).",
        schema_with = "crate::schema::string_or_array"
    )]
    pub org: Vec<String>,
    #[serde(default, deserialize_with = "pairs_or_single")]
    #[schemars(
        description = "Receiver (payee) VAT numbers (ΑΦΜ), e.g. '118633908'. Single value or array (values are OR-ed).",
        schema_with = "crate::schema::string_or_array"
    )]
    pub receiver_afm: Vec<String>,
    #[serde(default, deserialize_with = "pairs_or_single")]
    #[schemars(
        description = "Payer VAT numbers (ΑΦΜ). Single value or array (values are OR-ed).",
        schema_with = "crate::schema::string_or_array"
    )]
    pub giver_afm: Vec<String>,
    #[serde(default, deserialize_with = "pairs_or_single")]
    #[schemars(
        description = "CPV procurement codes, e.g. '45000000'. Single value or array (values are OR-ed).",
        schema_with = "crate::schema::string_or_array"
    )]
    pub cpv: Vec<String>,
    #[schemars(description = "Issue date from, as a plain YYYY-MM-DD date.")]
    #[schemars(with = "String")]
    pub issue_date_from: Option<String>,
    #[schemars(description = "Issue date to, as a plain YYYY-MM-DD date.")]
    #[schemars(with = "String")]
    pub issue_date_to: Option<String>,
    #[serde(default)]
    #[schemars(
        description = "Minimum amount in EUR. Must be combined with amount_to.",
        schema_with = "crate::schema::number"
    )]
    pub amount_from: Option<f64>,
    #[serde(default)]
    #[schemars(
        description = "Maximum amount in EUR. Must be combined with amount_from.",
        schema_with = "crate::schema::number"
    )]
    pub amount_to: Option<f64>,
    #[schemars(
        description = "Raw Lucene query for advanced use only. Prefer the structured filters above. Combined with them using AND."
    )]
    #[schemars(with = "String")]
    pub q: Option<String>,
    #[serde(default)]
    #[schemars(
        description = "Result page, 0-based. Defaults to 0.",
        schema_with = "crate::schema::uint"
    )]
    pub page: Option<u32>,
    #[serde(default)]
    #[schemars(
        description = "Page size, 1-500. Defaults to 10.",
        schema_with = "crate::schema::uint"
    )]
    pub size: Option<u32>,
}

#[derive(Debug, Clone, Deserialize, JsonSchema)]
pub struct GetDecisionArgs {
    #[schemars(description = "Decision identifier (ADA), e.g. ΨΘ82ΩΡΦ-7ΑΙ.")]
    pub ada: String,
    #[serde(default)]
    #[schemars(
        description = "Include the type-specific extraFieldValues object. Defaults to false."
    )]
    #[schemars(with = "bool")]
    pub include_extra_fields: Option<bool>,
}

#[derive(Debug, Clone, Deserialize, JsonSchema)]
pub struct AdaArgs {
    #[schemars(description = "Decision identifier (ADA), e.g. ΨΘ82ΩΡΦ-7ΑΙ.")]
    pub ada: String,
}

#[derive(Debug, Clone, Deserialize, JsonSchema)]
pub struct DecisionTypesArgs {
    #[serde(default)]
    #[schemars(
        description = "Include category nodes that cannot be used in decisions. Defaults to false (only usable decision types)."
    )]
    #[schemars(with = "bool")]
    pub include_categories: Option<bool>,
}

#[derive(Debug, Clone, Deserialize, JsonSchema)]
pub struct TypeUidArgs {
    #[schemars(description = "Decision type uid, e.g. 'Β.2.2' or 'Δ.1'.")]
    pub uid: String,
}

#[derive(Debug, Clone, Deserialize, JsonSchema)]
pub struct SearchTermsArgs {
    #[serde(default)]
    #[schemars(description = "Return only the terms common to every decision type.")]
    #[schemars(with = "bool")]
    pub common_only: Option<bool>,
    #[serde(default)]
    #[schemars(description = "Return the terms available for this decision type uid.")]
    #[schemars(with = "String")]
    pub type_uid: Option<String>,
}

#[derive(Debug, Clone, Copy, Deserialize, Serialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
#[schemars(rename_all = "snake_case")]
pub enum OrgStatus {
    Active,
    Inactive,
    Pending,
}

impl OrgStatus {
    fn as_str(self) -> &'static str {
        match self {
            Self::Active => "active",
            Self::Inactive => "inactive",
            Self::Pending => "pending",
        }
    }
}

#[derive(Debug, Clone, Deserialize, JsonSchema)]
pub struct FindOrganizationsArgs {
    #[schemars(
        description = "Search text matched against organization label, abbreviation, latin name, VAT number and uid. Greek accents and case are ignored."
    )]
    pub query: String,
    #[serde(default)]
    #[schemars(description = "Filter by organization status. Defaults to active.")]
    #[schemars(with = "OrgStatus")]
    pub status: Option<OrgStatus>,
    #[serde(default)]
    #[schemars(
        description = "Filter by organization category dictionary value, e.g. MUNICIPALITY."
    )]
    #[schemars(with = "String")]
    pub category: Option<String>,
    #[serde(default)]
    #[schemars(
        description = "Maximum results, 1-50. Defaults to 10.",
        schema_with = "crate::schema::uint"
    )]
    pub limit: Option<u32>,
}

#[derive(Debug, Clone, Deserialize, JsonSchema)]
pub struct OrgUidArgs {
    #[schemars(description = "Organization uid or latin name, e.g. '30' or 'min-interior'.")]
    pub uid: String,
}

#[derive(Debug, Clone, Copy, Deserialize, Serialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
#[schemars(rename_all = "snake_case")]
pub enum UnitsScope {
    Children,
    All,
}

impl UnitsScope {
    fn as_str(self) -> &'static str {
        match self {
            Self::Children => "children",
            Self::All => "all",
        }
    }
}

#[derive(Debug, Clone, Deserialize, JsonSchema)]
pub struct ListUnitsArgs {
    #[schemars(description = "Organization uid or latin name.")]
    pub org: String,
    #[serde(default)]
    #[schemars(
        description = "children = only units directly under the organization, all = every descendant unit. Defaults to all."
    )]
    #[schemars(with = "UnitsScope")]
    pub descendants: Option<UnitsScope>,
    #[serde(default)]
    #[schemars(description = "Unit status: active (default), inactive, or all.")]
    #[schemars(with = "String")]
    pub status: Option<String>,
}

#[derive(Debug, Clone, Deserialize, JsonSchema)]
pub struct ListSignersArgs {
    #[schemars(description = "Organization uid or latin name.")]
    pub org: String,
    #[serde(default)]
    #[schemars(description = "Signer status: active (default) or all.")]
    #[schemars(with = "String")]
    pub status: Option<String>,
}

#[derive(Debug, Clone, Deserialize, JsonSchema)]
pub struct ListPositionsArgs {
    #[serde(default)]
    #[schemars(description = "Filter by organization category, e.g. MINISTRY. Optional.")]
    #[schemars(with = "String")]
    pub org_category: Option<String>,
}

#[derive(Debug, Clone, Deserialize, JsonSchema)]
pub struct DictionaryUidArgs {
    #[schemars(description = "Dictionary uid from list_dictionaries, e.g. 'FEKTYPES'.")]
    pub uid: String,
}

#[derive(Debug, Clone, Deserialize, JsonSchema)]
pub struct EmptyArgs {}

// ---------------------------------------------------------------------------
// Output wrappers
// ---------------------------------------------------------------------------

#[derive(Debug, Clone, Serialize, JsonSchema)]
pub struct DecisionTypesOutput {
    #[schemars(schema_with = "crate::schema::uint")]
    pub count: usize,
    pub types: Vec<DecisionTypeSummary>,
}

#[derive(Debug, Clone, Serialize, JsonSchema)]
pub struct UnitsOutput {
    pub org: String,
    #[schemars(schema_with = "crate::schema::uint")]
    pub count: usize,
    pub units: Vec<UnitSummary>,
}

#[derive(Debug, Clone, Serialize, JsonSchema)]
pub struct SignersOutput {
    pub org: String,
    #[schemars(schema_with = "crate::schema::uint")]
    pub count: usize,
    pub signers: Vec<SignerSummary>,
}

#[derive(Debug, Clone, Serialize, JsonSchema)]
pub struct PositionsOutput {
    #[schemars(schema_with = "crate::schema::uint")]
    pub count: usize,
    pub positions: Vec<PositionSummary>,
}

#[derive(Debug, Clone, Serialize, JsonSchema)]
pub struct DictionariesOutput {
    #[schemars(schema_with = "crate::schema::uint")]
    pub count: usize,
    pub dictionaries: Vec<DictionaryRefSummary>,
}

// ---------------------------------------------------------------------------
// Helpers
// ---------------------------------------------------------------------------

fn invalid(message: impl Into<String>) -> ErrorData {
    ErrorData::invalid_params(message.into(), None)
}

fn ada_arg(ada: &str) -> Result<String, ErrorData> {
    normalize_ada(ada).map_err(invalid)
}

fn page_size(size: Option<u32>) -> u32 {
    size.unwrap_or(DEFAULT_PAGE_SIZE).clamp(1, MAX_PAGE_SIZE)
}

fn push_text(query: &mut Vec<(&'static str, String)>, key: &'static str, value: Option<String>) {
    if let Some(text) = value
        .map(|v| v.trim().to_string())
        .filter(|v| !v.is_empty())
    {
        query.push((key, text));
    }
}

fn join_multi(values: &[String]) -> Option<String> {
    let joined: Vec<&str> = values
        .iter()
        .map(|v| v.trim())
        .filter(|v| !v.is_empty())
        .collect();
    (!joined.is_empty()).then(|| joined.join(";"))
}

fn push_multi(query: &mut Vec<(&'static str, String)>, key: &'static str, values: &[String]) {
    if let Some(joined) = join_multi(values) {
        query.push((key, joined));
    }
}

fn push_date(
    query: &mut Vec<(&'static str, String)>,
    key: &'static str,
    value: Option<String>,
) -> Result<(), ErrorData> {
    match value
        .map(|v| v.trim().to_string())
        .filter(|v| !v.is_empty())
    {
        Some(raw) => {
            let valid = validate_date(key, &raw).map_err(invalid)?;
            query.push((key, valid));
            Ok(())
        }
        None => Ok(()),
    }
}

fn push_paging(query: &mut Vec<(&'static str, String)>, page: Option<u32>, size: Option<u32>) {
    query.push(("page", page.unwrap_or(0).to_string()));
    query.push(("size", page_size(size).to_string()));
}

fn cleaned(value: Option<String>) -> Option<String> {
    value
        .map(|v| v.trim().to_string())
        .filter(|v| !v.is_empty())
}

/// Lower score means a better match. `None` means no match at all.
fn organization_score(org: &Organization, needle: &str) -> Option<u8> {
    let identifiers = [Some(org.uid.as_str()), org.vat_number.as_deref()];
    if identifiers
        .into_iter()
        .flatten()
        .any(|value| fold_greek(value) == needle)
    {
        return Some(0);
    }
    let fields: Vec<String> = [
        org.label.as_deref(),
        org.abbreviation.as_deref(),
        org.latin_name.as_deref(),
        org.vat_number.as_deref(),
        Some(org.uid.as_str()),
    ]
    .into_iter()
    .flatten()
    .map(fold_greek)
    .collect();
    if fields.iter().any(|field| field.starts_with(needle)) {
        return Some(1);
    }
    if fields.iter().any(|field| field.contains(needle)) {
        return Some(2);
    }
    None
}

/// Remove characters that would break out of a Lucene quoted value and
/// collapse whitespace. Returns `None` when nothing meaningful is left.
fn sanitize_term(value: &str) -> Option<String> {
    let cleaned: String = value.chars().filter(|c| *c != '"' && *c != '\\').collect();
    let collapsed = cleaned.split_whitespace().collect::<Vec<_>>().join(" ");
    (!collapsed.is_empty()).then_some(collapsed)
}

/// Build `field:"value"` for one value or `(field:"a" OR field:"b")` for many.
fn field_clause(field: &str, values: &[String]) -> Option<String> {
    let parts: Vec<String> = values
        .iter()
        .filter_map(|value| sanitize_term(value))
        .map(|value| format!("{field}:\"{value}\""))
        .collect();
    match parts.len() {
        0 => None,
        1 => Some(parts[0].clone()),
        _ => Some(format!("({})", parts.join(" OR "))),
    }
}

fn text_clause(field: &str, value: Option<String>) -> Option<String> {
    cleaned(value)
        .and_then(|value| sanitize_term(&value))
        .map(|value| format!("{field}:\"{value}\""))
}

fn parse_date_arg(field: &str, value: Option<String>) -> Result<Option<NaiveDate>, ErrorData> {
    match cleaned(value) {
        None => Ok(None),
        Some(raw) => NaiveDate::parse_from_str(&raw, "%Y-%m-%d")
            .map(Some)
            .map_err(|_| invalid(format!("invalid {field} '{raw}': expected YYYY-MM-DD"))),
    }
}

/// Number of days added to a single date bound so the range covers a full
/// 180-day window (the API's own search limit).
const DATE_WINDOW_OFFSET_DAYS: u64 = 179;

/// Build the `issueDate` range. Lucene needs both bounds, so a single bound
/// is expanded to a 180-day inclusive window.
fn issue_date_clause(
    from: Option<String>,
    to: Option<String>,
) -> Result<Option<String>, ErrorData> {
    let from = parse_date_arg("issue_date_from", from)?;
    let to = parse_date_arg("issue_date_to", to)?;
    let (start, end) = match (from, to) {
        (None, None) => return Ok(None),
        (Some(start), None) => (
            start,
            start
                .checked_add_days(Days::new(DATE_WINDOW_OFFSET_DAYS))
                .ok_or_else(|| invalid("issue_date_from is out of range"))?,
        ),
        (None, Some(end)) => (
            end.checked_sub_days(Days::new(DATE_WINDOW_OFFSET_DAYS))
                .ok_or_else(|| invalid("issue_date_to is out of range"))?,
            end,
        ),
        (Some(start), Some(end)) => {
            if end < start {
                return Err(invalid("issue_date_to must not be before issue_date_from"));
            }
            (start, end)
        }
    };
    Ok(Some(format!(
        "issueDate:[DT({start}T00:00:00) TO DT({end}T23:59:59)]"
    )))
}

fn amount_clause(from: Option<f64>, to: Option<f64>) -> Result<Option<String>, ErrorData> {
    if from.is_some_and(|value| !value.is_finite()) || to.is_some_and(|value| !value.is_finite()) {
        return Err(invalid("amount bounds must be finite numbers"));
    }
    match (from, to) {
        (None, None) => Ok(None),
        (Some(min), Some(max)) if min <= max => Ok(Some(format!("amount:[{min} TO {max}]"))),
        (Some(_), Some(_)) => Err(invalid("amount_to must not be less than amount_from")),
        _ => Err(invalid(
            "provide both amount_from and amount_to, or neither",
        )),
    }
}

/// Turn structured filters (and an optional raw Lucene query) into the `q`
/// parameter of `/search/advanced`.
fn build_advanced_query(args: &AdvancedSearchArgs) -> Result<String, ErrorData> {
    let clauses: Vec<String> = [
        field_clause("decisionTypeUid", &args.decision_type),
        field_clause("organizationUid", &args.org),
        field_clause("receiverAFM", &args.receiver_afm),
        field_clause("giverAFM", &args.giver_afm),
        field_clause("cpv", &args.cpv),
        text_clause("content", args.text.clone()),
        text_clause("subject", args.subject.clone()),
        issue_date_clause(args.issue_date_from.clone(), args.issue_date_to.clone())?,
        amount_clause(args.amount_from, args.amount_to)?,
    ]
    .into_iter()
    .flatten()
    .collect();

    let raw = cleaned(args.q.clone());
    match (raw, clauses.is_empty()) {
        (Some(raw), true) => Ok(raw),
        (Some(raw), false) => Ok(format!("({raw}) AND {}", clauses.join(" AND "))),
        (None, true) => Err(invalid(
            "provide at least one of text, subject, decision_type, org, receiver_afm, giver_afm, cpv, issue_date_from/to, amount_from/to, or a raw q",
        )),
        (None, false) => Ok(clauses.join(" AND ")),
    }
}

// ---------------------------------------------------------------------------
// Tools
// ---------------------------------------------------------------------------
#[tool_router(vis = "pub(crate)")]
impl DiavgeiaServer {
    #[tool(
        name = "search_decisions",
        description = "Search Diavgeia decisions (πράξεις) by named criteria: ADA, subject, protocol number, free text, organization, unit, signer, decision type, thematic tag, dates and status. Dates are YYYY-MM-DD. Returns compact rows plus the total count; use page (0-based) and size (max 500) to paginate. The API implicitly limits date criteria to about 180 days, so narrow ranges by date or page through results."
    )]
    pub(crate) async fn search_decisions(
        &self,
        Parameters(args): Parameters<SearchDecisionsArgs>,
    ) -> Result<Json<SearchOutput>, ToolError> {
        let mut query: Vec<(&'static str, String)> = Vec::new();
        if let Some(ada) = cleaned(args.ada) {
            query.push(("ada", ada_arg(&ada)?));
        }
        push_text(&mut query, "subject", args.subject);
        push_text(&mut query, "protocol", args.protocol);
        push_text(&mut query, "term", args.term);
        push_multi(&mut query, "org", &args.org);
        push_multi(&mut query, "unit", &args.unit);
        push_multi(&mut query, "signer", &args.signer);
        push_multi(&mut query, "type", &args.decision_type);
        push_multi(&mut query, "tag", &args.tag);
        push_date(&mut query, "from_date", args.from_date)?;
        push_date(&mut query, "to_date", args.to_date)?;
        push_date(&mut query, "from_issue_date", args.from_issue_date)?;
        push_date(&mut query, "to_issue_date", args.to_issue_date)?;
        if let Some(status) = args.status {
            query.push(("status", status.as_str().to_string()));
        }
        if let Some(sort) = args.sort {
            query.push(("sort", sort.as_str().to_string()));
        }
        push_paging(&mut query, args.page, args.size);

        let response: SearchResponse = self.client.get_json(&["search"], &query).await?;
        Ok(Json(SearchOutput::from_response(response)))
    }

    #[tool(
        name = "advanced_search",
        description = "Search Diavgeia decisions with structured filters combined with AND: full-text in documents (text), subject words (subject), decision types, organizations, payer/payee VAT numbers (receiver_afm, giver_afm), CPV codes, issue date range and an amount range. Pass plain values in plain fields, never Lucene syntax. Dates are plain YYYY-MM-DD. The raw Lucene parameter q is only a last resort for exotic queries; keep it a valid JSON string. Without an issue-date filter the API searches only the last 180 days, and ranges wider than 180 days are silently clamped. Returns compact rows plus total count; paginate with page and size (max 500)."
    )]
    pub(crate) async fn advanced_search(
        &self,
        Parameters(args): Parameters<AdvancedSearchArgs>,
    ) -> Result<Json<SearchOutput>, ToolError> {
        let q = build_advanced_query(&args)?;
        let mut query: Vec<(&'static str, String)> = vec![("q", q)];
        push_paging(&mut query, args.page, args.size);

        let response: SearchResponse = self
            .client
            .get_json(&["search", "advanced"], &query)
            .await?;
        Ok(Json(SearchOutput::from_response(response)))
    }

    #[tool(
        name = "get_decision",
        description = "Fetch one Diavgeia decision by its ADA (Αριθμός Διαδικτυακής Ανάρτησης), e.g. 'ΡΒΠΕ7ΛΞ-Ν1Ζ'. Returns subject, dates, organization/unit/signer/type identifiers, status and the document PDF URL. Set include_extra_fields=true to get the type-specific extraFieldValues (amounts, AFMs, related decisions, etc.)."
    )]
    pub(crate) async fn get_decision(
        &self,
        Parameters(args): Parameters<GetDecisionArgs>,
    ) -> Result<Json<DecisionDetail>, ToolError> {
        let ada = ada_arg(&args.ada)?;
        let decision: Decision = self.client.get_json(&["decisions", &ada], &[]).await?;
        Ok(Json(
            decision.detail(args.include_extra_fields.unwrap_or(false)),
        ))
    }

    #[tool(
        name = "get_decision_history",
        description = "Fetch the version history (corrections, revocations) of a published decision by ADA."
    )]
    pub(crate) async fn get_decision_history(
        &self,
        Parameters(args): Parameters<AdaArgs>,
    ) -> Result<Json<DecisionHistoryOutput>, ToolError> {
        let ada = ada_arg(&args.ada)?;
        let log: VersionLog = self
            .client
            .get_json(&["decisions", &ada, "versionlog"], &[])
            .await?;
        Ok(Json(DecisionHistoryOutput::from(log)))
    }

    #[tool(
        name = "get_decision_types",
        description = "List Diavgeia decision types (είδη πράξεων) with uid and label. By default only types that can actually be used in decisions are returned; set include_categories=true to include category nodes."
    )]
    pub(crate) async fn get_decision_types(
        &self,
        Parameters(args): Parameters<DecisionTypesArgs>,
    ) -> Result<Json<DecisionTypesOutput>, ToolError> {
        let types = self.types().await?;
        let include_categories = args.include_categories.unwrap_or(false);
        let filtered: Vec<DecisionTypeSummary> = types
            .iter()
            .filter(|t| include_categories || t.allowed_in_decisions.unwrap_or(true))
            .cloned()
            .map(DecisionTypeSummary::from)
            .collect();
        Ok(Json(DecisionTypesOutput {
            count: filtered.len(),
            types: filtered,
        }))
    }

    #[tool(
        name = "get_decision_type_details",
        description = "Fetch the detailed definition of a decision type: its extra fields (with labels, types, validation rules, allowed dictionaries and search terms) and nested fields. Useful before interpreting extraFieldValues of a decision."
    )]
    pub(crate) async fn get_decision_type_details(
        &self,
        Parameters(args): Parameters<TypeUidArgs>,
    ) -> Result<Json<Value>, ToolError> {
        let uid = args.uid.trim().to_string();
        if uid.is_empty() {
            return Err(invalid("uid must not be empty").into());
        }
        let details: Value = self
            .client
            .get_json(&["types", &uid, "details"], &[])
            .await?;
        Ok(Json(details))
    }

    #[tool(
        name = "get_search_terms",
        description = "List the fields usable in advanced_search queries with their Greek labels. Without arguments returns all terms; common_only=true returns the terms available for every decision type; type_uid returns only the terms specific to one decision type."
    )]
    pub(crate) async fn get_search_terms(
        &self,
        Parameters(args): Parameters<SearchTermsArgs>,
    ) -> Result<Json<TermsOutput>, ToolError> {
        let common_only = args.common_only.unwrap_or(false);
        let type_uid = cleaned(args.type_uid);
        if common_only && type_uid.is_some() {
            return Err(invalid("common_only and type_uid cannot be combined; choose one").into());
        }
        let terms = match (common_only, type_uid) {
            (true, _) => self.common_terms().await?,
            (false, Some(uid)) => {
                let response: TermsResponse =
                    self.client.get_json(&["types", &uid, "terms"], &[]).await?;
                return Ok(Json(TermsOutput::from(response)));
            }
            (false, None) => self.terms().await?,
        };
        Ok(Json(TermsOutput::from_terms((*terms).clone())))
    }

    #[tool(
        name = "find_organizations",
        description = "Find public bodies (organizations) by name, abbreviation, latin name, VAT number (ΑΦΜ) or uid. Greek accents and case are ignored. Returns at most 10 compact matches by default. Use the returned uid or latin name with the other organization tools and search filters."
    )]
    pub(crate) async fn find_organizations(
        &self,
        Parameters(args): Parameters<FindOrganizationsArgs>,
    ) -> Result<Json<OrganizationSearchOutput>, ToolError> {
        let query = args.query.trim().to_string();
        if query.is_empty() {
            return Err(invalid("query must not be empty").into());
        }
        let needle = fold_greek(&query);
        let status = args.status.map(OrgStatus::as_str);
        let category = cleaned(args.category);
        let orgs = self.organizations(status, category.as_deref()).await?;

        let mut scored: Vec<(u8, &Organization)> = orgs
            .iter()
            .filter_map(|org| organization_score(org, &needle).map(|score| (score, org)))
            .collect();
        scored.sort_by(|(score_a, org_a), (score_b, org_b)| {
            score_a
                .cmp(score_b)
                .then_with(|| org_a.label.cmp(&org_b.label))
        });
        let limit = args
            .limit
            .unwrap_or(DEFAULT_ORG_LIMIT)
            .clamp(1, MAX_ORG_LIMIT) as usize;
        let organizations: Vec<OrganizationSummary> = scored
            .into_iter()
            .take(limit)
            .map(|(_, org)| OrganizationSummary::from(org.clone()))
            .collect();
        Ok(Json(OrganizationSearchOutput {
            query,
            returned: organizations.len(),
            inspected: orgs.len(),
            organizations,
        }))
    }

    #[tool(
        name = "get_organization",
        description = "Fetch details of one public body by uid or latin name: label, abbreviation, VAT number, category, status, website and supervisor."
    )]
    pub(crate) async fn get_organization(
        &self,
        Parameters(args): Parameters<OrgUidArgs>,
    ) -> Result<Json<OrganizationDetail>, ToolError> {
        let uid = args.uid.trim().to_string();
        if uid.is_empty() {
            return Err(invalid("uid must not be empty").into());
        }
        let org: Organization = self.client.get_json(&["organizations", &uid], &[]).await?;
        Ok(Json(OrganizationDetail::from(org)))
    }

    #[tool(
        name = "list_org_units",
        description = "List the organizational units (οργανωτικές μονάδες) of a public body. Use the unit uid to filter search_decisions by unit."
    )]
    pub(crate) async fn list_org_units(
        &self,
        Parameters(args): Parameters<ListUnitsArgs>,
    ) -> Result<Json<UnitsOutput>, ToolError> {
        let org = args.org.trim().to_string();
        if org.is_empty() {
            return Err(invalid("org must not be empty").into());
        }
        let query = build_query([
            (
                "descendants",
                args.descendants.map(|scope| scope.as_str().to_string()),
            ),
            ("status", cleaned(args.status)),
        ]);
        let response: UnitsResponse = self
            .client
            .get_json(&["organizations", &org, "units"], &query)
            .await?;
        let units: Vec<UnitSummary> = response.units.into_iter().map(UnitSummary::from).collect();
        Ok(Json(UnitsOutput {
            org,
            count: units.len(),
            units,
        }))
    }

    #[tool(
        name = "list_org_signers",
        description = "List the signers (τελικοί υπογράφοντες) of a public body. Use the signer uid to filter search_decisions by signer."
    )]
    pub(crate) async fn list_org_signers(
        &self,
        Parameters(args): Parameters<ListSignersArgs>,
    ) -> Result<Json<SignersOutput>, ToolError> {
        let org = args.org.trim().to_string();
        if org.is_empty() {
            return Err(invalid("org must not be empty").into());
        }
        let query = build_query([("status", cleaned(args.status))]);
        let response: SignersResponse = self
            .client
            .get_json(&["organizations", &org, "signers"], &query)
            .await?;
        let signers: Vec<SignerSummary> = response
            .signers
            .into_iter()
            .map(SignerSummary::from)
            .collect();
        Ok(Json(SignersOutput {
            org,
            count: signers.len(),
            signers,
        }))
    }

    #[tool(
        name = "list_positions",
        description = "List organizational positions (οργανικές θέσεις) with uid and label, optionally filtered by organization category."
    )]
    pub(crate) async fn list_positions(
        &self,
        Parameters(args): Parameters<ListPositionsArgs>,
    ) -> Result<Json<PositionsOutput>, ToolError> {
        let query = build_query([("org_category", cleaned(args.org_category))]);
        let response: PositionsResponse = self.client.get_json(&["positions"], &query).await?;
        let positions: Vec<PositionSummary> = response
            .positions
            .into_iter()
            .map(PositionSummary::from)
            .collect();
        Ok(Json(PositionsOutput {
            count: positions.len(),
            positions,
        }))
    }

    #[tool(
        name = "list_dictionaries",
        description = "List the reference dictionaries of Diavgeia (e.g. FEKTYPES, CPV, CURRENCY, ORG_CATEGORY) with uid and label. Use get_dictionary to read the values of one."
    )]
    pub(crate) async fn list_dictionaries(
        &self,
        Parameters(_args): Parameters<EmptyArgs>,
    ) -> Result<Json<DictionariesOutput>, ToolError> {
        let dictionaries = self.dictionaries().await?;
        let items: Vec<DictionaryRefSummary> = dictionaries
            .iter()
            .cloned()
            .map(DictionaryRefSummary::from)
            .collect();
        Ok(Json(DictionariesOutput {
            count: items.len(),
            dictionaries: items,
        }))
    }

    #[tool(
        name = "get_dictionary",
        description = "Fetch the values (uid, label, parent) of one Diavgeia reference dictionary, e.g. FEKTYPES or CPV."
    )]
    pub(crate) async fn get_dictionary(
        &self,
        Parameters(args): Parameters<DictionaryUidArgs>,
    ) -> Result<Json<DictionaryValuesOutput>, ToolError> {
        let uid = args.uid.trim().to_string();
        if uid.is_empty() {
            return Err(invalid("uid must not be empty").into());
        }
        let values: DictionaryValues = self.client.get_json(&["dictionaries", &uid], &[]).await?;
        Ok(Json(DictionaryValuesOutput::from(values)))
    }
}

#[cfg(test)]
mod tests {
    use std::collections::HashMap;
    use std::sync::Arc;
    use std::time::Duration;

    use rmcp::model::ErrorCode;
    use wiremock::matchers::{method, path, path_regex};
    use wiremock::{Mock, MockServer, ResponseTemplate};

    use super::*;
    use crate::client::DiavgeiaClient;
    use crate::config::{Config, parse_base_url};

    async fn server_for(mock: &MockServer) -> DiavgeiaServer {
        let config = Config {
            base_url: parse_base_url(&mock.uri()).expect("mock base url"),
            timeout: Duration::from_secs(5),
            max_retries: 0,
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
        DiavgeiaServer::new(Arc::new(client))
    }

    pub(super) fn expect_invalid<T>(result: Result<T, ToolError>, context: &str) -> ErrorData {
        match result {
            Err(ToolError::Invalid(error)) => error,
            Err(ToolError::Api(error)) => {
                panic!("{context}: expected an invalid-params error, got API error: {error}")
            }
            Ok(_) => panic!("{context}: expected an error"),
        }
    }

    pub(super) fn empty_advanced_args() -> AdvancedSearchArgs {
        AdvancedSearchArgs {
            text: None,
            subject: None,
            decision_type: Vec::new(),
            org: Vec::new(),
            receiver_afm: Vec::new(),
            giver_afm: Vec::new(),
            cpv: Vec::new(),
            issue_date_from: None,
            issue_date_to: None,
            amount_from: None,
            amount_to: None,
            q: None,
            page: None,
            size: None,
        }
    }

    fn query_map(url: &url::Url) -> HashMap<String, String> {
        url.query_pairs()
            .map(|(k, v)| (k.into_owned(), v.into_owned()))
            .collect()
    }

    const DECISION_JSON: &str = r#"{
        "ada": "ΡΒΠΕ7ΛΞ-Ν1Ζ",
        "protocolNumber": "24886/4-08-2026",
        "subject": "ΣΥΜΒΑΣΗ ΚΑΚΑΒΙΑ 2026",
        "issueDate": 1785801600000,
        "organizationId": "5011",
        "signerIds": ["100002024"],
        "unitIds": ["100094702"],
        "decisionTypeId": "Γ.3.4",
        "thematicCategoryIds": ["56"],
        "extraFieldValues": {"documentType": "ΠΡΑΞΗ"},
        "privateData": false,
        "publishTimestamp": 1785834073973,
        "submissionTimestamp": 1785834073973,
        "versionId": "925a972e",
        "status": "PUBLISHED",
        "url": "https://diavgeia.gov.gr/luminapi/api/decisions/ΡΒΠΕ7ΛΞ-Ν1Ζ",
        "documentUrl": "https://diavgeia.gov.gr/doc/ΡΒΠΕ7ΛΞ-Ν1Ζ",
        "correctedVersionId": null
    }"#;

    #[tokio::test]
    async fn search_builds_query_and_shapes_results() {
        let mock = MockServer::start().await;
        Mock::given(method("GET"))
            .and(path("/search"))
            .respond_with(ResponseTemplate::new(200).set_body_raw(
                r#"{
                    "decisions": [{
                        "ada": "ΨΘ82ΩΡΦ-7ΑΙ",
                        "subject": "Θέμα",
                        "issueDate": 1785801600000,
                        "organizationId": "30",
                        "decisionTypeId": "Δ.1",
                        "status": "PUBLISHED",
                        "documentUrl": "https://diavgeia.gov.gr/doc/ΨΘ82ΩΡΦ-7ΑΙ",
                        "publishTimestamp": 1785834073973,
                        "extraFieldValues": {"ignored": true}
                    }],
                    "info": {"query": "ada:\"ΨΘ82ΩΡΦ-7ΑΙ\"", "page": 0, "size": 2, "actualSize": 1, "total": 1}
                }"#,
                "application/json",
            ))
            .mount(&mock)
            .await;

        let server = server_for(&mock).await;
        let output = server
            .search_decisions(Parameters(SearchDecisionsArgs {
                ada: Some("ψθ82ωρφ-7αι".to_string()),
                subject: None,
                protocol: None,
                term: Some("προϋπολογισμού".to_string()),
                org: vec!["30".to_string(), "31".to_string()],
                unit: Vec::new(),
                signer: Vec::new(),
                decision_type: vec!["Δ.1".to_string()],
                tag: Vec::new(),
                from_date: None,
                to_date: None,
                from_issue_date: Some("2026-01-01".to_string()),
                to_issue_date: None,
                status: Some(SearchStatus::Published),
                page: None,
                size: Some(2),
                sort: Some(SortOrder::Relative),
            }))
            .await
            .expect("search succeeds")
            .0;

        assert_eq!(output.total, Some(1));
        assert_eq!(output.returned, 1);
        assert_eq!(output.decisions[0].ada, "ΨΘ82ΩΡΦ-7ΑΙ");
        assert_eq!(
            output.decisions[0].issue_date.as_deref(),
            Some("2026-08-04")
        );
        assert_eq!(
            output.decisions[0].publish_date.as_deref(),
            Some("2026-08-04")
        );

        let requests = mock.received_requests().await.expect("requests recorded");
        assert_eq!(requests.len(), 1);
        let query = query_map(&requests[0].url);
        assert_eq!(query.get("ada").map(String::as_str), Some("ΨΘ82ΩΡΦ-7ΑΙ"));
        assert_eq!(
            query.get("term").map(String::as_str),
            Some("προϋπολογισμού")
        );
        assert_eq!(query.get("org").map(String::as_str), Some("30;31"));
        assert_eq!(query.get("type").map(String::as_str), Some("Δ.1"));
        assert_eq!(query.get("status").map(String::as_str), Some("published"));
        assert_eq!(query.get("sort").map(String::as_str), Some("relative"));
        assert_eq!(query.get("page").map(String::as_str), Some("0"));
        assert_eq!(query.get("size").map(String::as_str), Some("2"));
        assert_eq!(
            query.get("from_issue_date").map(String::as_str),
            Some("2026-01-01")
        );
    }

    #[tokio::test]
    async fn search_rejects_bad_dates_and_adas_without_calling_api() {
        let mock = MockServer::start().await;
        let server = server_for(&mock).await;

        let bad_date = expect_invalid(
            server
                .search_decisions(Parameters(SearchDecisionsArgs {
                    ada: None,
                    subject: None,
                    protocol: None,
                    term: None,
                    org: Vec::new(),
                    unit: Vec::new(),
                    signer: Vec::new(),
                    decision_type: Vec::new(),
                    tag: Vec::new(),
                    from_date: None,
                    to_date: None,
                    from_issue_date: Some("01/01/2026".to_string()),
                    to_issue_date: None,
                    status: None,
                    page: None,
                    size: None,
                    sort: None,
                }))
                .await,
            "bad date is rejected",
        );
        assert_eq!(bad_date.code, ErrorCode::INVALID_PARAMS);
        assert!(bad_date.message.contains("YYYY-MM-DD"));

        let bad_ada = expect_invalid(
            server
                .get_decision(Parameters(GetDecisionArgs {
                    ada: "not-an-ada".to_string(),
                    include_extra_fields: None,
                }))
                .await,
            "bad ADA is rejected",
        );
        assert_eq!(bad_ada.code, ErrorCode::INVALID_PARAMS);

        let empty_query = expect_invalid(
            server
                .advanced_search(Parameters(AdvancedSearchArgs {
                    q: Some("   ".to_string()),
                    ..empty_advanced_args()
                }))
                .await,
            "empty query is rejected",
        );
        assert_eq!(empty_query.code, ErrorCode::INVALID_PARAMS);

        assert!(mock.received_requests().await.expect("requests").is_empty());
    }

    #[tokio::test]
    async fn get_decision_controls_extra_fields() {
        let mock = MockServer::start().await;
        Mock::given(method("GET"))
            .and(path_regex(r"^/decisions/[^/]+$"))
            .respond_with(
                ResponseTemplate::new(200).set_body_raw(DECISION_JSON, "application/json"),
            )
            .mount(&mock)
            .await;

        let server = server_for(&mock).await;
        let compact = server
            .get_decision(Parameters(GetDecisionArgs {
                ada: "ρβπε7λξ-ν1ζ".to_string(),
                include_extra_fields: None,
            }))
            .await
            .expect("compact decision")
            .0;
        assert_eq!(compact.ada, "ΡΒΠΕ7ΛΞ-Ν1Ζ");
        assert!(compact.extra_field_values.is_none());
        assert_eq!(compact.issue_date.as_deref(), Some("2026-08-04"));

        let full = server
            .get_decision(Parameters(GetDecisionArgs {
                ada: "ΡΒΠΕ7ΛΞ-Ν1Ζ".to_string(),
                include_extra_fields: Some(true),
            }))
            .await
            .expect("full decision")
            .0;
        assert_eq!(
            full.extra_field_values
                .as_ref()
                .and_then(|v| v.get("documentType"))
                .and_then(Value::as_str),
            Some("ΠΡΑΞΗ")
        );
    }

    #[tokio::test]
    async fn upstream_errors_are_tool_errors_not_protocol_errors() {
        let mock = MockServer::start().await;
        Mock::given(method("GET"))
            .and(path_regex(r"^/decisions/.+"))
            .respond_with(ResponseTemplate::new(404).set_body_raw(
                r#"{"description":"Resource not found","user":null,"errors":[{"errorCode":null,"errorMessage":null}],"exception":"ResourceNotFoundException"}"#,
                "application/json",
            ))
            .mount(&mock)
            .await;

        let server = server_for(&mock).await;
        let result = server
            .get_decision(Parameters(GetDecisionArgs {
                ada: "ΨΘ82ΩΡΦ-7ΑΙ".to_string(),
                include_extra_fields: None,
            }))
            .await;
        let error = match result {
            Err(ToolError::Api(error)) => error,
            Err(ToolError::Invalid(error)) => {
                panic!("expected API error, got invalid params: {error:?}")
            }
            Ok(_) => panic!("expected an error"),
        };
        assert_eq!(error.status(), Some(reqwest::StatusCode::NOT_FOUND));
        assert!(error.to_string().contains("Resource not found"));

        // Upstream failures become a tool result with isError=true, so the
        // model can read the reason instead of seeing a protocol failure.
        let response = ToolError::Api(error)
            .into_call_tool_result()
            .expect("tool error converts to a result");
        let CallToolResponse::Complete(result) = response else {
            panic!("expected a complete tool result");
        };
        assert_eq!(result.is_error, Some(true));
        assert!(result.content.iter().any(|block| match block {
            ContentBlock::Text(text) => text.text.contains("Resource not found"),
            _ => false,
        }));
    }

    #[test]
    fn validation_errors_are_reported_as_tool_error_results() {
        let response = ToolError::Invalid(invalid("invalid from_issue_date: expected YYYY-MM-DD"))
            .into_call_tool_result()
            .expect("validation errors are tool results, not protocol errors");
        let CallToolResponse::Complete(result) = response else {
            panic!("expected a complete tool result");
        };
        assert_eq!(result.is_error, Some(true));
        assert!(result.content.iter().any(|block| match block {
            ContentBlock::Text(text) => text.text.contains("expected YYYY-MM-DD"),
            _ => false,
        }));
    }

    #[tokio::test]
    async fn find_organizations_folds_accents_and_caches_list() {
        let mock = MockServer::start().await;
        Mock::given(method("GET"))
            .and(path("/organizations"))
            .respond_with(ResponseTemplate::new(200).set_body_raw(
                r#"{"organizations": [
                    {"uid": "6013", "label": "ΔΗΜΟΣ ΑΘΗΝΑΙΩΝ", "abbreviation": null, "latinName": "municipality_of_athens", "status": "active", "category": "MUNICIPALITY", "vatNumber": "090025537", "supervisorLabel": "ΠΕΡΙΦΕΡΕΙΑ ΑΤΤΙΚΗΣ"},
                    {"uid": "50471", "label": "ΔΗΜΟΣ ΑΘΗΝΑΙΩΝ ΑΝΑΠΤΥΞΙΑΚΗ", "latinName": "daem", "status": "active", "category": "COMPANYSA", "vatNumber": "090033107"},
                    {"uid": "30", "label": "ΥΠΟΥΡΓΕΙΟ ΕΣΩΤΕΡΙΚΩΝ", "latinName": "min-interior", "status": "active", "category": "MINISTRY", "vatNumber": null}
                ]}"#,
                "application/json",
            ))
            .expect(1)
            .mount(&mock)
            .await;

        let server = server_for(&mock).await;
        let by_name = server
            .find_organizations(Parameters(FindOrganizationsArgs {
                query: "δημος αθηναιων".to_string(),
                status: None,
                category: None,
                limit: Some(1),
            }))
            .await
            .expect("org search")
            .0;
        assert_eq!(by_name.inspected, 3);
        assert_eq!(by_name.returned, 1);
        assert_eq!(by_name.organizations[0].uid, "6013");

        let by_vat = server
            .find_organizations(Parameters(FindOrganizationsArgs {
                query: "090033107".to_string(),
                status: None,
                category: None,
                limit: None,
            }))
            .await
            .expect("org search by vat")
            .0;
        assert_eq!(by_vat.organizations[0].uid, "50471");

        // Second call must be served from the cache: the mock expects one hit.
        let requests = mock.received_requests().await.expect("requests");
        assert_eq!(requests.len(), 1);
    }

    #[tokio::test]
    async fn search_terms_validates_conflicting_arguments() {
        let mock = MockServer::start().await;
        let server = server_for(&mock).await;
        let error = expect_invalid(
            server
                .get_search_terms(Parameters(SearchTermsArgs {
                    common_only: Some(true),
                    type_uid: Some("Δ.1".to_string()),
                }))
                .await,
            "conflicting flags rejected",
        );
        assert_eq!(error.code, ErrorCode::INVALID_PARAMS);
        assert!(mock.received_requests().await.expect("requests").is_empty());
    }

    #[tokio::test]
    async fn type_specific_terms_use_types_terms_endpoint() {
        let mock = MockServer::start().await;
        Mock::given(method("GET"))
            .and(path_regex(r"^/types/[^/]+/terms$"))
            .respond_with(ResponseTemplate::new(200).set_body_raw(
                r#"{"terms": [{"term": "amount", "label": "Αξία"}, {"term": "cpv", "label": "CPV"}]}"#,
                "application/json",
            ))
            .expect(1)
            .mount(&mock)
            .await;
        let server = server_for(&mock).await;
        let terms = server
            .get_search_terms(Parameters(SearchTermsArgs {
                common_only: None,
                type_uid: Some("Δ.1".to_string()),
            }))
            .await
            .expect("type terms")
            .0;
        assert_eq!(terms.count, 2);
        let requests = mock.received_requests().await.expect("requests");
        assert!(requests[0].url.path().ends_with("/types/%CE%94.1/terms"));
    }

    #[tokio::test]
    async fn advanced_search_sends_built_query() {
        let mock = MockServer::start().await;
        Mock::given(method("GET"))
            .and(path("/search/advanced"))
            .respond_with(ResponseTemplate::new(200).set_body_raw(
                r#"{"decisions": [], "info": {"query": "built", "page": 0, "size": 3, "actualSize": 0, "total": 0}}"#,
                "application/json",
            ))
            .mount(&mock)
            .await;
        let server = server_for(&mock).await;
        let output = server
            .advanced_search(Parameters(AdvancedSearchArgs {
                decision_type: vec!["Δ.1".to_string()],
                receiver_afm: vec!["118633908".to_string()],
                issue_date_from: Some("2026-12-01".to_string()),
                issue_date_to: Some("2026-12-10".to_string()),
                size: Some(3),
                ..empty_advanced_args()
            }))
            .await
            .expect("advanced search")
            .0;
        assert_eq!(output.returned, 0);
        assert_eq!(output.total, Some(0));

        let requests = mock.received_requests().await.expect("requests");
        let query = query_map(&requests[0].url);
        assert_eq!(
            query.get("q").map(String::as_str),
            Some(
                r#"decisionTypeUid:"Δ.1" AND receiverAFM:"118633908" AND issueDate:[DT(2026-12-01T00:00:00) TO DT(2026-12-10T23:59:59)]"#
            )
        );
        assert_eq!(query.get("page").map(String::as_str), Some("0"));
        assert_eq!(query.get("size").map(String::as_str), Some("3"));
    }

    #[tokio::test]
    async fn version_log_is_shaped() {
        let mock = MockServer::start().await;
        Mock::given(method("GET"))
            .and(path_regex(r"^/decisions/.+/versionlog$"))
            .respond_with(ResponseTemplate::new(200).set_body_raw(
                r#"{"ada": "Ω5ΛΥΧ-66Μ", "organizationId": "31", "versions": [{"versionId": "v1", "creator": "31_151", "versionTimestamp": 1406528631228, "description": null, "status": "PUBLISHED", "correctedVersionId": null}]}"#,
                "application/json",
            ))
            .mount(&mock)
            .await;
        let server = server_for(&mock).await;
        let history = server
            .get_decision_history(Parameters(AdaArgs {
                ada: "ω5λυχ-66μ".to_string(),
            }))
            .await
            .expect("history")
            .0;
        assert_eq!(history.ada.as_deref(), Some("Ω5ΛΥΧ-66Μ"));
        assert_eq!(history.versions.len(), 1);
        assert_eq!(
            history.versions[0].version_timestamp.as_deref(),
            Some("2014-07-28T06:23:51Z")
        );
    }

    #[tokio::test]
    async fn terms_are_cached_between_calls() {
        let mock = MockServer::start().await;
        Mock::given(method("GET"))
            .and(path("/search/terms/common"))
            .respond_with(ResponseTemplate::new(200).set_body_raw(
                r#"{"terms": [{"term": "ada", "label": "ΑΔΑ"}, {"term": "issueDate", "label": "Ημ/νία έκδοσης"}]}"#,
                "application/json",
            ))
            .expect(1)
            .mount(&mock)
            .await;
        let server = server_for(&mock).await;
        let first = server
            .get_search_terms(Parameters(SearchTermsArgs {
                common_only: Some(true),
                type_uid: None,
            }))
            .await
            .expect("terms")
            .0;
        let second = server
            .get_search_terms(Parameters(SearchTermsArgs {
                common_only: Some(true),
                type_uid: None,
            }))
            .await
            .expect("terms again")
            .0;
        assert_eq!(first.count, 2);
        assert_eq!(second.count, 2);
        assert_eq!(mock.received_requests().await.expect("requests").len(), 1);
    }
}

#[cfg(test)]
mod argument_tests {
    use super::*;
    use crate::tools::tests::empty_advanced_args;

    fn empty_search_args() -> SearchDecisionsArgs {
        SearchDecisionsArgs {
            ada: None,
            subject: None,
            protocol: None,
            term: None,
            org: Vec::new(),
            unit: Vec::new(),
            signer: Vec::new(),
            decision_type: Vec::new(),
            tag: Vec::new(),
            from_date: None,
            to_date: None,
            from_issue_date: None,
            to_issue_date: None,
            status: None,
            page: None,
            size: None,
            sort: None,
        }
    }

    #[test]
    fn multi_value_filters_accept_scalars_arrays_and_numbers() {
        let args: SearchDecisionsArgs = serde_json::from_value(serde_json::json!({
            "org": "6013",
            "unit": 81689,
            "decision_type": ["Δ.1", "Β.2.2"],
            "signer": ["100002024"],
            "term": "x"
        }))
        .expect("args should parse");
        assert_eq!(args.org, vec!["6013"]);
        assert_eq!(args.unit, vec!["81689"]);
        assert_eq!(args.decision_type, vec!["Δ.1", "Β.2.2"]);
        assert_eq!(args.signer, vec!["100002024"]);

        let args: SearchDecisionsArgs = serde_json::from_value(serde_json::json!({
            "org": ["6013", 6014],
            "decision_type": null
        }))
        .expect("mixed arrays should parse");
        assert_eq!(args.org, vec!["6013", "6014"]);
        assert!(args.decision_type.is_empty());

        assert!(
            serde_json::from_value::<SearchDecisionsArgs>(
                serde_json::json!({"org": {"bad": true}})
            )
            .is_err()
        );

        let defaults = empty_search_args();
        assert!(defaults.org.is_empty());
    }

    #[test]
    fn schemas_declare_string_or_array_and_no_nonstandard_formats() {
        let schema = serde_json::to_value(rmcp::schemars::schema_for!(SearchDecisionsArgs))
            .expect("schema json");
        assert!(schema["properties"]["org"]["oneOf"].is_array());
        assert_eq!(schema["properties"]["org"]["oneOf"][0]["type"], "string");

        let advanced = serde_json::to_value(rmcp::schemars::schema_for!(AdvancedSearchArgs))
            .expect("schema json");
        let text = advanced.to_string();
        for format in ["uint", "uint32", "uint64", "int64", "double", "float"] {
            assert!(
                !text.contains(&format!("\"format\":\"{format}\"")),
                "unexpected format {format} in advanced_search schema"
            );
        }
    }

    #[test]
    fn all_tool_schemas_are_portable() {
        fn collect(value: &Value, path: &str, problems: &mut Vec<String>) {
            match value {
                Value::Object(map) => {
                    if let Some(kind) = map.get("type") {
                        if kind.is_array() {
                            problems.push(format!("{path}: type is an array"));
                        }
                        if map.contains_key("format") {
                            problems.push(format!("{path}: has format"));
                        }
                    }
                    for (key, child) in map {
                        collect(child, &format!("{path}/{key}"), problems);
                    }
                }
                Value::Array(items) => {
                    for (index, child) in items.iter().enumerate() {
                        collect(child, &format!("{path}/{index}"), problems);
                    }
                }
                _ => {}
            }
        }

        let schemas: Vec<(&str, Value)> = vec![
            (
                "SearchDecisionsArgs",
                serde_json::to_value(rmcp::schemars::schema_for!(SearchDecisionsArgs)).unwrap(),
            ),
            (
                "AdvancedSearchArgs",
                serde_json::to_value(rmcp::schemars::schema_for!(AdvancedSearchArgs)).unwrap(),
            ),
            (
                "GetDecisionArgs",
                serde_json::to_value(rmcp::schemars::schema_for!(GetDecisionArgs)).unwrap(),
            ),
            (
                "AdaArgs",
                serde_json::to_value(rmcp::schemars::schema_for!(AdaArgs)).unwrap(),
            ),
            (
                "DecisionTypesArgs",
                serde_json::to_value(rmcp::schemars::schema_for!(DecisionTypesArgs)).unwrap(),
            ),
            (
                "TypeUidArgs",
                serde_json::to_value(rmcp::schemars::schema_for!(TypeUidArgs)).unwrap(),
            ),
            (
                "SearchTermsArgs",
                serde_json::to_value(rmcp::schemars::schema_for!(SearchTermsArgs)).unwrap(),
            ),
            (
                "FindOrganizationsArgs",
                serde_json::to_value(rmcp::schemars::schema_for!(FindOrganizationsArgs)).unwrap(),
            ),
            (
                "OrgUidArgs",
                serde_json::to_value(rmcp::schemars::schema_for!(OrgUidArgs)).unwrap(),
            ),
            (
                "ListUnitsArgs",
                serde_json::to_value(rmcp::schemars::schema_for!(ListUnitsArgs)).unwrap(),
            ),
            (
                "ListSignersArgs",
                serde_json::to_value(rmcp::schemars::schema_for!(ListSignersArgs)).unwrap(),
            ),
            (
                "ListPositionsArgs",
                serde_json::to_value(rmcp::schemars::schema_for!(ListPositionsArgs)).unwrap(),
            ),
            (
                "DictionaryUidArgs",
                serde_json::to_value(rmcp::schemars::schema_for!(DictionaryUidArgs)).unwrap(),
            ),
            (
                "DecisionSummary",
                serde_json::to_value(rmcp::schemars::schema_for!(crate::models::DecisionSummary))
                    .unwrap(),
            ),
            (
                "SearchOutput",
                serde_json::to_value(rmcp::schemars::schema_for!(SearchOutput)).unwrap(),
            ),
            (
                "DecisionDetail",
                serde_json::to_value(rmcp::schemars::schema_for!(DecisionDetail)).unwrap(),
            ),
            (
                "DecisionHistoryOutput",
                serde_json::to_value(rmcp::schemars::schema_for!(DecisionHistoryOutput)).unwrap(),
            ),
            (
                "DecisionTypesOutput",
                serde_json::to_value(rmcp::schemars::schema_for!(DecisionTypesOutput)).unwrap(),
            ),
            (
                "TermsOutput",
                serde_json::to_value(rmcp::schemars::schema_for!(TermsOutput)).unwrap(),
            ),
            (
                "OrganizationSummary",
                serde_json::to_value(rmcp::schemars::schema_for!(OrganizationSummary)).unwrap(),
            ),
            (
                "OrganizationDetail",
                serde_json::to_value(rmcp::schemars::schema_for!(OrganizationDetail)).unwrap(),
            ),
            (
                "OrganizationSearchOutput",
                serde_json::to_value(rmcp::schemars::schema_for!(OrganizationSearchOutput))
                    .unwrap(),
            ),
            (
                "UnitsOutput",
                serde_json::to_value(rmcp::schemars::schema_for!(UnitsOutput)).unwrap(),
            ),
            (
                "SignersOutput",
                serde_json::to_value(rmcp::schemars::schema_for!(SignersOutput)).unwrap(),
            ),
            (
                "PositionsOutput",
                serde_json::to_value(rmcp::schemars::schema_for!(PositionsOutput)).unwrap(),
            ),
            (
                "DictionariesOutput",
                serde_json::to_value(rmcp::schemars::schema_for!(DictionariesOutput)).unwrap(),
            ),
            (
                "DictionaryValuesOutput",
                serde_json::to_value(rmcp::schemars::schema_for!(DictionaryValuesOutput)).unwrap(),
            ),
        ];
        let mut problems = Vec::new();
        for (name, schema) in &schemas {
            collect(schema, name, &mut problems);
        }
        assert!(
            problems.is_empty(),
            "non-portable schema parts: {problems:#?}"
        );
    }

    #[test]
    fn builds_structured_advanced_query() {
        let args = AdvancedSearchArgs {
            text: Some("προϋπολογισμός".to_string()),
            subject: Some("ΕΓΚΡΙΣΗ".to_string()),
            decision_type: vec!["Δ.1".to_string(), "Β.2.2".to_string()],
            org: vec!["6013".to_string()],
            receiver_afm: vec!["118633908".to_string()],
            giver_afm: Vec::new(),
            cpv: vec!["45000000".to_string()],
            issue_date_from: Some("2026-12-01".to_string()),
            issue_date_to: Some("2026-12-10".to_string()),
            amount_from: Some(500.0),
            amount_to: Some(1000.0),
            q: None,
            page: None,
            size: None,
        };
        let q = build_advanced_query(&args).expect("query");
        assert_eq!(
            q,
            r#"(decisionTypeUid:"Δ.1" OR decisionTypeUid:"Β.2.2") AND organizationUid:"6013" AND receiverAFM:"118633908" AND cpv:"45000000" AND content:"προϋπολογισμός" AND subject:"ΕΓΚΡΙΣΗ" AND issueDate:[DT(2026-12-01T00:00:00) TO DT(2026-12-10T23:59:59)] AND amount:[500 TO 1000]"#
        );
    }

    #[test]
    fn raw_query_combines_with_structured_filters() {
        let args = AdvancedSearchArgs {
            q: Some("amount:[10 TO 20]".to_string()),
            decision_type: vec!["Δ.1".to_string()],
            ..empty_advanced_args()
        };
        let q = build_advanced_query(&args).expect("query");
        assert_eq!(q, r#"(amount:[10 TO 20]) AND decisionTypeUid:"Δ.1""#);

        let raw_only = AdvancedSearchArgs {
            q: Some("amount:[10 TO 20]".to_string()),
            ..empty_advanced_args()
        };
        assert_eq!(
            build_advanced_query(&raw_only).expect("query"),
            "amount:[10 TO 20]"
        );
    }

    #[test]
    fn single_date_bound_expands_to_180_day_window() {
        let from_only = AdvancedSearchArgs {
            issue_date_from: Some("2026-01-01".to_string()),
            ..empty_advanced_args()
        };
        assert_eq!(
            build_advanced_query(&from_only).expect("query"),
            "issueDate:[DT(2026-01-01T00:00:00) TO DT(2026-06-29T23:59:59)]"
        );

        let to_only = AdvancedSearchArgs {
            issue_date_to: Some("2026-06-29".to_string()),
            ..empty_advanced_args()
        };
        assert_eq!(
            build_advanced_query(&to_only).expect("query"),
            "issueDate:[DT(2026-01-01T00:00:00) TO DT(2026-06-29T23:59:59)]"
        );
    }

    #[test]
    fn advanced_query_rejects_bad_input() {
        let no_filters = build_advanced_query(&empty_advanced_args()).expect_err("no filters");
        assert_eq!(no_filters.code, rmcp::model::ErrorCode::INVALID_PARAMS);

        let bad_date = AdvancedSearchArgs {
            issue_date_from: Some("01/01/2026".to_string()),
            ..empty_advanced_args()
        };
        assert!(build_advanced_query(&bad_date).is_err());

        let inverted_dates = AdvancedSearchArgs {
            issue_date_from: Some("2026-02-01".to_string()),
            issue_date_to: Some("2026-01-01".to_string()),
            ..empty_advanced_args()
        };
        assert!(build_advanced_query(&inverted_dates).is_err());

        let half_amount = AdvancedSearchArgs {
            amount_from: Some(100.0),
            ..empty_advanced_args()
        };
        assert!(build_advanced_query(&half_amount).is_err());

        let inverted_amount = AdvancedSearchArgs {
            amount_from: Some(200.0),
            amount_to: Some(100.0),
            ..empty_advanced_args()
        };
        assert!(build_advanced_query(&inverted_amount).is_err());
    }

    #[test]
    fn quotes_in_values_cannot_break_the_query() {
        let args = AdvancedSearchArgs {
            text: Some(r#"έγγραφο "ειδικό" \ test"#.to_string()),
            ..empty_advanced_args()
        };
        let q = build_advanced_query(&args).expect("query");
        assert_eq!(q, r#"content:"έγγραφο ειδικό test""#);
    }
}
