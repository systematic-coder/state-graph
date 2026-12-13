use proc_macro::TokenStream;
use syn::parse_macro_input;

mod checks;
mod expand;
mod model;
mod names;
mod parse;

/// Declares a state machine: parses the table, checks it, and generates the
/// types, `transition`, `Refusal` and the graph.
#[proc_macro]
pub fn machine(input: TokenStream) -> TokenStream {
    let table = parse_macro_input!(input as model::Table);
    if let Err(error) = checks::check(&table) {
        return error.to_compile_error().into();
    }
    expand::expand(&table).into()
}
