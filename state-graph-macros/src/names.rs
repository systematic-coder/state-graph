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

/// The refusal enum of a `same` group function: `queue_up` gives `QueueUpRefusal`. Only the
/// last path segment counts, so `rules::queue_up` gives the same name.
pub fn same_refusal_name(function: &syn::Path) -> String {
    let last = function
        .segments
        .last()
        .map(|segment| segment.ident.to_string())
        .unwrap_or_default();
    format!("{}Refusal", upper_camel(last.trim_start_matches("r#")))
}
