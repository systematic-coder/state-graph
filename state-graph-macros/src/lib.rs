use proc_macro::TokenStream;

/// Stub until the `machine!` table is implemented.
#[proc_macro]
pub fn machine(_input: TokenStream) -> TokenStream {
    "compile_error!(\"not implemented\");"
        .parse()
        .unwrap_or_default()
}
