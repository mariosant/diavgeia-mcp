---
title: "Good to know"
description: "How the add-on behaves, what it can and cannot see, and a few limits worth knowing."
order: 3
---

## Read-only, no account

`diavgeia-mcp` never asks you to sign in and never needs an API key. It only reads information that Diavgeia already publishes for everyone, and it cannot post, change or delete anything on the portal.

## Live data, straight from Diavgeia

Every answer comes from Diavgeia at the moment you ask. This is an unofficial project, not part of the Greek government or the Δι@ύγεια programme: if Diavgeia itself is slow or unavailable, your assistant will tell you rather than make something up. For anything official, always check the PDF on Diavgeia.

## Why searches cover about six months

Diavgeia limits a single search to roughly six months of dates. The add-on handles this for you in two ways. If you ask for one date, it searches a full six-month window around it. If you ask for a longer period, it searches the first six months and reports the total number of matches, so you can ask for the next period.

In practice: **narrow periods work best**. Ask "January to June 2026" instead of "all of 2026", and follow up with "what about July to December?" when you need more.

## The first public-body lookup can be slow

Greece has thousands of public bodies, and their combined list is large. The first time in a session that you look one up by name, the add-on may need 20–25 seconds to fetch the list from Diavgeia. Later lookups are instant. That is Diavgeia's response time, not a stuck assistant.

## Polite with the service

The add-on spaces out its requests, waits and retries when Diavgeia asks it to slow down, and briefly remembers reference lists (decision types, public bodies, dictionaries) so it does not fetch them again and again. There is nothing to configure.

## When something goes wrong, you see why

If a reference code is malformed, a date is not understood, a decision does not exist or Diavgeia has a problem, the reason is passed to your assistant in plain words — for example *"Diavgeia API error 404 Not Found: Resource not found"*. Your assistant can then correct the search or tell you what happened, instead of failing silently.

## Documents stay on Diavgeia

Decision PDFs are not downloaded or stored. Every decision comes with a link to its official PDF on Diavgeia (`https://diavgeia.gov.gr/doc/<ADA>`), so you can always read the authoritative text yourself.

## What it cannot see

- Only what Diavgeia publishes — the add-on has no other sources.
- Some decisions legitimately hide personal details, and extra details like amounts or tax numbers differ by decision type. Ask your assistant for "extra details" when you need them, and fall back to the PDF if a field is missing.
- It does not read scanned PDFs or summarise documents beyond the searchable text Diavgeia itself indexes.

## For developers

Command-line options, HTTP mode, the pilot environment and the API integration notes are documented in the [GitHub repository](https://github.com/mariosant/diavgeia-mcp).
