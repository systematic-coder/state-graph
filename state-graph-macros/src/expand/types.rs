//! The types the consumer names: one struct per state and input, the `State` and
//! `Input` enums, the per-row result and refusal enums, and `Refusal`.

use super::row_refusal_enum;
use super::{derive_attr, field_ident, lit, refusal_reasons, refusal_variant, row_enum};
use crate::model::{Kind, RowDecl, Table, Unchanged};
use crate::names::{group_refusal_name, group_result_name};
use proc_macro2::{Span, TokenStream};
use quote::{format_ident, quote};
use syn::Ident;

pub fn items(table: &Table) -> TokenStream {
    let derive = derive_attr(table);
    let kinds = table.states.iter().chain(table.inputs.iter());
    let structs = kinds.map(|kind| kind_struct(kind, &derive));
    let state = closed_enum("State", &table.states, &derive);
    let input = closed_enum("Input", &table.inputs, &derive);
    let rows = table
        .rows
        .iter()
        .filter(|row| row.function.is_some() && row.group_function().is_none())
        .map(|row| row_items(row, &derive));
    let group = group_function_items(table, &derive);
    let refusal = refusal_items(table);
    quote! {
        #(#structs)*
        #state
        #input
        #(#rows)*
        #(#group)*
        #refusal
    }
}

/// `pub struct Given { pub open_items: usize }`, always `Clone` and `PartialEq` (callers
/// compare snapshots) plus the machine's `derive:` list. It has no `Default`: nothing
/// can be left out.
pub fn given_items(table: &Table) -> TokenStream {
    if table.given.is_empty() {
        return TokenStream::new();
    }
    let extra = table.derives.iter().filter(|path| {
        !path
            .segments
            .last()
            .is_some_and(|last| last.ident == "Clone" || last.ident == "PartialEq")
    });
    let fields = table.given.iter().map(|field| {
        let ident = field_ident(&field.name);
        let ty = &field.ty;
        quote! { pub #ident: #ty, }
    });
    quote! {
        #[derive(Clone, PartialEq, #(#extra),*)]
        pub struct Given { #(#fields)* }
    }
}

/// The name functions of the `Machine` impl: the names the effects file and logs print.
pub fn name_fns(table: &Table) -> TokenStream {
    let reasons = refusal_reasons(table);
    let refusal_body = if reasons.is_empty() {
        quote! { match *refusal {} }
    } else {
        let arms = reasons.iter().map(|reason| {
            let variant = refusal_variant(reason);
            let code = lit(reason);
            quote! { Refusal::#variant => #code, }
        });
        quote! { match refusal { #(#arms)* } }
    };
    quote! {
        fn refusal_name(refusal: &Refusal) -> &'static str {
            #refusal_body
        }

        fn state_name(state: &State) -> &'static str {
            state.name()
        }

        fn input_name(input: &Input) -> &'static str {
            input.name()
        }
    }
}

/// `pub struct Name;`, or `pub struct Name { pub field: Type, ... }` when the kind has data.
fn kind_struct(kind: &Kind, derive: &TokenStream) -> TokenStream {
    let name = &kind.name;
    if kind.fields.is_empty() {
        return quote! { #derive pub struct #name; };
    }
    let fields = kind.fields.iter().map(|field| {
        let ident = field_ident(&field.name);
        let ty = &field.ty;
        quote! { pub #ident: #ty, }
    });
    quote! { #derive pub struct #name { #(#fields)* } }
}

/// `pub enum State { Name(Name), ... }` with `name()` giving each variant's declared name.
fn closed_enum(enum_name: &str, kinds: &[Kind], derive: &TokenStream) -> TokenStream {
    let name = format_ident!("{}", enum_name);
    let variants = kinds.iter().map(|kind| {
        let kind_name = &kind.name;
        quote! { #kind_name(#kind_name), }
    });
    let names = kinds.iter().map(|kind| {
        let kind_name = &kind.name;
        let text = lit(&kind_name.to_string());
        quote! { #name::#kind_name(_) => #text, }
    });
    // The macro only matches a variant that holds data with `_`, and a consumer who never
    // reads the payload would get a dead-code warning for code they did not write.
    let allow = if kinds.iter().any(|kind| !kind.fields.is_empty()) {
        quote! { #[allow(dead_code)] }
    } else {
        TokenStream::new()
    };
    quote! {
        #derive
        #allow
        pub enum #name { #(#variants)* }

        impl #name {
            pub fn name(&self) -> &'static str {
                match self {
                    #(#names)*
                }
            }
        }
    }
}

/// For a row with a function: its result enum (the declared targets only), its
/// refusal enum (the declared refusals only), and the conversion into `Refusal`.
fn row_items(row: &RowDecl, derive: &TokenStream) -> TokenStream {
    let result = row_enum(&row.state, &row.input);
    let refusal_enum = row_refusal_enum(&row.state, &row.input);
    let targets = row
        .targets
        .iter()
        .map(|target| quote! { #target(#target), });
    let unchanged = matches!(row.unchanged, Unchanged::Decided).then(|| quote! { Unchanged, });
    let reasons: Vec<_> = row
        .refusals
        .iter()
        .map(|reason| refusal_variant(&reason.to_string()))
        .collect();
    let conversion = if reasons.is_empty() {
        quote! { match reason {} }
    } else {
        quote! {
            match reason {
                #(#refusal_enum::#reasons => Refusal::#reasons,)*
            }
        }
    };
    quote! {
        #derive
        pub enum #result { #(#targets)* #unchanged }

        #[derive(Debug, Clone, Copy, PartialEq, Eq)]
        pub enum #refusal_enum { #(#reasons,)* }

        impl ::core::convert::From<#refusal_enum> for Refusal {
            fn from(reason: #refusal_enum) -> Self {
                #conversion
            }
        }
    }
}

/// For each group function: its result enum (the group's targets, `Same` and `Unchanged` as
/// listed), its refusal enum (the group's declared refusals) and the conversion into
/// `Refusal`. A function that can only stay returns `Result<(), ThatRefusal>`, so it has no
/// result enum.
fn group_function_items(table: &Table, derive: &TokenStream) -> Vec<TokenStream> {
    let mut seen = Vec::new();
    let mut items = Vec::new();
    for row in &table.rows {
        let Some(function) = row.group_function() else {
            continue;
        };
        let name = Ident::new(&group_refusal_name(function), Span::call_site());
        if seen.contains(&name) {
            continue;
        }
        seen.push(name.clone());
        let result = (!row.group_function_only_stays()).then(|| {
            let result = Ident::new(&group_result_name(function), Span::call_site());
            let targets = if row.same {
                vec![quote! { Same, }]
            } else {
                row.targets
                    .iter()
                    .map(|target| quote! { #target(#target), })
                    .collect()
            };
            let unchanged =
                matches!(row.unchanged, Unchanged::Decided).then(|| quote! { Unchanged, });
            quote! {
                #derive
                pub enum #result { #(#targets)* #unchanged }
            }
        });
        let reasons: Vec<_> = row
            .refusals
            .iter()
            .map(|reason| refusal_variant(&reason.to_string()))
            .collect();
        let conversion = if reasons.is_empty() {
            quote! { match reason {} }
        } else {
            quote! {
                match reason {
                    #(#name::#reasons => Refusal::#reasons,)*
                }
            }
        };
        items.push(quote! {
            #result

            #[derive(Debug, Clone, Copy, PartialEq, Eq)]
            pub enum #name { #(#reasons,)* }

            impl ::core::convert::From<#name> for Refusal {
                fn from(reason: #name) -> Self {
                    #conversion
                }
            }
        });
    }
    items
}

/// `Refusal`: one variant per distinct reason, each coded `namespace.reason`. With no
/// reasons at all the derive cannot apply, so every impl is written by hand.
fn refusal_items(table: &Table) -> TokenStream {
    let namespace = &table.namespace;
    let reasons = refusal_reasons(table);
    let shared = quote! {
        impl ::core::fmt::Display for Refusal {
            fn fmt(&self, f: &mut ::core::fmt::Formatter<'_>) -> ::core::fmt::Result {
                f.write_str(::coded_error::CodedError::code(self))
            }
        }

        impl ::core::error::Error for Refusal {}
    };
    if reasons.is_empty() {
        return quote! {
            pub enum Refusal {}

            impl ::core::fmt::Debug for Refusal {
                fn fmt(&self, _f: &mut ::core::fmt::Formatter<'_>) -> ::core::fmt::Result {
                    match *self {}
                }
            }

            impl ::core::clone::Clone for Refusal {
                fn clone(&self) -> Self {
                    match *self {}
                }
            }

            impl ::core::marker::Copy for Refusal {}

            impl ::core::cmp::PartialEq for Refusal {
                fn eq(&self, _other: &Self) -> bool {
                    match *self {}
                }
            }

            impl ::core::cmp::Eq for Refusal {}

            impl ::coded_error::CodedError for Refusal {
                fn code(&self) -> &'static str {
                    match *self {}
                }

                fn class(&self) -> ::coded_error::ErrorClass {
                    match *self {}
                }
            }

            impl ::coded_error::CodeCatalog for Refusal {
                fn codes() -> ::state_graph::__private::Vec<::coded_error::CodeEntry> {
                    ::state_graph::__private::Vec::new()
                }
            }

            #shared
        };
    }
    let variants = reasons.iter().map(|reason| {
        let code = lit(reason);
        let variant = refusal_variant(reason);
        quote! {
            #[coded(code = #code, class = Logical)]
            #variant,
        }
    });
    quote! {
        #[derive(Debug, Clone, Copy, PartialEq, Eq, ::coded_error::CodedError)]
        #[coded(namespace = #namespace)]
        pub enum Refusal {
            #(#variants)*
        }

        #shared
    }
}
