use std::path::Path;

/// Match over string using Windows `PowerShell` `-Like` syntax.
///
/// Only implements `*`. Always case-insensitive.
pub fn glob_match(input: &str, pattern: &str, case_sensitive: bool) -> bool {
    let (input, pattern) = if case_sensitive {
        (input.to_string(), pattern.to_string())
    } else {
        (input.to_lowercase(), pattern.to_lowercase())
    };

    if !pattern.contains('*') {
        return input == pattern;
    }

    let parts: Vec<&str> = pattern.split('*').collect();
    let mut pos = 0;

    for (i, part) in parts.iter().enumerate() {
        if part.is_empty() {
            continue;
        }
        match input[pos..].find(part) {
            Some(found) if i == 0 && found != 0 => return false,
            Some(found) => pos += found + part.len(),
            None => return false,
        }
    }

    if !pattern.ends_with('*')
        && let Some(last) = parts.last()
        && !last.is_empty()
        && !input.ends_with(last)
    {
        return false;
    }

    true
}

/// Check if input matches ANY of the given patterns.
pub fn matches_any(input: &str, patterns: &[String]) -> bool {
    patterns.iter().any(|p| glob_match(input, p, false))
}

/// Parse a `;`-delimited string or a file path into a list of patterns.
pub fn parse_patterns(value: &str) -> Vec<String> {
    if Path::new(value).is_file()
        && let Ok(contents) = std::fs::read_to_string(value)
    {
        return contents
            .lines()
            .map(str::trim)
            .filter(|l| !l.is_empty() && !l.starts_with('#'))
            .map(String::from)
            .collect();
    }

    value
        .split(';')
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(String::from)
        .collect()
}
