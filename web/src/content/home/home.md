---
title: "Η Διαύγεια, δίπλα στον AI βοηθό σου."
eyebrow: "MCP server για τη Διαύγεια"
description: "Ρώτησε τον AI βοηθό σου για τις αποφάσεις του ελληνικού Δημοσίου σε απλή γλώσσα. Το diavgeia-mcp τον συνδέει με τη Διαύγεια."
remote: "https://diavgeia-mcp.mariosant.dev/mcp"
---

Το `diavgeia-mcp` είναι έτοιμος server για τη Διαύγεια. Δεν χρειάζεται εγκατάσταση, λογαριασμός ή κλειδί: πρόσθεσέ τον στον βοηθό σου με μία διεύθυνση και ρώτησέ τον ό,τι θέλεις για τις αποφάσεις των δημόσιων φορέων. Διαβάζει μόνο δημόσια δεδομένα.

## Claude

**Claude (web ή desktop):** Ρυθμίσεις → **Connectors → Add custom connector**, όνομα «Διαύγεια» και διεύθυνση `https://diavgeia-mcp.mariosant.dev/mcp`.

**Claude Code:**

```sh
claude mcp add --transport http diavgeia https://diavgeia-mcp.mariosant.dev/mcp
```

## GitHub Copilot

**VS Code:** Άνοιξε την παλέτα εντολών (`Ctrl+Shift+P` / `Cmd+Shift+P`), διάλεξε **MCP: Add Server… → HTTP**, βάλε τη διεύθυνση `https://diavgeia-mcp.mariosant.dev/mcp` και διάλεξε **Global**.

Ή πρόσθεσε στο `mcp.json` σου:

```json
{
  "servers": {
    "diavgeia": {
      "type": "http",
      "url": "https://diavgeia-mcp.mariosant.dev/mcp"
    }
  }
}
```

**Copilot CLI:**

```sh
copilot mcp add --transport http diavgeia https://diavgeia-mcp.mariosant.dev/mcp
```

## Codex

```sh
codex mcp add diavgeia --url https://diavgeia-mcp.mariosant.dev/mcp
```

Ή πρόσθεσε στο `~/.codex/config.toml`:

```toml
[mcp_servers.diavgeia]
url = "https://diavgeia-mcp.mariosant.dev/mcp"
```

## OpenCode

```sh
opencode mcp add --global diavgeia --url https://diavgeia-mcp.mariosant.dev/mcp
```

Ή πρόσθεσε στο `opencode.json` σου:

```json
{
  "mcp": {
    "diavgeia": {
      "type": "remote",
      "url": "https://diavgeia-mcp.mariosant.dev/mcp",
      "enabled": true
    }
  }
}
```

Ο πηγαίος κώδικας του `diavgeia-mcp` είναι διαθέσιμος στο [GitHub](https://github.com/mariosant/diavgeia-mcp).
