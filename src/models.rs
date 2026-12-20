use rmcp::schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::util::{ms_to_date, ms_to_timestamp};

// ---------------------------------------------------------------------------
// API response models
// ---------------------------------------------------------------------------

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Decision {
    #[serde(default)]
    pub ada: Option<String>,
    #[serde(default)]
    pub protocol_number: Option<String>,
    #[serde(default)]
    pub subject: Option<String>,
    #[serde(default)]
    pub issue_date: Option<i64>,
    #[serde(default)]
    pub organization_id: Option<String>,
    #[serde(default)]
    pub signer_ids: Vec<String>,
    #[serde(default)]
    pub unit_ids: Vec<String>,
    #[serde(default)]
    pub decision_type_id: Option<String>,
    #[serde(default)]
    pub thematic_category_ids: Vec<String>,
    #[serde(default)]
    pub extra_field_values: Option<Value>,
    #[serde(default)]
    pub private_data: Option<bool>,
    #[serde(default)]
    pub publish_timestamp: Option<i64>,
    #[serde(default)]
    pub submission_timestamp: Option<i64>,
    #[serde(default)]
    pub version_id: Option<String>,
    #[serde(default)]
    pub status: Option<String>,
    #[serde(default)]
    pub url: Option<String>,
    #[serde(default)]
    pub document_url: Option<String>,
    #[serde(default)]
    pub corrected_version_id: Option<String>,
}

impl Decision {
    pub fn summary(&self) -> DecisionSummary {
        DecisionSummary {
            ada: self.ada.clone().unwrap_or_default(),
            subject: self.subject.clone(),
            issue_date: self.issue_date.and_then(ms_to_date),
            publish_date: self.publish_timestamp.and_then(ms_to_date),
            protocol_number: self.protocol_number.clone(),
            organization_id: self.organization_id.clone(),
            decision_type_id: self.decision_type_id.clone(),
            status: self.status.clone(),
            document_url: self.document_url.clone(),
        }
    }

    pub fn detail(&self, include_extra_fields: bool) -> DecisionDetail {
        DecisionDetail {
            ada: self.ada.clone().unwrap_or_default(),
            subject: self.subject.clone(),
            protocol_number: self.protocol_number.clone(),
            issue_date: self.issue_date.and_then(ms_to_date),
            publish_timestamp: self.publish_timestamp.and_then(ms_to_timestamp),
            submission_timestamp: self.submission_timestamp.and_then(ms_to_timestamp),
            organization_id: self.organization_id.clone(),
            unit_ids: self.unit_ids.clone(),
            signer_ids: self.signer_ids.clone(),
            decision_type_id: self.decision_type_id.clone(),
            thematic_category_ids: self.thematic_category_ids.clone(),
            status: self.status.clone(),
            private_data: self.private_data,
            version_id: self.version_id.clone(),
            corrected_version_id: self.corrected_version_id.clone(),
            url: self.url.clone(),
            document_url: self.document_url.clone(),
            extra_field_values: include_extra_fields
                .then(|| self.extra_field_values.clone())
                .flatten(),
        }
    }
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SearchResponse {
    #[serde(default)]
    pub decisions: Vec<Decision>,
    #[serde(default)]
    pub info: Option<SearchInfo>,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SearchInfo {
    #[serde(default)]
    pub query: Option<String>,
    #[serde(default)]
    pub page: Option<u32>,
    #[serde(default)]
    pub size: Option<u32>,
    #[serde(default)]
    pub actual_size: Option<u32>,
    #[serde(default)]
    pub total: Option<u64>,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct VersionLog {
    #[serde(default)]
    pub ada: Option<String>,
    #[serde(default)]
    pub organization_id: Option<String>,
    #[serde(default)]
    pub versions: Vec<DecisionVersion>,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DecisionVersion {
    #[serde(default)]
    pub version_id: Option<String>,
    #[serde(default)]
    pub creator: Option<String>,
    #[serde(default)]
    pub version_timestamp: Option<i64>,
    #[serde(default)]
    pub description: Option<String>,
    #[serde(default)]
    pub status: Option<String>,
    #[serde(default)]
    pub corrected_version_id: Option<String>,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DecisionTypesResponse {
    #[serde(default)]
    pub decision_types: Vec<DecisionType>,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DecisionType {
    pub uid: String,
    #[serde(default)]
    pub label: Option<String>,
    #[serde(default)]
    pub parent: Option<String>,
    #[serde(default)]
    pub allowed_in_decisions: Option<bool>,
}

#[derive(Debug, Clone, Deserialize)]
pub struct TermsResponse {
    #[serde(default)]
    pub terms: Vec<Term>,
}

#[derive(Debug, Clone, Deserialize)]
pub struct Term {
    pub term: String,
    #[serde(default)]
    pub label: Option<String>,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct OrganizationsResponse {
    #[serde(default)]
    pub organizations: Vec<Organization>,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Organization {
    pub uid: String,
    #[serde(default)]
    pub label: Option<String>,
    #[serde(default)]
    pub abbreviation: Option<String>,
    #[serde(default)]
    pub latin_name: Option<String>,
    #[serde(default)]
    pub status: Option<String>,
    #[serde(default)]
    pub category: Option<String>,
    #[serde(default)]
    pub vat_number: Option<String>,
    #[serde(default)]
    pub website: Option<String>,
    #[serde(default)]
    pub supervisor_id: Option<String>,
    #[serde(default)]
    pub supervisor_label: Option<String>,
    #[serde(default)]
    pub supervisor_org_uid: Option<String>,
    #[serde(default)]
    pub supervisor_org_name: Option<String>,
}

#[derive(Debug, Clone, Deserialize)]
pub struct UnitsResponse {
    #[serde(default)]
    pub units: Vec<Unit>,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Unit {
    pub uid: String,
    #[serde(default)]
    pub label: Option<String>,
    #[serde(default)]
    pub abbreviation: Option<String>,
    #[serde(default)]
    pub category: Option<String>,
    #[serde(default)]
    pub active: Option<bool>,
    #[serde(default)]
    pub parent_id: Option<String>,
}

#[derive(Debug, Clone, Deserialize)]
pub struct SignersResponse {
    #[serde(default)]
    pub signers: Vec<Signer>,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Signer {
    pub uid: String,
    #[serde(default)]
    pub first_name: Option<String>,
    #[serde(default)]
    pub last_name: Option<String>,
    #[serde(default)]
    pub active: Option<bool>,
}

impl Signer {
    pub fn full_name(&self) -> String {
        let parts: Vec<&str> = [self.first_name.as_deref(), self.last_name.as_deref()]
            .into_iter()
            .flatten()
            .filter(|part| !part.is_empty())
            .collect();
        parts.join(" ")
    }
}

#[derive(Debug, Clone, Deserialize)]
pub struct PositionsResponse {
    #[serde(default)]
    pub positions: Vec<Position>,
}

#[derive(Debug, Clone, Deserialize)]
pub struct Position {
    pub uid: String,
    #[serde(default)]
    pub label: Option<String>,
}

#[derive(Debug, Clone, Deserialize)]
pub struct DictionariesResponse {
    #[serde(default)]
    pub dictionaries: Vec<DictionaryRef>,
}

#[derive(Debug, Clone, Deserialize)]
pub struct DictionaryRef {
    pub uid: String,
    #[serde(default)]
    pub label: Option<String>,
}

#[derive(Debug, Clone, Deserialize)]
pub struct DictionaryValues {
    #[serde(default)]
    pub name: Option<String>,
    #[serde(default)]
    pub items: Vec<DictionaryItem>,
}

#[derive(Debug, Clone, Deserialize)]
pub struct DictionaryItem {
    pub uid: String,
    #[serde(default)]
    pub label: Option<String>,
    #[serde(default)]
    pub parent: Option<String>,
}

// ---------------------------------------------------------------------------
// Tool output models (compact, schema-aware)
// ---------------------------------------------------------------------------

#[derive(Debug, Clone, Serialize, JsonSchema)]
pub struct DecisionSummary {
    pub ada: String,
    #[schemars(schema_with = "crate::schema::opt_string")]
    pub subject: Option<String>,
    #[schemars(schema_with = "crate::schema::opt_string")]
    pub issue_date: Option<String>,
    #[schemars(schema_with = "crate::schema::opt_string")]
    pub publish_date: Option<String>,
    #[schemars(schema_with = "crate::schema::opt_string")]
    pub protocol_number: Option<String>,
    #[schemars(schema_with = "crate::schema::opt_string")]
    pub organization_id: Option<String>,
    #[schemars(schema_with = "crate::schema::opt_string")]
    pub decision_type_id: Option<String>,
    #[schemars(schema_with = "crate::schema::opt_string")]
    pub status: Option<String>,
    #[schemars(schema_with = "crate::schema::opt_string")]
    pub document_url: Option<String>,
}

#[derive(Debug, Clone, Serialize, JsonSchema)]
pub struct SearchOutput {
    #[schemars(schema_with = "crate::schema::opt_uint")]
    pub total: Option<u64>,
    #[schemars(schema_with = "crate::schema::opt_uint")]
    pub page: Option<u32>,
    #[schemars(schema_with = "crate::schema::opt_uint")]
    pub size: Option<u32>,
    #[schemars(schema_with = "crate::schema::uint")]
    pub returned: usize,
    #[schemars(schema_with = "crate::schema::opt_string")]
    pub executed_query: Option<String>,
    pub decisions: Vec<DecisionSummary>,
}

impl SearchOutput {
    pub fn from_response(response: SearchResponse) -> Self {
        let info = response.info;
        let decisions: Vec<DecisionSummary> =
            response.decisions.iter().map(Decision::summary).collect();
        Self {
            total: info.as_ref().and_then(|i| i.total),
            page: info.as_ref().and_then(|i| i.page),
            size: info.as_ref().and_then(|i| i.size.or(i.actual_size)),
            returned: decisions.len(),
            executed_query: info.and_then(|i| i.query),
            decisions,
        }
    }
}

#[derive(Debug, Clone, Serialize, JsonSchema)]
pub struct DecisionDetail {
    pub ada: String,
    #[schemars(schema_with = "crate::schema::opt_string")]
    pub subject: Option<String>,
    #[schemars(schema_with = "crate::schema::opt_string")]
    pub protocol_number: Option<String>,
    #[schemars(schema_with = "crate::schema::opt_string")]
    pub issue_date: Option<String>,
    #[schemars(schema_with = "crate::schema::opt_string")]
    pub publish_timestamp: Option<String>,
    #[schemars(schema_with = "crate::schema::opt_string")]
    pub submission_timestamp: Option<String>,
    #[schemars(schema_with = "crate::schema::opt_string")]
    pub organization_id: Option<String>,
    pub unit_ids: Vec<String>,
    pub signer_ids: Vec<String>,
    #[schemars(schema_with = "crate::schema::opt_string")]
    pub decision_type_id: Option<String>,
    pub thematic_category_ids: Vec<String>,
    #[schemars(schema_with = "crate::schema::opt_string")]
    pub status: Option<String>,
    #[schemars(schema_with = "crate::schema::opt_bool")]
    pub private_data: Option<bool>,
    #[schemars(schema_with = "crate::schema::opt_string")]
    pub version_id: Option<String>,
    #[schemars(schema_with = "crate::schema::opt_string")]
    pub corrected_version_id: Option<String>,
    #[schemars(schema_with = "crate::schema::opt_string")]
    pub url: Option<String>,
    #[schemars(schema_with = "crate::schema::opt_string")]
    pub document_url: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    #[schemars(schema_with = "crate::schema::free_object")]
    pub extra_field_values: Option<Value>,
}

#[derive(Debug, Clone, Serialize, JsonSchema)]
pub struct VersionSummary {
    #[schemars(schema_with = "crate::schema::opt_string")]
    pub version_id: Option<String>,
    #[schemars(schema_with = "crate::schema::opt_string")]
    pub status: Option<String>,
    #[schemars(schema_with = "crate::schema::opt_string")]
    pub version_timestamp: Option<String>,
    #[schemars(schema_with = "crate::schema::opt_string")]
    pub creator: Option<String>,
    #[schemars(schema_with = "crate::schema::opt_string")]
    pub description: Option<String>,
    #[schemars(schema_with = "crate::schema::opt_string")]
    pub corrected_version_id: Option<String>,
}

#[derive(Debug, Clone, Serialize, JsonSchema)]
pub struct DecisionHistoryOutput {
    #[schemars(schema_with = "crate::schema::opt_string")]
    pub ada: Option<String>,
    #[schemars(schema_with = "crate::schema::opt_string")]
    pub organization_id: Option<String>,
    pub versions: Vec<VersionSummary>,
}

impl From<VersionLog> for DecisionHistoryOutput {
    fn from(log: VersionLog) -> Self {
        let versions = log
            .versions
            .into_iter()
            .map(|version| VersionSummary {
                version_id: version.version_id,
                status: version.status,
                version_timestamp: version.version_timestamp.and_then(ms_to_timestamp),
                creator: version.creator,
                description: version.description,
                corrected_version_id: version.corrected_version_id,
            })
            .collect();
        Self {
            ada: log.ada,
            organization_id: log.organization_id,
            versions,
        }
    }
}

#[derive(Debug, Clone, Serialize, JsonSchema)]
pub struct DecisionTypeSummary {
    pub uid: String,
    #[schemars(schema_with = "crate::schema::opt_string")]
    pub label: Option<String>,
    #[schemars(schema_with = "crate::schema::opt_string")]
    pub parent: Option<String>,
    #[schemars(schema_with = "crate::schema::opt_bool")]
    pub allowed_in_decisions: Option<bool>,
}

impl From<DecisionType> for DecisionTypeSummary {
    fn from(value: DecisionType) -> Self {
        Self {
            uid: value.uid,
            label: value.label,
            parent: value.parent,
            allowed_in_decisions: value.allowed_in_decisions,
        }
    }
}

#[derive(Debug, Clone, Serialize, JsonSchema)]
pub struct TermsOutput {
    #[schemars(schema_with = "crate::schema::uint")]
    pub count: usize,
    pub terms: Vec<TermSummary>,
}

#[derive(Debug, Clone, Serialize, JsonSchema)]
pub struct TermSummary {
    pub term: String,
    #[schemars(schema_with = "crate::schema::opt_string")]
    pub label: Option<String>,
}

impl TermsOutput {
    pub fn from_terms(terms: Vec<Term>) -> Self {
        let terms: Vec<TermSummary> = terms
            .into_iter()
            .map(|t| TermSummary {
                term: t.term,
                label: t.label,
            })
            .collect();
        Self {
            count: terms.len(),
            terms,
        }
    }
}

impl From<TermsResponse> for TermsOutput {
    fn from(response: TermsResponse) -> Self {
        Self::from_terms(response.terms)
    }
}

#[derive(Debug, Clone, Serialize, JsonSchema)]
pub struct OrganizationSummary {
    pub uid: String,
    #[schemars(schema_with = "crate::schema::opt_string")]
    pub label: Option<String>,
    #[schemars(schema_with = "crate::schema::opt_string")]
    pub abbreviation: Option<String>,
    #[schemars(schema_with = "crate::schema::opt_string")]
    pub latin_name: Option<String>,
    #[schemars(schema_with = "crate::schema::opt_string")]
    pub vat_number: Option<String>,
    #[schemars(schema_with = "crate::schema::opt_string")]
    pub category: Option<String>,
    #[schemars(schema_with = "crate::schema::opt_string")]
    pub status: Option<String>,
    #[schemars(schema_with = "crate::schema::opt_string")]
    pub supervisor_label: Option<String>,
}

impl From<Organization> for OrganizationSummary {
    fn from(value: Organization) -> Self {
        Self {
            uid: value.uid,
            label: value.label,
            abbreviation: value.abbreviation,
            latin_name: value.latin_name,
            vat_number: value.vat_number,
            category: value.category,
            status: value.status,
            supervisor_label: value.supervisor_label.or(value.supervisor_org_name),
        }
    }
}

#[derive(Debug, Clone, Serialize, JsonSchema)]
pub struct OrganizationDetail {
    pub uid: String,
    #[schemars(schema_with = "crate::schema::opt_string")]
    pub label: Option<String>,
    #[schemars(schema_with = "crate::schema::opt_string")]
    pub abbreviation: Option<String>,
    #[schemars(schema_with = "crate::schema::opt_string")]
    pub latin_name: Option<String>,
    #[schemars(schema_with = "crate::schema::opt_string")]
    pub vat_number: Option<String>,
    #[schemars(schema_with = "crate::schema::opt_string")]
    pub category: Option<String>,
    #[schemars(schema_with = "crate::schema::opt_string")]
    pub status: Option<String>,
    #[schemars(schema_with = "crate::schema::opt_string")]
    pub website: Option<String>,
    #[schemars(schema_with = "crate::schema::opt_string")]
    pub supervisor_id: Option<String>,
    #[schemars(schema_with = "crate::schema::opt_string")]
    pub supervisor_label: Option<String>,
}

impl From<Organization> for OrganizationDetail {
    fn from(value: Organization) -> Self {
        Self {
            uid: value.uid,
            label: value.label,
            abbreviation: value.abbreviation,
            latin_name: value.latin_name,
            vat_number: value.vat_number,
            category: value.category,
            status: value.status,
            website: value.website,
            supervisor_label: value.supervisor_label.or(value.supervisor_org_name),
            supervisor_id: value.supervisor_id.or(value.supervisor_org_uid),
        }
    }
}

#[derive(Debug, Clone, Serialize, JsonSchema)]
pub struct OrganizationSearchOutput {
    pub query: String,
    #[schemars(schema_with = "crate::schema::uint")]
    pub returned: usize,
    #[schemars(schema_with = "crate::schema::uint")]
    pub inspected: usize,
    pub organizations: Vec<OrganizationSummary>,
}

#[derive(Debug, Clone, Serialize, JsonSchema)]
pub struct UnitSummary {
    pub uid: String,
    #[schemars(schema_with = "crate::schema::opt_string")]
    pub label: Option<String>,
    #[schemars(schema_with = "crate::schema::opt_string")]
    pub abbreviation: Option<String>,
    #[schemars(schema_with = "crate::schema::opt_string")]
    pub category: Option<String>,
    #[schemars(schema_with = "crate::schema::opt_bool")]
    pub active: Option<bool>,
    #[schemars(schema_with = "crate::schema::opt_string")]
    pub parent_id: Option<String>,
}

impl From<Unit> for UnitSummary {
    fn from(value: Unit) -> Self {
        Self {
            uid: value.uid,
            label: value.label,
            abbreviation: value.abbreviation,
            category: value.category,
            active: value.active,
            parent_id: value.parent_id,
        }
    }
}

#[derive(Debug, Clone, Serialize, JsonSchema)]
pub struct SignerSummary {
    pub uid: String,
    pub name: String,
    #[schemars(schema_with = "crate::schema::opt_bool")]
    pub active: Option<bool>,
}

impl From<Signer> for SignerSummary {
    fn from(value: Signer) -> Self {
        Self {
            name: value.full_name(),
            uid: value.uid,
            active: value.active,
        }
    }
}

#[derive(Debug, Clone, Serialize, JsonSchema)]
pub struct PositionSummary {
    pub uid: String,
    #[schemars(schema_with = "crate::schema::opt_string")]
    pub label: Option<String>,
}

impl From<Position> for PositionSummary {
    fn from(value: Position) -> Self {
        Self {
            uid: value.uid,
            label: value.label,
        }
    }
}

#[derive(Debug, Clone, Serialize, JsonSchema)]
pub struct DictionaryRefSummary {
    pub uid: String,
    #[schemars(schema_with = "crate::schema::opt_string")]
    pub label: Option<String>,
}

impl From<DictionaryRef> for DictionaryRefSummary {
    fn from(value: DictionaryRef) -> Self {
        Self {
            uid: value.uid,
            label: value.label,
        }
    }
}

#[derive(Debug, Clone, Serialize, JsonSchema)]
pub struct DictionaryItemSummary {
    pub uid: String,
    #[schemars(schema_with = "crate::schema::opt_string")]
    pub label: Option<String>,
    #[schemars(schema_with = "crate::schema::opt_string")]
    pub parent: Option<String>,
}

#[derive(Debug, Clone, Serialize, JsonSchema)]
pub struct DictionaryValuesOutput {
    #[schemars(schema_with = "crate::schema::opt_string")]
    pub name: Option<String>,
    #[schemars(schema_with = "crate::schema::uint")]
    pub count: usize,
    pub items: Vec<DictionaryItemSummary>,
}

impl From<DictionaryValues> for DictionaryValuesOutput {
    fn from(value: DictionaryValues) -> Self {
        let items: Vec<DictionaryItemSummary> = value
            .items
            .into_iter()
            .map(|item| DictionaryItemSummary {
                uid: item.uid,
                label: item.label,
                parent: item.parent,
            })
            .collect();
        Self {
            name: value.name,
            count: items.len(),
            items,
        }
    }
}
