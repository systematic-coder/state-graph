//! Name rules shared by the checks and the generator.

/// `stale_answer` becomes `StaleAnswer`: split on `_`, capitalise each part, join.
pub fn upper_camel(reason: &str) -> String {
    reason
        .split('_')
        .filter(|part| !part.is_empty())
        .map(|part| {
            let mut chars = part.chars();
            match chars.next() {
                Some(first) => first.to_ascii_uppercase().to_string() + chars.as_str(),
                None => String::new(),
            }
        })
        .collect()
}
