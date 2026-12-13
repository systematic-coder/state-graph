use proc_macro::TokenStream;

// Not wired into `machine` until Task 4; allowed as dead code until then.
#[cfg_attr(not(test), allow(dead_code))]
mod checks;
#[cfg_attr(not(test), allow(dead_code))]
mod model;
#[cfg_attr(not(test), allow(dead_code))]
mod parse;

/// Stub until the `machine!` table is implemented.
#[proc_macro]
pub fn machine(_input: TokenStream) -> TokenStream {
    "compile_error!(\"not implemented\");"
        .parse()
        .unwrap_or_default()
}
