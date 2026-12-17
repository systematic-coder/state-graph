//! The graph as constant data: `&'static ::state_graph::Graph`, built from the table.

use super::{lit, type_text};
use crate::model::{RowDecl, Table, Unchanged};
use proc_macro2::TokenStream;
use quote::{quote, ToTokens};

pub fn graph(table: &Table) -> TokenStream {
    let name = lit(&table.name.to_string());
    let namespace = &table.namespace;
    let states = table.states.iter().map(|kind| {
        let kind_name = lit(&kind.name.to_string());
        let fields = kind
            .fields
            .iter()
            .map(|field| lit(&format!("{}: {}", field.name, type_text(&field.ty))));
        quote! {
            ::state_graph::StateInfo { name: #kind_name, fields: &[#(#fields),*] },
        }
    });
    let inputs = table.inputs.iter().map(|kind| lit(&kind.name.to_string()));
    let rows = table.rows.iter().map(row);
    let finals = table.finals.iter().map(|name| lit(&name.to_string()));
    let start = lit(&table.start.to_string());
    let shared = match &table.shared {
        Some(shared) => {
            let text = lit(&type_text(&shared.ty));
            quote! { ::core::option::Option::Some(#text) }
        }
        None => quote! { ::core::option::Option::None },
    };
    let shared_except = table
        .shared
        .iter()
        .flat_map(|shared| shared.except.iter())
        .map(|name| lit(&name.to_string()));
    let effects = table
        .reactions
        .iter()
        .filter_map(|reaction| reaction.variant())
        .map(|variant| lit(&variant.to_string()));
    let reactions = table
        .reactions
        .iter()
        .map(|reaction| lit(&reaction.function.to_token_stream().to_string()));
    let given = table.given.iter().map(|field| lit(&field.name.to_string()));
    let acyclic = table.acyclic;
    let reach_final = table.reach_final;
    quote! {
        &::state_graph::Graph {
            name: #name,
            refusal_namespace: #namespace,
            states: &[#(#states)*],
            inputs: &[#(#inputs),*],
            rows: &[#(#rows)*],
            start: #start,
            finals: &[#(#finals),*],
            acyclic: #acyclic,
            reach_final: #reach_final,
            shared: #shared,
            shared_except: &[#(#shared_except),*],
            effects: &[#(#effects),*],
            reactions: &[#(#reactions),*],
            given: &[#(#given),*],
        }
    }
}

fn row(row: &RowDecl) -> TokenStream {
    let state = lit(&row.state.to_string());
    let input = lit(&row.input.to_string());
    let targets = row.targets.iter().map(|target| lit(&target.to_string()));
    let refusals = row.refusals.iter().map(|reason| lit(&reason.to_string()));
    let function = match &row.function {
        Some(path) => {
            let text = lit(&path.to_token_stream().to_string());
            quote! { ::core::option::Option::Some(#text) }
        }
        None => quote! { ::core::option::Option::None },
    };
    let unchanged = match &row.unchanged {
        Unchanged::Never => quote! { ::state_graph::RowUnchanged::Never },
        Unchanged::Always(reason) => quote! { ::state_graph::RowUnchanged::Always(#reason) },
        Unchanged::Decided => quote! { ::state_graph::RowUnchanged::Decided },
    };
    let no_effects = match &row.no_effects {
        Some(reason) => quote! { ::core::option::Option::Some(#reason) },
        None => quote! { ::core::option::Option::None },
    };
    quote! {
        ::state_graph::Row {
            state: #state,
            input: #input,
            targets: &[#(#targets),*],
            refusals: &[#(#refusals),*],
            function: #function,
            unchanged: #unchanged,
            no_effects: #no_effects,
        },
    }
}
