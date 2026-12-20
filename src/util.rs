use chrono::{DateTime, NaiveDate};

/// Convert epoch milliseconds to an ISO `YYYY-MM-DD` date (UTC).
pub fn ms_to_date(ms: i64) -> Option<String> {
    DateTime::from_timestamp_millis(ms).map(|dt| dt.date_naive().format("%Y-%m-%d").to_string())
}

/// Convert epoch milliseconds to an ISO-8601 UTC timestamp.
pub fn ms_to_timestamp(ms: i64) -> Option<String> {
    DateTime::from_timestamp_millis(ms).map(|dt| dt.format("%Y-%m-%dT%H:%M:%SZ").to_string())
}

/// Validate a `YYYY-MM-DD` date string, returning it unchanged.
pub fn validate_date(field: &str, value: &str) -> Result<String, String> {
    let trimmed = value.trim();
    NaiveDate::parse_from_str(trimmed, "%Y-%m-%d")
        .map(|_| trimmed.to_string())
        .map_err(|_| format!("invalid {field} '{value}': expected YYYY-MM-DD"))
}

/// Normalize Greek uppercase input to plain uppercase letters without tonos
/// or dialytika, so lookups match regardless of accents.
pub fn greek_upper(input: &str) -> String {
    input
        .trim()
        .to_uppercase()
        .chars()
        .map(|c| match c {
            'Ά' | 'Α' => 'Α',
            'Έ' | 'Ε' => 'Ε',
            'Ή' | 'Η' => 'Η',
            'Ί' | 'Ϊ' | 'Ι' => 'Ι',
            'Ό' | 'Ο' => 'Ο',
            'Ύ' | 'Ϋ' | 'Υ' => 'Υ',
            'Ώ' | 'Ω' => 'Ω',
            'Σ' | 'ς' => 'Σ',
            other => other,
        })
        .collect()
}

/// Case- and accent-insensitive folding used for search matching.
pub fn fold_greek(input: &str) -> String {
    greek_upper(input)
        .chars()
        .flat_map(|c| c.to_lowercase())
        .collect()
}

/// Normalize and validate a Diavgeia ADA (`ΧΧΧΧΧ-ΧΧΧ` style).
pub fn normalize_ada(input: &str) -> Result<String, String> {
    let compact: String = input.chars().filter(|c| !c.is_whitespace()).collect();
    let normalized = greek_upper(&compact);
    let is_valid = match normalized.split_once('-') {
        Some((left, right)) => {
            !left.is_empty()
                && !right.is_empty()
                && !right.contains('-')
                && left.chars().all(is_ada_char)
                && right.chars().all(is_ada_char)
        }
        None => false,
    };
    if is_valid {
        Ok(normalized)
    } else {
        Err(format!(
            "invalid ADA '{input}': expected the form like 'ΨΘ82ΩΡΦ-7ΑΙ' (uppercase Greek letters and digits, one hyphen)"
        ))
    }
}

fn is_ada_char(c: char) -> bool {
    c.is_ascii_digit() || ('Α'..='Ω').contains(&c)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn normalizes_accents_and_lowercase_ada() {
        assert_eq!(normalize_ada(" ρβπε7λξ-ν1ζ ").expect("ada"), "ΡΒΠΕ7ΛΞ-Ν1Ζ");
        assert_eq!(normalize_ada("ψθ82ωρφ-7αι").expect("ada"), "ΨΘ82ΩΡΦ-7ΑΙ");
    }

    #[test]
    fn rejects_malformed_ada() {
        assert!(normalize_ada("BAD").is_err());
        assert!(normalize_ada("abc-def").is_err());
        assert!(normalize_ada("ΑΒΓ-ΔΕΖ-ΗΘΙ").is_err());
        assert!(normalize_ada("ΨΘ82ΩΡΦ-").is_err());
    }

    #[test]
    fn folds_greek_accents() {
        assert_eq!(fold_greek("Προϋπολογισμού"), "προυπολογισμου");
        assert_eq!(fold_greek("ΔΗΜΟΣ"), "δημοσ");
        assert_eq!(fold_greek("Δήμος"), "δημοσ");
    }

    #[test]
    fn formats_dates() {
        assert_eq!(ms_to_date(1_785_801_600_000).as_deref(), Some("2026-08-04"));
        assert_eq!(
            validate_date("from", "2026-01-01").as_deref(),
            Ok("2026-01-01")
        );
        assert!(validate_date("from", "01/01/2026").is_err());
    }
}
