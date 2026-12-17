//! What the machine's shared data adds to the generated code: the types, `shared_now`,
//! the parameter of `transition_with`.

use super::local;
use crate::model::Table;
use proc_macro2::TokenStream;
use quote::{quote, quote_spanned};
use syn::spanned::Spanned;

/// `Shared`: the declared type, or `NoShared`.
fn ty(table: &Table) -> TokenStream {
    match &table.shared {
        Some(shared) => {
            let ty = &shared.ty;
            quote! { #ty }
        }
        None => quote! { ::state_graph::NoShared },
    }
}

/// `type Shared = ..;` spanned at the type the author wrote, so a rustc error about it
/// (a private type, a missing `Clone`) points at the `shared:` line.
pub fn assoc_type(table: &Table) -> TokenStream {
    match &table.shared {
        Some(shared) => {
            let ty = &shared.ty;
            quote_spanned! { ty.span()=> type Shared = #ty; }
        }
        None => quote! { type Shared = ::state_graph::NoShared; },
    }
}

/// True when some final state has no shared data.
fn has_except(table: &Table) -> bool {
    table
        .shared
        .as_ref()
        .is_some_and(|shared| !shared.except.is_empty())
}

/// `type SharedNow<'a> = ..;`, spanned like `assoc_type`.
pub fn assoc_now_type(table: &Table) -> TokenStream {
    let now = now_type(table);
    match &table.shared {
        Some(shared) => {
            quote_spanned! { shared.ty.span()=> type SharedNow<'a> = #now where Self: 'a; }
        }
        None => quote! { type SharedNow<'a> = #now where Self: 'a; },
    }
}

/// `SharedNow<'a>`: `&'a Shared`, or `Option<&'a Shared>` when `except` is used.
fn now_type(table: &Table) -> TokenStream {
    let ty = ty(table);
    if has_except(table) {
        quote! { ::core::option::Option<&'a #ty> }
    } else {
        quote! { &'a #ty }
    }
}

/// `shared_now`: `None` in a state listed in `except`, `Some(shared)` in every other.
pub fn now_fn(table: &Table) -> TokenStream {
    let ty = ty(table);
    let now = now_type(table);
    let body = match &table.shared {
        Some(shared) if !shared.except.is_empty() => {
            let listed = &shared.except;
            let others: Vec<_> = table
                .states
                .iter()
                .map(|kind| &kind.name)
                .filter(|name| !listed.contains(name))
                .collect();
            let some_arm = if others.is_empty() {
                quote! {}
            } else {
                quote! { #(State::#others(_))|* => ::core::option::Option::Some(shared), }
            };
            quote! {
                match state {
                    #(State::#listed(_))|* => ::core::option::Option::None,
                    #some_arm
                }
            }
        }
        _ => quote! { shared },
    };
    let state = if has_except(table) {
        quote! { state }
    } else {
        quote! { _state }
    };
    quote! {
        fn shared_now<'a>(#state: &State, shared: &'a #ty) -> #now
        where
            Self: 'a,
        {
            #body
        }
    }
}

/// True when some row function takes the shared data, so `transition_with` uses it.
pub fn is_used(table: &Table) -> bool {
    table.shared.is_some() && table.rows.iter().any(|row| row.function.is_some())
}

/// The `shared` parameter of `transition_with`, unnamed (`_shared`) when no row reads it.
pub fn param(table: &Table) -> TokenStream {
    let ty = ty(table);
    let name = local(if is_used(table) { "shared" } else { "_shared" });
    quote! { #name: &mut #ty }
}
