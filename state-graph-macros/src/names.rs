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

/// The part of a group function's name its types are built from: `queue_up` gives `QueueUp`.
/// Only the last path segment counts, so `rules::queue_up` gives the same name.
fn function_stem(function: &syn::Path) -> String {
    let last = function
        .segments
        .last()
        .map(|segment| segment.ident.to_string())
        .unwrap_or_default();
    upper_camel(last.trim_start_matches("r#"))
}

/// The refusal enum of a group function: `queue_up` gives `QueueUpRefusal`.
pub fn group_refusal_name(function: &syn::Path) -> String {
    format!("{}Refusal", function_stem(function))
}

/// The result enum of a group function: `queue_up` gives `QueueUpResult`.
pub fn group_result_name(function: &syn::Path) -> String {
    format!("{}Result", function_stem(function))
}
