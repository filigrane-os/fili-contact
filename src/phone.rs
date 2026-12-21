// Phone numbers as keys: the same number written "06 12 34 56 78", "+33 6 12 34 56 78" or "0033612345678" is one key,
// "+33612345678" (E.164). A national number (a leading 0) takes the country of the user's region: FILI_PHONE_REGION, else the
// territory of LC_ALL, LC_TELEPHONE or LANG ("fr_FR.UTF-8" -> FR). A number that cannot be made international (a short code,
// an unknown region) stays as its digits: it still merges with the same digits elsewhere.

/// Calling code of a region, and whether its national numbers start with a trunk 0 that the international form drops
fn region(territory: &str) -> Option<(&'static str, bool)> {
    Some(match territory {
        "FR" | "MC" => ("33", true),
        "BE" => ("32", true),
        "CH" | "LI" => ("41", true),
        "DE" => ("49", true),
        "AT" => ("43", true),
        "GB" | "UK" => ("44", true),
        "IE" => ("353", true),
        "NL" => ("31", true),
        "SE" => ("46", true),
        "FI" => ("358", true),
        "MA" => ("212", true),
        "DZ" => ("213", true),
        "TN" => ("216", false),
        "IT" => ("39", false),
        "ES" => ("34", false),
        "PT" => ("351", false),
        "LU" => ("352", false),
        "DK" => ("45", false),
        "NO" => ("47", false),
        "US" | "CA" => ("1", false),
        _ => return None,
    })
}

/// The territory of the user (two capital letters), from `FILI_PHONE_REGION` or the locale
pub fn user_territory() -> String {
    if let Ok(r) = std::env::var("FILI_PHONE_REGION")
        && !r.is_empty()
    {
        return r.to_uppercase();
    }
    ["LC_ALL", "LC_TELEPHONE", "LANG"]
        .iter()
        .filter_map(|k| std::env::var(k).ok())
        .find_map(|v| {
            let t: String = v.split(['.', '@']).next()?.split('_').nth(1)?.to_string();
            (t.len() == 2).then(|| t.to_uppercase())
        })
        .unwrap_or_default()
}

/// The key of a phone number (E.164 when it can be made international), None when it holds no digits worth keeping
pub fn key(raw: &str, territory: &str) -> Option<String> {
    let raw = raw.trim();
    let raw = raw.strip_prefix("tel:").unwrap_or(raw);
    // An extension or a pause (";ext=", "p", "w", ",") ends the number
    let raw = raw.split([';', ',', 'p', 'w', 'x']).next().unwrap_or("");
    // "+33 (0)6…": the trunk 0 written for national callers
    let raw = &raw.replace("(0)", "");
    let plus = raw.trim_start().starts_with('+');
    if raw
        .chars()
        .any(|c| !(c.is_ascii_digit() || " +-.()/\u{a0}".contains(c)))
    {
        return None;
    }
    let digits: String = raw.chars().filter(char::is_ascii_digit).collect();
    if digits.len() < 3 {
        return None;
    }
    if plus {
        return (8..=15)
            .contains(&digits.len())
            .then(|| format!("+{digits}"));
    }
    if let Some(rest) = digits.strip_prefix("00") {
        return (8..=15)
            .contains(&rest.len())
            .then(|| format!("+{rest}"))
            .or(Some(digits));
    }
    if let Some((code, trunk)) = region(territory) {
        if trunk && digits.starts_with('0') && (9..=11).contains(&digits.len()) {
            return Some(format!("+{code}{}", &digits[1..]));
        }
        if !trunk && code == "1" && digits.len() == 10 && !digits.starts_with(['0', '1']) {
            return Some(format!("+1{digits}"));
        }
        if !trunk && code != "1" && (8..=11).contains(&digits.len()) {
            return Some(format!("+{code}{digits}"));
        }
    }
    Some(digits)
}

/// A key as people read it: French numbers by pairs ("+33 6 12 34 56 78"), the others as they are
pub fn display(key: &str) -> String {
    if let Some(rest) = key.strip_prefix("+33")
        && rest.len() == 9
    {
        let mut out = format!("+33 {}", &rest[..1]);
        for pair in rest.as_bytes()[1..].chunks(2) {
            out.push(' ');
            out.push_str(std::str::from_utf8(pair).unwrap_or(""));
        }
        return out;
    }
    key.to_string()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_same_number_written_three_ways_is_one_key() {
        for raw in [
            "06 12 34 56 78",
            "+33 6 12 34 56 78",
            "0033612345678",
            "+33 (0)6.12.34.56.78",
            "tel:+33612345678",
        ] {
            assert_eq!(key(raw, "FR").as_deref(), Some("+33612345678"), "{raw}");
        }
    }

    #[test]
    fn national_numbers_follow_the_region() {
        assert_eq!(key("030 1234567", "DE").as_deref(), Some("+49301234567"));
        assert_eq!(key("(212) 555-0100", "US").as_deref(), Some("+12125550100"));
        assert_eq!(
            key("06 12 34 56 78", "").as_deref(),
            Some("0612345678"),
            "no region: the digits"
        );
    }

    #[test]
    fn short_codes_and_garbage() {
        assert_eq!(key("38100", "FR").as_deref(), Some("38100"));
        assert_eq!(key("abc", "FR"), None);
        assert_eq!(key("12", "FR"), None);
        assert_eq!(
            key("+33 6 12 34 56 78;ext=12", "FR").as_deref(),
            Some("+33612345678")
        );
    }

    #[test]
    fn french_numbers_read_by_pairs() {
        assert_eq!(display("+33612345678"), "+33 6 12 34 56 78");
        assert_eq!(display("+4930123"), "+4930123");
    }
}
