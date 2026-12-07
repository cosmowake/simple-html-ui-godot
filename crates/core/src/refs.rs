//! Files that a page or stylesheet names, so that they can be put into an exported game.

/// As written: relative to the page, most of the time. May find too much, like something inside a
/// comment.
pub fn refs(text: &str) -> Vec<String> {
    let lower = text.to_ascii_lowercase(); // has the same byte positions
    let mut found: Vec<String> = vec![];
    for before in ["url(", "src", "href", "@import"] {
        for (at, _) in lower.match_indices(before) {
            let mut rest = text[at + before.len()..].trim_start();
            if matches!(before, "src" | "href") {
                match rest.strip_prefix('=') {
                    Some(value) => rest = value.trim_start(),
                    None => continue,
                }
            }
            let name = match rest.chars().next() {
                Some(quote @ ('"' | '\'')) => rest[1..].split(quote).next(),
                _ => rest.split(|c: char| c.is_whitespace() || matches!(c, ')' | '>' | ';' | '(')).next(),
            };
            let name = name.unwrap_or_default();
            let is_file = !name.is_empty() && !name.starts_with('#') && !name.eq_ignore_ascii_case("url");
            let is_here = !name.contains(':') || name.starts_with("res://");
            if is_file && is_here && !found.iter().any(|f| f == name) {
                found.push(name.into());
            }
        }
    }
    found
}
