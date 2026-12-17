//! The body of `transition_with`: one arm per row, matched on (state kind, input kind)
//! by reference, with no wildcard. Parts an arm does not use are bound as `_`.

use super::{local, refusal_variant, row_enum, row_refusal_enum};
use crate::model::{RowDecl, Table, Unchanged};
use proc_macro2::TokenStream;
use quote::quote;
use syn::Error;

pub fn body(table: &Table) -> TokenStream {
    let arms = table.rows.iter().map(|row| arm(row, table));
    // Generated locals are mixed-site, so a row function named `state` is still that function.
    let (state, input) = (local("state"), local("input"));
    quote! {
        match (#state, #input) {
            #(#arms)*
        }
    }
}

fn arm(row: &RowDecl, table: &Table) -> TokenStream {
    match &row.function {
        Some(function) => function_arm(row, function, table),
        None => plain_arm(row),
    }
}

/// A row with no function: a unit state, or one refusal. The checks guarantee one of
/// the two shapes; anything else is reported rather than generated.
fn plain_arm(row: &RowDecl) -> TokenStream {
    let (state, input) = (&row.state, &row.input);
    match (row.targets.as_slice(), row.refusals.as_slice()) {
        ([], []) if matches!(row.unchanged, Unchanged::Always(_)) => quote! {
            (State::#state(_), Input::#input(_)) => ::state_graph::Step::Unchanged,
        },
        ([target], []) => quote! {
            (State::#state(_), Input::#input(_)) =>
                ::state_graph::Step::Moved(State::#target(#target)),
        },
        ([], [reason]) => {
            let variant = refusal_variant(&reason.to_string());
            quote! {
                (State::#state(_), Input::#input(_)) =>
                    ::state_graph::Step::Refused(Refusal::#variant),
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
/// The function is first bound to a typed function pointer, so a wrong signature is one
/// type error at the function's name in the table.
fn function_arm(row: &RowDecl, function: &syn::Path, table: &Table) -> TokenStream {
    let shared = table.shared.as_ref();
    // A row that can only enter states without shared data gets `&Books`: whatever it
    // wrote would be lost, so writing is a type error. Any other row gets `&mut Books`.
    let read_only = shared.is_some_and(|shared| {
        !row.targets.is_empty()
            && row
                .targets
                .iter()
                .all(|target| shared.except.contains(target))
    });
    let (state, input) = (&row.state, &row.input);
    let result = row_enum(&row.state, &row.input);
    let refusal_enum = row_refusal_enum(&row.state, &row.input);
    let (s, i, t) = (local("s"), local("i"), local("t"));
    let (reason, pointer) = (local("reason"), local("row"));
    let mut outcomes: Vec<TokenStream> = row
        .targets
        .iter()
        .map(|target| {
            quote! {
                ::core::result::Result::Ok(#result::#target(#t)) =>
                    ::state_graph::Step::Moved(State::#target(#t)),
            }
        })
        .collect();
    if matches!(row.unchanged, Unchanged::Decided) {
        outcomes.push(quote! {
            ::core::result::Result::Ok(#result::Unchanged) => ::state_graph::Step::Unchanged,
        });
    } else if row.targets.is_empty() {
        let never = local("never");
        outcomes.push(quote! { ::core::result::Result::Ok(#never) => match #never {}, });
    }
    // The shared data, when declared, is the third parameter.
    let (shared_param, shared_arg) = match shared.map(|shared| &shared.ty) {
        Some(ty) => (
            if read_only {
                quote! { , &#ty }
            } else {
                quote! { , &mut #ty }
            },
            {
                let shared = local("shared");
                quote! { , #shared }
            },
        ),
        None => (TokenStream::new(), TokenStream::new()),
    };
    quote! {
        (State::#state(#s), Input::#input(#i)) => {
            let #pointer: fn(&#state, &#input #shared_param)
                -> ::core::result::Result<#result, #refusal_enum> = #function;
            match #pointer(#s, #i #shared_arg) {
                #(#outcomes)*
                ::core::result::Result::Err(#reason) =>
                    ::state_graph::Step::Refused(#reason.into()),
            }
        },
    }
}
