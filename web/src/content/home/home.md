---
title: "Η Διαύγεια, δίπλα στον AI βοηθό σου."
eyebrow: "MCP server για τη Διαύγεια"
description: "Ρώτησε τον AI βοηθό σου για τις αποφάσεις του ελληνικού Δημοσίου σε απλή γλώσσα. Το diavgeia-mcp τον συνδέει με τη Διαύγεια."
remote: "https://diavgeia-mcp.mariosant.dev/mcp"
---

Το `diavgeia-mcp` είναι έτοιμος server για τη Διαύγεια. Δεν χρειάζεται λογαριασμό ή κλειδί: πρόσθεσέ τον στον βοηθό σου με μία διεύθυνση και ρώτησέ τον ό,τι θέλεις για τις αποφάσεις των δημόσιων φορέων. Διαβάζει μόνο δημόσια δεδομένα.

## Claude

**Claude (web ή desktop):** Ρυθμίσεις → **Connectors → Add custom connector**, όνομα «Διαύγεια» και διεύθυνση `https://diavgeia-mcp.mariosant.dev/mcp`.

**Claude Code:**

```sh
claude mcp add --transport http diavgeia https://diavgeia-mcp.mariosant.dev/mcp
```

Ο πηγαίος κώδικας του `diavgeia-mcp` είναι διαθέσιμος στο [GitHub](https://github.com/mariosant/diavgeia-mcp) — μπορείς να το τρέξεις και τοπικά στον υπολογιστή σου.
