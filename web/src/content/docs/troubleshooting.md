---
title: "Troubleshooting"
description: "Common hiccups and how to sort them out."
order: 4
---

## My assistant does not see Diavgeia

1. Check the add-on is installed: open a new terminal and run `diavgeia-mcp --help`. If the command is not found, redo step 1 of [Getting started](/docs/getting-started/).
2. Check your assistant's settings contain the `diavgeia` entry, with the exact spelling and the right file location.
3. Restart the assistant. Many of them only load MCP servers when they start.

## "Invalid ADA" or "decision not found"

An ADA looks like `ΡΒΠΕ7ΛΞ-Ν1Ζ` — Greek capital letters and digits, with one hyphen. Copy it directly from the Diavgeia page or from a search result. Lower case and missing accents are fine, so `ρβπε7λξ-ν1ζ` works too. A well-formed code that returns "not found" usually means the decision is not published, was revoked, or belongs to another system.

## No results for a period last year

That is the six-month limit described in [Good to know](/docs/good-to-know/). Ask for a narrower period, for example *"January to June 2025"*, then ask about the next six months.

## The first organisation search takes ages

Looking up a public body by name for the first time can take 20–25 seconds while the list of all public bodies is fetched. The next one is instant. If it still fails, the message will say why.

## A result looks incomplete

Ask your assistant to *"include the extra details"* for that decision. Some information (amounts, tax numbers, related decisions) depends on the type of decision and is only fetched when requested. The official PDF link is always there for the full text.

## Something still is not right

Open an issue on [GitHub](https://github.com/mariosant/diavgeia-mcp/issues) with the question you asked and the message you got back.
