---
title: "Getting started"
description: "Install diavgeia-mcp, connect it to your AI assistant, and ask your first question."
order: 1
---

You need two things: an AI assistant that supports MCP servers (for example [OpenCode](https://opencode.ai) or Claude Desktop), and a computer running macOS, Linux or Windows. Setup takes a few minutes and only has to be done once.

## 1. Install the add-on

Open a terminal and run the command for your system.

```sh
# macOS or Linux
curl --proto '=https' --tlsv1.2 -LsSf \
  https://github.com/mariosant/diavgeia-mcp/releases/latest/download/diavgeia-mcp-installer.sh | sh
```

```powershell
# Windows (PowerShell)
powershell -ExecutionPolicy Bypass -c "irm https://github.com/mariosant/diavgeia-mcp/releases/latest/download/diavgeia-mcp-installer.ps1 | iex"
```

If you prefer not to use a script, download the archive for your system from the [Releases page](https://github.com/mariosant/diavgeia-mcp/releases), unzip it, and put the `diavgeia-mcp` file somewhere on your `PATH`.

To check it worked, run `diavgeia-mcp --help` in a new terminal window.

## 2. Connect your assistant

Tell your assistant to start the add-on. In [OpenCode](https://opencode.ai), add this to your `opencode.json`:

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

Most other assistants use a similar `mcpServers` section in their settings:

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

Not sure where that goes? Look for "MCP servers" in your assistant's settings, or check its documentation for adding a local MCP server. Restart the assistant afterwards if it does not pick up the new server straight away.

## 3. Ask your first question

Start a new chat and ask something like:

> Which decisions did the Municipality of Athens publish in the last week?

Your assistant will search Diavgeia and list what it found: each entry shows the decision's reference code (ADA), its subject, when it was issued and published, the issuing body, the type of decision, and a link to the official PDF.

From there:

- Ask it to **open one** by its ADA — for example *"What is decision ΡΒΠΕ7ΛΞ-Ν1Ζ about?"*
- Ask it to **narrow the search** by period, body, keyword or amount.
- Browse [What you can ask](/docs/what-you-can-ask/) for more ideas, and [Good to know](/docs/good-to-know/) for a few things worth knowing about speed and limits.
