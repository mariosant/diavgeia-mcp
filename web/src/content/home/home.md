---
title: "Diavgeia, for your AI assistant."
eyebrow: "Model Context Protocol server"
description: "A read-only Model Context Protocol server for Diavgeia, the Greek government transparency portal, where public bodies publish their administrative decisions."
install: "curl --proto '=https' --tlsv1.2 -LsSf https://github.com/mariosant/diavgeia-mcp/releases/latest/download/diavgeia-mcp-installer.sh | sh"
---

`diavgeia-mcp` wraps the public Diavgeia open-data API in fourteen MCP tools, so an assistant can search decisions, read their metadata, and resolve the organisations, signers, decision types and dictionaries behind them. It is a single native binary, needs no API key, and never modifies anything.

## What it does

- **Search without guessing.** `search_decisions` takes ordinary criteria such as organisation, decision type, dates and free text. `advanced_search` adds full-text document search, VAT numbers, CPV codes and amounts as plain structured fields — the query language is built for you.
- **Follow a decision.** Fetch a single decision by its ADA, see its version history, get the official PDF link, and unpack the type-specific `extraFieldValues` when you ask for them.
- **Resolve the bureaucracy.** Find public bodies by name, abbreviation, VAT number or uid (Greek accents and case are ignored), then list their units, signers and positions.
- **Behaves on the network.** Requests are paced, retries honour `Retry-After`, and the large reference lists are cached. Every call to Diavgeia goes through one small client with clear, readable errors.
- **Tells the model what went wrong.** Validation problems and upstream failures come back as tool results with `isError: true` and a human-readable message, so the assistant can recover instead of failing.

## Add it to your client

Install the binary, then register it with your MCP client. With [OpenCode](https://opencode.ai):

```json
{
  "mcp": {
    "diavgeia": {
      "type": "local",
      "command": ["diavgeia-mcp"],
      "enabled": true
    }
  }
}
```

Every other client uses the same shape — a command and optional arguments:

```json
{
  "mcpServers": {
    "diavgeia": {
      "command": "diavgeia-mcp",
      "args": []
    }
  }
}
```

Read the [getting started guide](/docs/getting-started/) for Windows installs, other clients and the HTTP transport, or browse the [tool reference](/docs/tools/).
