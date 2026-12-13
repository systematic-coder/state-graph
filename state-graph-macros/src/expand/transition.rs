//! The body of `transition`: one arm per row, matched on (state kind, input kind),
//! with no wildcard. Parts an arm does not use are bound as `_s` / `_i`.

use super::{refusal_variant, row_enum};
use crate::model::{RowDecl, Table};
use proc_macro2::TokenStream;
use quote::quote;
use syn::Error;

pub fn body(table: &Table) -> TokenStream {
    let arms = table.rows.iter().map(arm);
    quote! {
        match (state, input) {
            #(#arms)*
        }
    }
}

fn arm(row: &RowDecl) -> TokenStream {
    match &row.function {
        Some(function) => function_arm(row, function),
        None => plain_arm(row),
    }
}

/// A row with no function: a unit state, or one refusal. The checks guarantee one of
/// the two shapes; anything else is reported rather than generated.
fn plain_arm(row: &RowDecl) -> TokenStream {
    let (state, input) = (&row.state, &row.input);
    match (row.targets.as_slice(), row.refusals.as_slice()) {
        ([target], []) => quote! {
            (State::#state(_s), Input::#input(_i)) =>
                ::state_graph::Step::Moved(State::#target(#target)),
        },
        ([], [reason]) => {
            let variant = refusal_variant(&reason.to_string());
            quote! {
                (State::#state(s), Input::#input(_i)) =>
                    ::state_graph::Step::Refused(State::#state(s), Refusal::#variant),
            }
        }
        _ => Error::new(
            row.span,
            "internal: a row without a function has one plain shape",
        )
        .to_compile_error(),
    }
}

/// A row with a function: the function decides, and each outcome maps to its state.
fn function_arm(row: &RowDecl, function: &syn::Path) -> TokenStream {
    let (state, input) = (&row.state, &row.input);
    let result = row_enum(&row.state, &row.input);
    let outcomes: Vec<TokenStream> = if row.targets.is_empty() {
        vec![quote! { Ok(never) => match never {}, }]
    } else {
        row.targets
            .iter()
            .map(|target| {
                quote! {
                    Ok(#result::#target(t)) =>
                        ::state_graph::Step::Moved(State::#target(t)),
                }
            })
            .collect()
    };
    quote! {
        (State::#state(s), Input::#input(i)) => match #function(s, &i) {
            #(#outcomes)*
            Err((s, reason)) => ::state_graph::Step::Refused(State::#state(s), reason.into()),
        },
    }
}
