---
title: "Configuration"
description: "Command-line flags, environment variables, transports and the base URL switch."
order: 3
---

`diavgeia-mcp` is configured with flags or environment variables. Logs go to stderr, so stdout stays clean for the MCP protocol in stdio mode.

## Options

| Flag | Environment | Default | Description |
| --- | --- | --- | --- |
| `--base-url <URL>` | `DIAVGEIA_BASE_URL` | `https://diavgeia.gov.gr/luminapi/opendata` | Base URL of the OpenData API. Paths are appended relative to it; trailing slashes are ignored. |
| `--http` | — | off | Serve MCP over Streamable HTTP instead of stdio. |
| `--host <ADDR>` | — | `127.0.0.1` | Bind address in HTTP mode. |
| `--port <PORT>` | — | `8080` | Bind port in HTTP mode. |
| `--allowed-host <HOST>` | — | loopback hosts | Extra `Host` header values accepted in HTTP mode (comma separated or repeated). Required when binding to a non-loopback interface. |
| `--timeout-secs <N>` | `DIAVGEIA_TIMEOUT_SECS` | `60` | Per-request timeout. The organisations list can take 20–25 s on a cold cache. |
| `--max-retries <N>` | `DIAVGEIA_MAX_RETRIES` | `2` | Retries on 429, 5xx and connection/timeout errors. |
| `--min-interval-ms <MS>` | `DIAVGEIA_MIN_INTERVAL_MS` | `250` | Minimum spacing between outgoing API requests. `0` disables pacing. |
| `--user-agent <UA>` | `DIAVGEIA_USER_AGENT` | `diavgeia-mcp/<version>` | User-Agent header. |
| `--log-level <LEVEL>` | `DIAVGEIA_LOG_LEVEL` | `warn` | `error`, `warn`, `info`, `debug`, `trace`. |

## Base URL

The `--base-url` flag (or `DIAVGEIA_BASE_URL`) redirects every request while keeping paths appended relative to the URL. That makes it easy to switch environments, use a proxy, or point the server at a local mock.

```sh
# Pilot system
diavgeia-mcp --base-url https://test3.diavgeia.gov.gr/luminapi/opendata

# Same, via the environment
DIAVGEIA_BASE_URL=https://test3.diavgeia.gov.gr/luminapi/opendata diavgeia-mcp

# A local mock while developing
diavgeia-mcp --base-url http://127.0.0.1:9000
```

The URL must be `http` or `https` and cannot carry a query string or fragment. Everything the server requests is public and anonymous — there are no credentials to configure for reads.

## Transports

### stdio

Default, and what most MCP clients expect: the client launches `diavgeia-mcp` as a child process and exchanges MCP messages over stdin/stdout. Diagnostics are written to stderr only.

### Streamable HTTP

With `--http`, the server serves MCP at `/mcp` on `--host` and `--port`:

```sh
diavgeia-mcp --http --port 8080

# reachable from outside loopback — allow the Host header your proxy sends
diavgeia-mcp --http --host 0.0.0.0 --port 8080 --allowed-host mcp.example.com
```

Things to know about HTTP mode:

- **Loopback by default.** The server accepts only loopback `Host` headers unless `--allowed-host` is given, which guards against DNS rebinding.
- **In-memory sessions.** Sessions and caches live in the process; a restart drops them and clients re-initialise. Run a single replica.
- **No built-in authentication.** Bind it to loopback, or put it behind your own authenticating proxy. The tools are read-only and public, but an open endpoint still lets anyone spend your network quota with Diavgeia.
- **Streaming responses.** MCP replies are streamed as server-sent events with periodic keep-alive pings, so a reverse proxy must allow streamed responses.

## Rate limiting and retries

Diavgeia throttles noisy clients, so the server paces its own requests by default:

- requests start at least `--min-interval-ms` apart (250 ms, about four per second), including concurrent ones;
- a 429 or 5xx response, or a connection timeout, is retried up to `--max-retries` times;
- when the response carries a `Retry-After` header (seconds or an HTTP date, capped at 30 s) that wait is used; otherwise the delay backs off from 300 ms exponentially;
- 4xx responses other than 429 are never retried.

## Logging

Logs go to stderr, never stdout. Use `--log-level info` to see startup details and `debug` to log retries; `DIAVGEIA_LOG_LEVEL` sets the same value from the environment.
