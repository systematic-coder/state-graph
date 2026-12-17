//! Code generation for a checked `machine!` table. The generated items are
//! plain Rust compiled in the consumer's crate: the state and input types, the
//! row types, `Refusal`, and the `Machine` impl with `transition` and the graph.

mod graph;
mod transition;
mod types;

use crate::model::Table;
use crate::names::upper_camel;
use proc_macro2::{Span, TokenStream};
use quote::{format_ident, quote, ToTokens};
use std::collections::BTreeSet;
use syn::{Ident, LitStr, Type};

pub fn expand(table: &Table) -> TokenStream {
    let items = types::items(table);
    let graph = graph::graph(table);
    let transition = transition::body(table);
    let names = types::name_fns(table);
    let machine = &table.name;
    quote! {
        #items

        pub struct #machine;

        impl ::state_graph::__private::Sealed for #machine {}

        impl ::state_graph::Machine for #machine {
            type State = State;
            type Input = Input;
            type Shared = ::state_graph::NoShared;
            type Given = ::state_graph::NoGiven;
            type Effect = ::state_graph::NoEffect;
            type SharedNow<'a> = &'a ::state_graph::NoShared;
            type Refusal = Refusal;
            const GRAPH: &'static ::state_graph::Graph = #graph;

            fn shared_now<'a>(
                _state: &State,
                shared: &'a ::state_graph::NoShared,
            ) -> &'a ::state_graph::NoShared
            where
                Self: 'a,
            {
                shared
            }

            fn transition_with(
                state: &State,
                _shared: &mut ::state_graph::NoShared,
                input: &Input,
                _given: &::state_graph::NoGiven,
            ) -> ::state_graph::Step<State, Refusal> {
                #transition
            }

            fn react_with(
                _change: &::state_graph::Change<'_, Self>,
            ) -> ::std::vec::Vec<::state_graph::NoEffect> {
                ::std::vec::Vec::new()
            }

            #names
        }
    }
}

/// The derive list the declaration asked for, or nothing.
fn derive_attr(table: &Table) -> TokenStream {
    let derives = &table.derives;
    if derives.is_empty() {
        TokenStream::new()
    } else {
        quote!(#[derive(#(#derives),*)])
    }
}

/// The result enum of a row with a function: `StateInput`.
fn row_enum(state: &Ident, input: &Ident) -> Ident {
    format_ident!("{}{}", state, input)
}

/// The refusal enum of a row with a function: `StateInputRefusal`.
fn row_refusal_enum(state: &Ident, input: &Ident) -> Ident {
    format_ident!("{}{}Refusal", state, input)
}

/// The variant of `Refusal` (and of a row's refusal enum) for a reason.
fn refusal_variant(reason: &str) -> Ident {
    Ident::new(&upper_camel(reason), Span::call_site())
}

/// Each distinct refusal reason, in the order the rows first use it.
fn refusal_reasons(table: &Table) -> Vec<String> {
    let mut seen = BTreeSet::new();
    let mut reasons = Vec::new();
    for reason in table.rows.iter().flat_map(|row| row.refusals.iter()) {
        let text = reason.to_string();
        if seen.insert(text.clone()) {
            reasons.push(text);
        }
    }
    reasons
}

/// A field or kind name as an identifier the generated code can declare. A field
/// named like a keyword (`type`) becomes a raw identifier (`r#type`).
fn field_ident(name: &Ident) -> Ident {
    let text = name.to_string();
    if syn::parse_str::<Ident>(&text).is_ok() {
        name.clone()
    } else {
        Ident::new_raw(&text, name.span())
    }
}

/// A local the generated code binds. Mixed-site spans keep it apart from the
/// names the user writes, so a user's path cannot be shadowed by a generated local.
fn local(name: &str) -> Ident {
    Ident::new(name, Span::mixed_site())
}

/// The type exactly as the field string records it, e.g. `Vec < u8 >`.
fn type_text(ty: &Type) -> String {
    ty.to_token_stream().to_string()
}

fn lit(text: &str) -> LitStr {
    LitStr::new(text, Span::call_site())
}
