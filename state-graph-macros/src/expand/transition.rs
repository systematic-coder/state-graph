//! The body of `transition_with`: one arm per row, matched on (state kind, input kind)
//! by reference, with no wildcard. Parts an arm does not use are bound as `_`.

use super::{local, refusal_variant, row_enum, row_refusal_enum};
use crate::model::{RowDecl, Table, Unchanged};
use crate::names::{group_refusal_name, group_result_name};
use proc_macro2::TokenStream;
use quote::{quote, quote_spanned};
use syn::Error;
use syn::Ident;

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
        Some(function) if row.group_function().is_some() => {
            group_function_arm(row, function, table)
        }
        Some(function) => function_arm(row, function, table),
        None if row.same => same_arm(row, table),
        None => plain_arm(row),
    }
}

/// The last row function parameter when the machine declares `given`: `, &Given` and
/// the argument that fills it.
fn given_parts(table: &Table) -> (TokenStream, TokenStream) {
    if table.given.is_empty() {
        (TokenStream::new(), TokenStream::new())
    } else {
        let given = local("given");
        (quote! { , &Given }, quote! { , #given })
    }
}

/// The state again, for a `same` row: a unit state is rebuilt, a state with data is cloned
/// by a call spanned at the row, so a state that is not `Clone` is one E0277 there.
fn stay(row: &RowDecl, table: &Table) -> TokenStream {
    let state = &row.state;
    let is_unit = table
        .states
        .iter()
        .any(|kind| kind.name == *state && kind.fields.is_empty());
    if is_unit {
        quote! { State::#state(#state) }
    } else {
        let s = local("s");
        quote_spanned! { row.span=>
            State::#state({
                fn again<T: ::core::clone::Clone>(value: &T) -> T {
                    ::core::clone::Clone::clone(value)
                }
                again(#s)
            })
        }
    }
}

/// `A + X => same;`: stays in the state, changes nothing, and is a move.
fn same_arm(row: &RowDecl, table: &Table) -> TokenStream {
    let (state, input) = (&row.state, &row.input);
    let rebuilt = stay(row, table);
    let s = local("s");
    quote! {
        (State::#state(#s), Input::#input(_)) => {
            let _ = #s;
            ::state_graph::Step::Moved(#rebuilt)
        },
    }
}

/// A group function: it gets the input, the shared data and the given facts, never the state,
/// and answers with one of its own results or refusals. Each outcome maps to its step.
fn group_function_arm(row: &RowDecl, function: &syn::Path, table: &Table) -> TokenStream {
    let (state, input) = (&row.state, &row.input);
    let call_site = proc_macro2::Span::call_site();
    let refusal_enum = Ident::new(&group_refusal_name(function), call_site);
    let (s, i, t) = (local("s"), local("i"), local("t"));
    let (reason, pointer) = (local("reason"), local("row"));
    let (shared_param, shared_arg) = shared_parts(row, table);
    let (given_param, given_arg) = given_parts(table);
    let (result_type, outcomes) = if row.group_function_only_stays() {
        let stay = stay(row, table);
        (
            quote! { () },
            vec![quote! { ::core::result::Result::Ok(()) => ::state_graph::Step::Moved(#stay), }],
        )
    } else {
        let result = Ident::new(&group_result_name(function), call_site);
        let mut outcomes = if row.same {
            let stay = stay(row, table);
            vec![quote! {
                ::core::result::Result::Ok(#result::Same) => ::state_graph::Step::Moved(#stay),
            }]
        } else {
            row.targets
                .iter()
                .map(|target| {
                    quote! {
                        ::core::result::Result::Ok(#result::#target(#t)) =>
                            ::state_graph::Step::Moved(State::#target(#t)),
                    }
                })
                .collect()
        };
        if let Some(outcome) = unchanged_outcome(row, &result) {
            outcomes.push(outcome);
        } else if outcomes.is_empty() {
            let never = local("never");
            outcomes.push(quote! { ::core::result::Result::Ok(#never) => match #never {}, });
        }
        (quote! { #result }, outcomes)
    };
    quote! {
        (State::#state(#s), Input::#input(#i)) => {
            let _ = #s;
            let #pointer: fn(&#input #shared_param #given_param)
                -> ::core::result::Result<#result_type, #refusal_enum> = #function;
            match #pointer(#i #shared_arg #given_arg) {
                #(#outcomes)*
                ::core::result::Result::Err(#reason) =>
                    ::state_graph::Step::Refused(#reason.into()),
            }
        },
    }
}

/// The outcome for `Result::Unchanged` when the row lists `unchanged`.
fn unchanged_outcome(row: &RowDecl, result: &Ident) -> Option<TokenStream> {
    matches!(row.unchanged, Unchanged::Decided).then(|| {
        quote! {
            ::core::result::Result::Ok(#result::Unchanged) => ::state_graph::Step::Unchanged,
        }
    })
}

/// The shared data parameter of a row or group function, when the machine declares any, and
/// the argument that fills it. A function that can only enter states without shared data gets
/// `&Books`: whatever it wrote would be lost, so writing is a type error. Any other gets
/// `&mut Books`.
fn shared_parts(row: &RowDecl, table: &Table) -> (TokenStream, TokenStream) {
    let Some(shared) = table.shared.as_ref() else {
        return (TokenStream::new(), TokenStream::new());
    };
    let ty = &shared.ty;
    let read_only = !row.same
        && !row.targets.is_empty()
        && row
            .targets
            .iter()
            .all(|target| shared.except.contains(target));
    let arg = local("shared");
    if read_only {
        (quote! { , &#ty }, quote! { , #arg })
    } else {
        (quote! { , &mut #ty }, quote! { , #arg })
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
    if let Some(outcome) = unchanged_outcome(row, &result) {
        outcomes.push(outcome);
    } else if row.targets.is_empty() {
        let never = local("never");
        outcomes.push(quote! { ::core::result::Result::Ok(#never) => match #never {}, });
    }
    let (shared_param, shared_arg) = shared_parts(row, table);
    let (given_param, given_arg) = given_parts(table);
    quote! {
        (State::#state(#s), Input::#input(#i)) => {
            let #pointer: fn(&#state, &#input #shared_param #given_param)
                -> ::core::result::Result<#result, #refusal_enum> = #function;
            match #pointer(#s, #i #shared_arg #given_arg) {
                #(#outcomes)*
                ::core::result::Result::Err(#reason) =>
                    ::state_graph::Step::Refused(#reason.into()),
            }
        },
    }
}
