//! Pencarian teks untuk daftar produk dengan aturan yang sama seperti
//! `src/search.ts`: setiap kata kunci harus cocok dengan salah satu kata pada
//! kolom yang dicari. Cocok berarti sama, berawalan, atau mirip karena salah
//! ketik ("roler" → "roller", "starter" → "stator").

fn normalize(value: &str) -> String {
    let mut out = String::with_capacity(value.len());
    let mut space = false;
    for ch in value.chars() {
        let lower = ch.to_lowercase().next().unwrap_or(ch);
        if lower.is_ascii_alphanumeric() {
            out.push(lower);
            space = false;
        } else if !space && !out.is_empty() {
            out.push(' ');
            space = true;
        }
    }
    out.trim_end().to_string()
}

/// Kata kunci yang sudah dibersihkan dari tanda baca dan huruf besar.
pub fn tokens(query: &str) -> Vec<String> {
    normalize(query)
        .split_whitespace()
        .map(str::to_string)
        .collect()
}

fn is_number(token: &str) -> bool {
    !token.is_empty() && token.chars().all(|ch| ch.is_ascii_digit())
}

/// Jarak salah ketik yang masih diterima; angka harus sama persis.
fn fuzzy_limit(token: &str) -> usize {
    if is_number(token) {
        return 0;
    }
    let len = token.chars().count();
    if len >= 7 {
        2
    } else if len >= 4 {
        1
    } else {
        0
    }
}

/// Levenshtein dengan batas: berhenti begitu jaraknya jelas melebihi `limit`.
fn distance(a: &[char], b: &[char], limit: usize) -> usize {
    if a.len().abs_diff(b.len()) > limit {
        return limit + 1;
    }
    let mut previous: Vec<usize> = (0..=b.len()).collect();
    let mut current: Vec<usize> = vec![0; b.len() + 1];
    for i in 1..=a.len() {
        current[0] = i;
        let mut best = i;
        for j in 1..=b.len() {
            let cost = usize::from(a[i - 1] != b[j - 1]);
            current[j] = (previous[j] + 1)
                .min(current[j - 1] + 1)
                .min(previous[j - 1] + cost);
            best = best.min(current[j]);
        }
        if best > limit {
            return limit + 1;
        }
        std::mem::swap(&mut previous, &mut current);
    }
    previous[b.len()]
}

fn word_score(token: &[char], token_text: &str, word: &str, fuzzy: bool) -> Option<f64> {
    if word == token_text {
        return Some(0.0);
    }
    if word.starts_with(token_text) {
        return Some(1.0);
    }
    // Kata kunci yang lebih panjang dari katanya (mis. "starters" → "starter").
    if !is_number(token_text) && word.chars().count() >= 4 && token_text.starts_with(word) {
        return Some(1.4);
    }
    if token.len() >= 4 && word.contains(token_text) {
        return Some(2.0);
    }
    if !fuzzy {
        return None;
    }
    let limit = fuzzy_limit(token_text);
    if limit == 0 {
        return None;
    }
    let word_chars: Vec<char> = word.chars().collect();
    let distance = distance(token, &word_chars, limit);
    if distance <= limit {
        Some(3.0 + distance as f64)
    } else {
        None
    }
}

/// Skor kecocokan (makin kecil makin cocok) atau `None` bila ada kata kunci
/// yang tidak ditemukan. `fields` berisi (teks, bobot, boleh mirip).
pub fn score(query: &str, fields: &[(&str, f64, bool)]) -> Option<f64> {
    let tokens = tokens(query);
    if tokens.is_empty() {
        return Some(0.0);
    }
    let mut total = 0.0;
    for token in &tokens {
        let token_chars: Vec<char> = token.chars().collect();
        let mut best: Option<f64> = None;
        for (text, weight, fuzzy) in fields {
            let normalized = normalize(text);
            for word in normalized.split_whitespace() {
                if let Some(value) = word_score(&token_chars, token, word, *fuzzy) {
                    let weighted = value + weight;
                    best = Some(best.map_or(weighted, |current: f64| current.min(weighted)));
                }
            }
        }
        total += best?;
    }
    Some(total)
}

#[cfg(test)]
mod tests {
    use super::*;

    const SPOOL: &[(&str, f64, bool)] = &[
        ("Spool Assy - Verza 150 / Megapro New FI 2014", 0.0, true),
        ("Stator Assy - Verza 150 / Megapro New FI", 1.5, true),
        ("SPR-101", 2.5, true),
        ("Kelistrikan", 3.0, true),
    ];

    const ROLLER: &[(&str, f64, bool)] = &[
        ("Roller Set - Vario 125 / 150 / Genio", 0.0, true),
        ("", 1.5, true),
        ("SPR-102", 2.5, true),
        ("Transmisi", 3.0, true),
    ];

    fn matches(fields: &[(&str, f64, bool)], query: &str) -> bool {
        score(query, fields).is_some()
    }

    #[test]
    fn splits_query_ignoring_punctuation() {
        assert_eq!(
            tokens("Spool Assy - Verza 150"),
            vec!["spool", "assy", "verza", "150"]
        );
        assert!(tokens("   ").is_empty());
    }

    #[test]
    fn finds_words_in_any_order() {
        assert!(matches(SPOOL, "spool verza"));
        assert!(matches(SPOOL, "verza spool"));
        assert!(matches(SPOOL, "assy megapro 2014"));
        assert!(matches(SPOOL, "stator new fi"));
    }

    #[test]
    fn forgives_typos() {
        assert!(matches(SPOOL, "starter spool megapro"));
        assert!(matches(ROLLER, "roler vario 150"));
        assert!(matches(ROLLER, "roller vario 150"));
    }

    #[test]
    fn rejects_unrelated_or_wrong_numbers() {
        assert!(!matches(SPOOL, "kampas rem"));
        assert!(!matches(SPOOL, "spool genio"));
        assert!(!matches(ROLLER, "vario 1500"));
        assert!(matches(ROLLER, "roler genio"));
    }

    #[test]
    fn main_name_ranks_above_second_name() {
        let utama = score("kampas", &[("Kampas Rem", 0.0, true), ("", 1.5, true)]).unwrap();
        let kedua = score(
            "belakang",
            &[("Kampas Rem", 0.0, true), ("Kampas belakang", 1.5, true)],
        )
        .unwrap();
        assert!(utama < kedua);
    }

    #[test]
    fn short_words_are_not_guessed() {
        assert!(!matches(&[("Olo", 0.0, true)], "oli"));
        assert!(matches(&[("Oli Mesin", 0.0, true)], "oli mesin"));
    }
}
