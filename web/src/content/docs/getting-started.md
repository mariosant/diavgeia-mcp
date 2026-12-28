---
title: "Πρώτα βήματα"
description: "Εγκατάστησε το diavgeia-mcp, σύνδεσέ το με τον AI βοηθό σου και κάνε την πρώτη σου ερώτηση."
order: 1
---

Χρειάζεσαι δύο πράγματα: έναν AI βοηθό που υποστηρίζει MCP servers (για παράδειγμα το [OpenCode](https://opencode.ai) ή το Claude Desktop) και έναν υπολογιστή με macOS, Linux ή Windows. Η ρύθμιση παίρνει λίγα λεπτά και γίνεται μία φορά.

## 1. Εγκατάστησε το πρόσθετο

Άνοιξε ένα τερματικό και τρέξε την εντολή για το σύστημά σου.

```sh
# macOS ή Linux
curl --proto '=https' --tlsv1.2 -LsSf \
  https://github.com/mariosant/diavgeia-mcp/releases/latest/download/diavgeia-mcp-installer.sh | sh
```

```powershell
# Windows (PowerShell)
powershell -ExecutionPolicy Bypass -c "irm https://github.com/mariosant/diavgeia-mcp/releases/latest/download/diavgeia-mcp-installer.ps1 | iex"
```

Αν προτιμάς να μη χρησιμοποιήσεις script, κατέβασε το αρχείο για το σύστημά σου από τη [σελίδα Releases](https://github.com/mariosant/diavgeia-mcp/releases), αποσυμπίεσέ το και βάλε το `diavgeia-mcp` κάπου στο `PATH` σου.

Για να δεις ότι δουλεύει, τρέξε `diavgeia-mcp --help` σε ένα νέο παράθυρο τερματικού.

## 2. Σύνδεσε τον βοηθό σου

Πες στον βοηθό σου να ξεκινά το πρόσθετο. Στο [OpenCode](https://opencode.ai), πρόσθεσε αυτό στο `opencode.json` σου:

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

Οι περισσότεροι άλλοι βοηθοί χρησιμοποιούν μια παρόμοια ενότητα `mcpServers` στις ρυθμίσεις τους:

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

Δεν ξέρεις πού μπαίνει; Ψάξε «MCP servers» στις ρυθμίσεις του βοηθού σου ή δες την τεκμηρίωσή του για τοπικό MCP server. Αν δεν εμφανίσει αμέσως τον νέο server, κάνε επανεκκίνηση στον βοηθό.

## 3. Κάνε την πρώτη σου ερώτηση

Άνοιξε μια νέα συνομιλία και ρώτησε κάτι σαν:

> Ποιες αποφάσεις πήρε ο Δήμος Αθηναίων την τελευταία εβδομάδα;

Ο βοηθός θα ψάξει στη Διαύγεια και θα σου δείξει τι βρήκε: κάθε καταχώριση έχει τον κωδικό της απόφασης (ΑΔΑ), το θέμα, πότε εκδόθηκε και αναρτήθηκε, τον φορέα, το είδος της απόφασης και σύνδεσμο για το επίσημο PDF.

Από εκεί και πέρα:

- Ζήτα του να **ανοίξει μία** με τον ΑΔΑ της — για παράδειγμα *«Τι είναι η απόφαση ΡΒΠΕ7ΛΞ-Ν1Ζ;»*.
- Ζήτα του να **περιορίσει την αναζήτηση** σε περίοδο, φορέα, λέξη-κλειδί ή ποσό.
- Δες το [Τι μπορείς να ρωτήσεις](/docs/what-you-can-ask/) για περισσότερες ιδέες και τα [Χρήσιμα να ξέρεις](/docs/good-to-know/) για ταχύτητα και όρια.
