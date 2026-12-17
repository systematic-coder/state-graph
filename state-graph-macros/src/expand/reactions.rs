//! What reactions add to the generated code: the `Effect` enum, the `Change` alias,
//! `react_with` and `effect_name`.

use super::{derive_attr, local};
use crate::model::Table;
use proc_macro2::TokenStream;
use quote::quote;

/// `pub enum Effect { Noted(Noted), .. }` and `pub type Change<'a>`, or nothing when the
/// machine lists no reactions.
pub fn items(table: &Table) -> TokenStream {
    if table.reactions.is_empty() {
        return TokenStream::new();
    }
    let derive = derive_attr(table);
    let machine = &table.name;
    let variants = table.reactions.iter().filter_map(|reaction| {
        let (variant, effect) = (reaction.variant()?, &reaction.effect);
        Some(quote! { #variant(#effect), })
    });
    quote! {
        #derive
        pub enum Effect { #(#variants)* }

        /// What a reaction is called with: one move, seen whole.
        pub type Change<'a> = ::state_graph::Change<'a, #machine>;
    }
}

/// `type Effect = ..;`
pub fn assoc_type(table: &Table) -> TokenStream {
    if table.reactions.is_empty() {
        quote! { type Effect = ::state_graph::NoEffect; }
    } else {
        quote! { type Effect = Effect; }
    }
}

/// `react_with`: each reaction in the listed order, their effects joined.
pub fn react_fn(table: &Table) -> TokenStream {
    if table.reactions.is_empty() {
        return quote! {
            fn react_with(
                _change: &::state_graph::Change<'_, Self>,
            ) -> ::state_graph::__private::Vec<::state_graph::NoEffect> {
                ::state_graph::__private::Vec::new()
            }
        };
    }
    let (change, out, pointer) = (local("change"), local("out"), local("reaction"));
    let calls = table.reactions.iter().filter_map(|reaction| {
        let (function, effect, variant) =
            (&reaction.function, &reaction.effect, reaction.variant()?);
        Some(quote! {
            {
                let #pointer: fn(&Change<'_>) -> ::state_graph::__private::Vec<#effect> = #function;
                #out.extend(#pointer(#change).into_iter().map(Effect::#variant));
            }
        })
    });
    quote! {
        fn react_with(#change: &::state_graph::Change<'_, Self>) -> ::state_graph::__private::Vec<Effect> {
            let mut #out = ::state_graph::__private::Vec::new();
            #(#calls)*
            #out
        }
    }
}

/// `effect_name`: the variant's name.
pub fn name_fn(table: &Table) -> TokenStream {
    if table.reactions.is_empty() {
        return quote! {
            fn effect_name(effect: &::state_graph::NoEffect) -> &'static str {
                match *effect {}
            }
        };
    }
    let arms = table.reactions.iter().filter_map(|reaction| {
        let variant = reaction.variant()?;
        let text = super::lit(&variant.to_string());
        Some(quote! { Effect::#variant(_) => #text, })
    });
    quote! {
        fn effect_name(effect: &Effect) -> &'static str {
            match effect { #(#arms)* }
        }
    }
}
