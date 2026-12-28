---
title: "API notes"
description: "How Diavgeia's open-data API behaves, and how the server smooths over its quirks."
order: 4
---

Diavgeia's OpenData API is capable but has a few sharp edges. The server handles them so neither you nor the model has to remember them.

## The 180-day window

Search date ranges are limited to about 180 days by the API:

- a search without an issue-date criterion silently searches only the last 180 days;
- a range wider than 180 days has its end clamped to `from + 180 days`.

`advanced_search` follows the same rule but makes it predictable: a single `issue_date_from` or `issue_date_to` is expanded to a full 180-day window, and `issue_date` bounds are rendered in the exact `DT(...)` syntax the API expects. For long periods, narrow the range or page through results; each search reports its `total`.

## Dates and timestamps

The API returns `issueDate` and the various timestamps as epoch milliseconds. Tool outputs format them as `YYYY-MM-DD` dates or ISO-8601 UTC timestamps. Input dates are always plain `YYYY-MM-DD` and are validated before any request is made; `01/01/2026` is rejected with a readable message instead of being silently ignored.

## Decision identifiers

An ADA (Αριθμός Διαδικτυακής Ανάρτησης) looks like `ΡΒΠΕ7ΛΞ-Ν1Ζ`: Greek uppercase letters and digits, one hyphen. Input is normalised to uppercase without accents, so lowercase or accented copies still resolve. Malformed ADAs are rejected locally without calling the API.

## Search behaviour

- Simple search defaults to `status=published`; tool defaults are `page=0` and `size=10`, with a maximum of 500. Use `status: all` to include revoked and pending decisions.
- Multi-value filters (`org`, `unit`, `signer`, `decision_type`, `tag`) accept a single value, a number, or an array. On the wire they become `;`-separated values.
- In `advanced_search`, multiple values in one filter become `(field:"a" OR field:"b")`, and different filters are joined with AND. Values are stripped of characters that could break the query.
- The type-specific search terms live at `/types/{uid}/terms`, and `get_search_terms` calls that endpoint when you pass `type_uid`.
- `extraFieldValues` is different for every decision type. `get_decision` leaves it out by default; pass `include_extra_fields=true` or inspect the schema with `get_decision_type_details`.

## Errors

Diavgeia reports problems as HTTP status codes with a JSON body such as `{"description": "Resource not found", "exception": "ResourceNotFoundException"}`. The server maps those into readable messages and returns them as tool results with `isError: true` — for example `Diavgeia API error 404 Not Found: Resource not found` — along with validation errors from the tool layer. The model can read the reason and correct its next call; the JSON-RPC transport itself stays healthy.

## Reference data and latency

- The full organisations list is about 2.5 MB and can take 20–25 seconds before the first byte arrives. `find_organizations` fetches it once per hour, caches it in memory, and searches a folded copy (case- and accent-insensitive). The first lookup in a process can be slow; later ones are instant.
- Decision types, search terms and dictionaries are also cached, with an hourly refresh.
- Organisation search accepts a label, abbreviation, latin name, VAT number or uid, and ranks exact identifier matches first.

## Documents

Decision PDFs stay on Diavgeia. Every decision carries its official `document_url` (for example `https://diavgeia.gov.gr/doc/ΡΒΠΕ7ΛΞ-Ν1Ζ`), so the assistant can cite or fetch it directly. Nothing is downloaded or stored by the server.
