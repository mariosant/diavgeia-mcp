---
title: "Getting started"
description: "Install diavgeia-mcp, connect it to your MCP client, and run your first searches against Diavgeia."
order: 1
---

`diavgeia-mcp` is a single native binary that speaks MCP over **stdio** (the default) or **Streamable HTTP**. It needs no credentials: the Diavgeia open-data API is public, and the server is read-only.

## Install

Prebuilt binaries are attached to every [GitHub release](https://github.com/mariosant/diavgeia-mcp/releases) for macOS (Apple silicon and Intel), Linux (x86_64 and aarch64) and Windows (x86_64).

```sh
# macOS / Linux — downloads the install script for the latest release
curl --proto '=https' --tlsv1.2 -LsSf \
  https://github.com/mariosant/diavgeia-mcp/releases/latest/download/diavgeia-mcp-installer.sh | sh
```

```powershell
# Windows
powershell -ExecutionPolicy Bypass -c "irm https://github.com/mariosant/diavgeia-mcp/releases/latest/download/diavgeia-mcp-installer.ps1 | iex"
```

You can also download the archive for your platform from the Releases page and put `diavgeia-mcp` (or `diavgeia-mcp.exe`) on your `PATH`. If you have a Rust toolchain (1.88 or newer):

```sh
cargo install --locked --git https://github.com/mariosant/diavgeia-mcp
```

Check the installation:

```sh
diavgeia-mcp --help
```

## Configure your client

### OpenCode (stdio)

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

### Clients that use `mcpServers`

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

### Streamable HTTP

Start the server in HTTP mode and point a remote MCP client at `/mcp`:

```sh
diavgeia-mcp --http --port 8080
```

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

HTTP mode binds to loopback by default and has no authentication of its own — keep it local or put your own access control in front of it. See [Configuration](/docs/configuration/) for `--host` and `--allowed-host`.

## First queries

Once the server is connected, ask your assistant in plain language:

- *"Find the latest decisions of the Municipality of Athens about budgets."*
- *"Get decision ΡΒΠΕ7ΛΞ-Ν1Ζ and summarise its subject, type and issue date."*
- *"Which public bodies match 'δήμος αθηναίων'? Show their uid and VAT number."*
- *"Search for contracts awarded to VAT number 118633908 in December 2026."*

The assistant will reach for `search_decisions`, `get_decision`, `find_organizations` and `advanced_search` on its own, and can look up organisations, signers, types and dictionaries with the reference tools in the [tool reference](/docs/tools/).

## Trying the pilot system

Diavgeia runs a pilot deployment at `test3`. Reads work there without credentials, so you can point the server at it with `--base-url`:

```sh
diavgeia-mcp --base-url https://test3.diavgeia.gov.gr/luminapi/opendata
```

The pilot has its own data set and may be reset at any time. The default remains production: `https://diavgeia.gov.gr/luminapi/opendata`.
