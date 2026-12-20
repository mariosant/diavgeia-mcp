# diavgeia-mcp

A Rust [Model Context Protocol](https://modelcontextprotocol.io) server for
[Diavgeia](https://diavgeia.gov.gr/api/help) (Δι@ύγεια), the Greek government
transparency portal where public bodies publish administrative decisions
(πράξεις).

Read-only: it wraps the public OpenData API, needs no credentials, and supports
both **stdio** and **Streamable HTTP** transports.

## Features

- 14 tools covering decisions, simple and Lucene-style search, decision types,
  search terms, organizations, units, signers, positions and dictionaries.
- `--base-url` flag (or `DIAVGEIA_BASE_URL`) to point every request at the
  production system, the pilot system, a proxy or a local mock.
- Compact, token-friendly JSON outputs; full `extraFieldValues` on request.
- Greek-aware ADA normalization (accents/case) and accent-insensitive
  organization search.
- TTL caches for the large reference datasets (organizations ≈ 2 MB, types,
  terms, dictionaries).
- Client-side rate limiting: requests are spaced by a configurable minimum
  interval, and retries on 429/5xx/timeouts honour `Retry-After`.
- Every tool failure (invalid arguments or an upstream API error) is returned
  as a tool result with `isError: true` and a readable message, so the model
  can read it and correct itself.
- `advanced_search` takes plain structured filters (text, subject, types,
  organizations, VAT numbers, CPV, dates, amounts); no query syntax has to be
  written inside JSON arguments.

## Build

Requires Rust 1.88 or newer.

```sh
cargo build --release
# binary: target/release/diavgeia-mcp
cargo install --path .
```

## Usage

```sh
# stdio (default), used by most MCP clients
diavgeia-mcp

# point at another deployment (pilot, proxy, mock)
diavgeia-mcp --base-url https://test3.diavgeia.gov.gr/luminapi/opendata

# Streamable HTTP at http://127.0.0.1:8080/mcp
diavgeia-mcp --http --port 8080
```

### Options

| Flag | Environment | Default | Description |
| --- | --- | --- | --- |
| `--base-url <URL>` | `DIAVGEIA_BASE_URL` | `https://diavgeia.gov.gr/luminapi/opendata` | Base URL of the OpenData API. Paths are appended relative to it; trailing slashes are ignored. |
| `--http` | — | off | Serve MCP over Streamable HTTP instead of stdio. |
| `--host <ADDR>` | — | `127.0.0.1` | Bind address in HTTP mode. |
| `--port <PORT>` | — | `8080` | Bind port in HTTP mode. |
| `--allowed-host <HOST>` | — | loopback hosts | Extra `Host` header values accepted in HTTP mode (comma separated or repeated). Required when binding to a non-loopback interface. |
| `--timeout-secs <N>` | `DIAVGEIA_TIMEOUT_SECS` | `60` | Per-request timeout. The organizations list can take 20-25 s on a cold cache. |
| `--max-retries <N>` | `DIAVGEIA_MAX_RETRIES` | `2` | Retries on 429, 5xx and connection/timeout errors. |
| `--min-interval-ms <MS>` | `DIAVGEIA_MIN_INTERVAL_MS` | `250` | Minimum spacing between outgoing API requests. `0` disables pacing. |
| `--user-agent <UA>` | `DIAVGEIA_USER_AGENT` | `diavgeia-mcp/<version>` | User-Agent header. |
| `--log-level <LEVEL>` | `DIAVGEIA_LOG_LEVEL` | `warn` | `error`, `warn`, `info`, `debug`, `trace`. Logs go to stderr; stdout is reserved for MCP. |

In HTTP mode the MCP endpoint is `/mcp`. It keeps in-memory sessions and has no
authentication of its own, so bind it to loopback or put it behind your own
access control.

### Client configuration

OpenCode (`opencode.json`), stdio:

```json
{
  "mcp": {
    "diavgeia": {
      "type": "local",
      "command": ["diavgeia-mcp", "--base-url", "https://diavgeia.gov.gr/luminapi/opendata"],
      "enabled": true
    }
  }
}
```

OpenCode, Streamable HTTP:

```json
{
  "mcp": {
    "diavgeia": {
      "type": "remote",
      "url": "http://127.0.0.1:8080/mcp",
      "enabled": true
    }
  }
}
```

Clients that use the `mcpServers` format (for example Claude Desktop):

```json
{
  "mcpServers": {
    "diavgeia": {
      "command": "/path/to/diavgeia-mcp",
      "args": ["--base-url", "https://diavgeia.gov.gr/luminapi/opendata"]
    }
  }
}
```

## Tools

| Tool | Description |
| --- | --- |
| `search_decisions` | Simple search by `ada`, `subject`, `protocol`, `term`, `org`, `unit`, `signer`, `decision_type`, `tag`, `from/to_date`, `from/to_issue_date`, `status`, `page`, `size`, `sort`. Multi-value filters accept a string, a number or an array. |
| `advanced_search` | Structured filters AND-ed together: `text` (document full text), `subject`, `decision_type`, `org`, `receiver_afm`, `giver_afm`, `cpv`, `issue_date_from/to`, `amount_from/to`, plus paging. Raw Lucene `q` remains available as a last resort. |
| `get_decision` | One decision by ADA; `include_extra_fields=true` adds `extraFieldValues`. |
| `get_decision_history` | Version log of a published decision. |
| `get_decision_types` | Usable decision types (categories optional). |
| `get_decision_type_details` | Extra-field schema of one decision type. |
| `get_search_terms` | Search fields: all, `common_only`, or for one `type_uid`. |
| `find_organizations` | Finds public bodies by name, abbreviation, latin name, VAT number or uid. |
| `get_organization` | One public body by uid or latin name. |
| `list_org_units` | Organizational units of a body. |
| `list_org_signers` | Signers of a body. |
| `list_positions` | Organizational positions. |
| `list_dictionaries` | Reference dictionaries. |
| `get_dictionary` | Values of one dictionary. |

Decision PDFs are not downloaded; every decision result carries its
`document_url` (for example `https://diavgeia.gov.gr/doc/<ADA>`).

## API notes

- The API clamps search date windows to about 180 days: a query without an
  `issueDate` criterion searches only the last 180 days, and a wider range is
  silently shortened to `from + 180 days`. Page through results or narrow the
  range; `total` is reported for each search.
- `issueDate` and the timestamps arrive as epoch milliseconds and are returned
  as `YYYY-MM-DD` / ISO-8601 UTC strings.
- Simple search defaults to `status=published`; tool defaults are `page=0` and
  `size=10` (maximum 500).
- The type-specific search terms endpoint is `/types/{uid}/terms`.
- `advanced_search` builds the Lucene query server-side: multi-value filters
  become `(field:"a" OR field:"b")`, a single date bound is expanded to a
  180-day window, and `amount` ranges need both bounds. Raw `q` is combined
  with structured filters using AND.
- Tools report failures as results with `isError: true` and a text message:
  invalid input (bad ADA, bad date, missing filter) and upstream errors
  (unknown ADA, API 4xx/5xx after retries) both reach the model as readable
  text instead of a JSON-RPC error.
- Requests are paced at `--min-interval-ms` (default 250 ms ≈ 4 requests per
  second). When Diavgeia answers 429 or 503, the retry waits for the
  `Retry-After` header (capped at 30 s) or uses exponential backoff.
- The full organizations list is large (≈ 2.5 MB) and slow on a cold cache
  (often 20-25 seconds from Diavgeia before any transfer). `find_organizations`
  fetches it once per hour, caches it in memory, and returns compact matches;
  the first organization lookup in a session can therefore be slow, while
  later ones are instant.

## Development

```sh
cargo test          # unit tests + wiremock-backed tool tests + binary stdio test
cargo clippy --all-targets
```

Layout:

```
src/main.rs      entry point, transport selection
src/cli.rs       clap arguments
src/config.rs    base URL canonicalization and runtime config
src/client.rs    HTTP client: URL building, retries, error mapping
src/error.rs     API error type and MCP error conversion
src/models.rs    API response models and compact tool outputs
src/schema.rs    JSON Schema helpers (plain integers, string-or-array)
src/cache.rs     TTL cache
src/server.rs    server state, caches, ServerHandler
src/tools.rs     tool definitions and tests
src/util.rs      ADA normalization, Greek folding, date helpers
tests/cli_mcp.rs end-to-end test of the binary against a mock server
```
