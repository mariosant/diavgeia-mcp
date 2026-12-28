---
title: "Tools"
description: "The fourteen read-only tools exposed by diavgeia-mcp, what each one takes, and what it returns."
order: 2
---

All tools are read-only. Results are compact JSON objects: identifiers are preserved, epoch-millisecond timestamps are formatted as `YYYY-MM-DD` or ISO-8601 UTC, and the verbose type-specific `extraFieldValues` object is only included when you ask for it.

Every tool failure — an invalid ADA, a malformed date, an unknown identifier or an upstream API error — is returned as a tool result with `isError: true` and a readable message.

## Decisions

| Tool | Arguments | Returns |
| --- | --- | --- |
| `get_decision` | `ada` (required), `include_extra_fields` (default `false`) | Full metadata for one decision: subject, protocol number, dates, organisation/unit/signer/type ids, status, version id, and the official PDF URL. Set `include_extra_fields=true` to add `extraFieldValues` (amounts, VAT numbers, related decisions, …). |
| `get_decision_history` | `ada` (required) | The version log of a published decision: version ids, timestamps, creator, status and correction links. |

ADAs are normalised before lookup: Greek letters are uppercased and accents are ignored, so `ρβπε7λξ-ν1ζ` and `ΡΒΠΕ7ΛΞ-Ν1Ζ` are the same decision. Decision PDFs are not downloaded; every decision carries a `document_url` such as `https://diavgeia.gov.gr/doc/<ADA>`.

## Search

### `search_decisions`

Simple search with named criteria. All arguments are optional.

| Argument | Notes |
| --- | --- |
| `ada` | Decision identifier. |
| `subject` | Words that must appear in the subject. |
| `protocol` | Protocol number, e.g. `258/2024`. |
| `term` | General free-text term. |
| `org`, `unit`, `signer`, `decision_type`, `tag` | One value or an array of values (combined with `;` for the API). |
| `from_date`, `to_date` | Last-modified range, `YYYY-MM-DD`. |
| `from_issue_date`, `to_issue_date` | Issue-date range, `YYYY-MM-DD`. |
| `status` | `published` (default), `revoked`, `pending_revocation` or `all`. |
| `page`, `size` | 0-based page; page size defaults to 10, maximum 500. |
| `sort` | `recent` (default) or `relative`. |

The response contains `total`, `page`, `size`, `returned`, the executed query, and `decisions` — each with ADA, subject, issue date, publish date, protocol number, organisation id, decision type id, status and document URL.

### `advanced_search`

The same result shape, with filters that are AND-ed together. Values are plain text; the Lucene query is built server-side, so no query syntax appears in arguments.

| Argument | Notes |
| --- | --- |
| `text` | Full-text search inside decision documents (`content` field). |
| `subject` | Words that must appear in the subject. |
| `decision_type` | One type uid or an array (OR-ed), e.g. `Δ.1`. |
| `org` | One organisation uid or an array (OR-ed). |
| `receiver_afm`, `giver_afm` | Payee / payer VAT numbers (ΑΦΜ), one or many. |
| `cpv` | One CPV procurement code or an array. |
| `issue_date_from`, `issue_date_to` | Plain `YYYY-MM-DD` dates. A single bound is expanded to a 180-day window. |
| `amount_from`, `amount_to` | Amount range in EUR; provide both or neither. |
| `q` | Raw Lucene query for exotic cases only, combined with the filters using AND. |
| `page`, `size` | Paging as above. |

At least one filter is required. See [API notes](/docs/api-notes/) for the 180-day limit and how ranges are handled.

## Reference data

| Tool | Arguments | Returns |
| --- | --- | --- |
| `get_decision_types` | `include_categories` (default `false`) | Decision types that can be used in decisions, with `uid`, `label`, `parent` and `allowed_in_decisions`. |
| `get_decision_type_details` | `uid` (required) | The type's extra-field schema: labels, types, validation rules, dictionaries and search terms. |
| `get_search_terms` | `common_only` (default `false`), `type_uid` | The fields available to `advanced_search` with their Greek labels: all terms, the terms common to every type, or the terms for one decision type. |

## Organisations

| Tool | Arguments | Returns |
| --- | --- | --- |
| `find_organizations` | `query` (required), `status`, `category`, `limit` | Up to 10 matches (max 50) by label, abbreviation, latin name, VAT number or uid. Greek accents and case are ignored. |
| `get_organization` | `uid` (required; uid or latin name) | Label, abbreviation, VAT number, category, status, website and supervisor. |
| `list_org_units` | `org` (required), `descendants` (`all` default, or `children`), `status` | The organisation's units with uid, label, category and parent. |
| `list_org_signers` | `org` (required), `status` | Signers with uid, full name and active flag. |
| `list_positions` | `org_category` | Organisational positions with uid and label, optionally filtered by organisation category. |

The full list of organisations is about 2.5 MB and slow on a cold cache; `find_organizations` fetches it once, caches it for an hour, and searches it in memory. The first organisation lookup in a server process can take 20–25 seconds.

## Dictionaries

| Tool | Arguments | Returns |
| --- | --- | --- |
| `list_dictionaries` | — | Reference dictionaries (for example `FEKTYPES`, `CPV`, `CURRENCY`, `ORG_CATEGORY`) with uid and label. |
| `get_dictionary` | `uid` (required) | The dictionary values: uid, label and parent. |
