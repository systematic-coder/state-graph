//! Derive output names `::state_graph_wiring` by absolute path, so the user crate must depend on
//! `state-graph-wiring` under that name; a renamed dependency is not supported.
use proc_macro::TokenStream;
use proc_macro2::TokenStream as TokenStream2;
use quote::{quote, ToTokens};
use syn::{
    parse_macro_input, spanned::Spanned, Data, DeriveInput, Error, GenericArgument, Member,
    PathArguments, Type,
};

/// Writes `HoldsMachine` for a struct that holds one `Locked<M>` field and names its id with
/// `#[machine(id = IdType)]`.
#[proc_macro_derive(HoldsMachine, attributes(machine))]
pub fn holds_machine(input: TokenStream) -> TokenStream {
    let input = parse_macro_input!(input as DeriveInput);
    holds_machine_impl(&input)
        .unwrap_or_else(Error::into_compile_error)
        .into()
}

/// Writes the plumbing for an app struct whose fields are `Machines<T>`.
#[proc_macro_derive(Wiring)]
pub fn wiring(input: TokenStream) -> TokenStream {
    let input = parse_macro_input!(input as DeriveInput);
    wiring_impl(&input)
        .unwrap_or_else(Error::into_compile_error)
        .into()
}

fn holds_machine_impl(input: &DeriveInput) -> syn::Result<TokenStream2> {
    let name = &input.ident;
    let cannot_read = "HoldsMachine cannot read this struct: use the plain name Locked<..> and no type parameters";
    if !input.generics.params.is_empty() {
        return Err(Error::new(input.generics.span(), cannot_read));
    }
    let Data::Struct(data) = &input.data else {
        return Err(Error::new(
            name.span(),
            "HoldsMachine can only be derived for a struct",
        ));
    };

    let mut locked = Vec::new();
    for (index, field) in data.fields.iter().enumerate() {
        let Type::Path(path) = &field.ty else {
            continue;
        };
        let Some(last) = path.path.segments.last() else {
            continue;
        };
        if last.ident != "Locked" {
            continue;
        }
        let PathArguments::AngleBracketed(args) = &last.arguments else {
            return Err(Error::new(field.ty.span(), cannot_read));
        };
        let mut types = args.args.iter().filter_map(|arg| match arg {
            GenericArgument::Type(ty) => Some(ty),
            _ => None,
        });
        let (Some(machine), None) = (types.next(), types.next()) else {
            return Err(Error::new(field.ty.span(), cannot_read));
        };
        let member = match &field.ident {
            Some(ident) => Member::Named(ident.clone()),
            None => Member::Unnamed(index.into()),
        };
        let label = field
            .ident
            .as_ref()
            .map_or_else(|| index.to_string(), ToString::to_string);
        locked.push((member, machine.clone(), label));
    }
    let (member, machine) = match locked.as_slice() {
        [] => {
            return Err(Error::new(
                name.span(),
                format!("HoldsMachine: `{name}` has no field of type Locked<..>; add `machine: Locked<its machine>`"),
            ))
        }
        [(member, machine, _)] => (member, machine),
        [(_, _, first), (_, _, second), ..] => {
            return Err(Error::new(
                name.span(),
                format!(
                    "HoldsMachine: `{name}` has two Locked<..> fields (`{first}`, `{second}`); a wired struct holds exactly one machine"
                ),
            ))
        }
    };

    let id = machine_id(input)?.ok_or_else(|| {
        Error::new(
            name.span(),
            format!(
                "HoldsMachine: say which id `{name}` is known by: add `#[machine(id = {name}Id)]`"
            ),
        )
    })?;

    Ok(quote! {
        impl ::state_graph_wiring::HoldsMachine for #name {
            type Machine = #machine;
            type Id = #id;
            const __DERIVE_ONLY_NAME: &'static str =
                ::core::concat!(::core::module_path!(), "::", ::core::stringify!(#name));
            fn __derive_only_locked(&self) -> &::state_graph_wiring::Locked<#machine> {
                &self.#member
            }
            fn __derive_only_locked_mut(&mut self) -> &mut ::state_graph_wiring::Locked<#machine> {
                &mut self.#member
            }
        }
    })
}

fn machine_id(input: &DeriveInput) -> syn::Result<Option<Type>> {
    let mut id = None;
    for attr in input
        .attrs
        .iter()
        .filter(|attr| attr.path().is_ident("machine"))
    {
        attr.parse_nested_meta(|meta| {
            if meta.path.is_ident("id") {
                id = Some(meta.value()?.parse::<Type>()?);
                Ok(())
            } else {
                Err(meta.error("expected `id = YourIdType`"))
            }
        })?;
    }
    Ok(id)
}

fn wiring_impl(input: &DeriveInput) -> syn::Result<TokenStream2> {
    let app = &input.ident;
    if !input.generics.params.is_empty() {
        return Err(Error::new(
            input.generics.span(),
            "Wiring: the app struct takes no type parameters",
        ));
    }
    let Data::Struct(data) = &input.data else {
        return Err(Error::new(
            app.span(),
            "Wiring can only be derived for a struct",
        ));
    };

    let mut errors: Option<Error> = None;
    let mut stores = Vec::new();
    let mut machine_types = Vec::new();
    for (index, field) in data.fields.iter().enumerate() {
        let member = match &field.ident {
            Some(ident) => Member::Named(ident.clone()),
            None => Member::Unnamed(index.into()),
        };
        let kind = field_kind(&field.ty);
        match kind
            .as_ref()
            .map(|(name, argument)| (name.as_str(), *argument))
        {
            Some(("Machines", Some(machine))) => {
                let index = machine_types.len();
                stores.push(quote! {
                    impl ::state_graph_wiring::__private::Store<#machine> for #app {
                        const ONLY_ONE: bool = <#app>::__DERIVE_ONLY_ONE[#index];
                        type OnlyOne = ::state_graph_wiring::__private::Is<{ <#app>::__DERIVE_ONLY_ONE[#index] as u8 }>;
                        const AT: usize = #index;
                        fn store(&self) -> &::state_graph_wiring::Machines<#machine> {
                            &self.#member
                        }
                        fn store_mut(&mut self) -> &mut ::state_graph_wiring::Machines<#machine> {
                            &mut self.#member
                        }
                    }
                });
                machine_types.push(machine);
            }
            Some(("Computed" | "ComputedEach" | "When", _)) => {}
            _ => {
                let label = field
                    .ident
                    .as_ref()
                    .map_or_else(|| index.to_string(), ToString::to_string);
                let shown = type_name_of(&field.ty);
                let error = Error::new(
                    field.ty.span(),
                    format!(
                        "the app struct may only hold Machines<..>, Computed<..>, ComputedEach<..> and When<..> fields; field `{label}` is a `{shown}`"
                    ),
                );
                match &mut errors {
                    Some(all) => all.combine(error),
                    None => errors = Some(error),
                }
            }
        }
    }
    if let Some(errors) = errors {
        return Err(errors);
    }

    let count = machine_types.len();
    let level_indexes: Vec<usize> = (0..count).collect();
    let names: Vec<String> = machine_types
        .iter()
        .map(|ty| quote!(#ty).to_string().replace(' ', ""))
        .collect();
    let itself_sentences: Vec<String> = names
        .iter()
        .map(|name| {
            format!(
                "`{name}` has its own type in its `Needs`: a machine cannot live because of its own kind. Count them in a machine of another type"
            )
        })
        .collect();
    let circle_sentences: Vec<String> = names
        .iter()
        .map(|name| {
            format!(
                "the needs of `{name}` go in a circle: it needs machines that, through their own needs, need it. Take one of the needs out"
            )
        })
        .collect();
    let mut facts = Vec::new();
    for me in machine_types.iter() {
        for (t_index, t) in machine_types.iter().enumerate() {
            facts.push(quote! {
                impl ::state_graph_wiring::__private::Facts<#app, #t> for #me {
                    type Me = #me;
                    type SameIdNeeded =
                        ::state_graph_wiring::__private::Is<{ ::state_graph_wiring::__private::same_id_in(&<<#me as ::state_graph_wiring::Wired<#app>>::Needs as ::state_graph_wiring::__private::Read<#app, #me>>::DEPS, #t_index) }>;
                    fn id(id: &<#me as ::state_graph_wiring::HoldsMachine>::Id)
                        -> &<#me as ::state_graph_wiring::HoldsMachine>::Id { id }
                }
                impl ::state_graph_wiring::__private::UniqueFact<#app, #t> for #me {
                    type Needed =
                        ::state_graph_wiring::__private::Is<{ ::state_graph_wiring::__private::unique_in(&<<#me as ::state_graph_wiring::Wired<#app>>::Needs as ::state_graph_wiring::__private::Read<#app, #me>>::DEPS, #t_index) }>;
                }
            });
        }
        facts.push(quote! {
            impl ::state_graph_wiring::__private::UniqueFact<#app, #me> for ::state_graph_wiring::Outside {
                type Needed = ::state_graph_wiring::__private::Is<0>;
            }
            impl ::state_graph_wiring::__private::UniqueFact<#app, #me> for ::state_graph_wiring::Nothing {
                type Needed = ::state_graph_wiring::__private::Is<0>;
            }
        });
    }

    Ok(quote! {
        impl #app {
            #[doc(hidden)]
            const __DERIVE_ONLY_NODES: [::state_graph_wiring::__private::Node; #count] = [
                #(::state_graph_wiring::__private::Node {
                    name: <#machine_types as ::state_graph_wiring::HoldsMachine>::__DERIVE_ONLY_NAME,
                    needs: <<#machine_types as ::state_graph_wiring::Wired<#app>>::Needs
                        as ::state_graph_wiring::__private::Read<#app, #machine_types>>::DEPS,
                }),*
            ];
            #[doc(hidden)]
            const __DERIVE_ONLY_LEVELS: [usize; #count] =
                ::state_graph_wiring::__private::levels(&Self::__DERIVE_ONLY_NODES);
            #[doc(hidden)]
            const __DERIVE_ONLY_ITSELF: [bool; #count] =
                ::state_graph_wiring::__private::reads_itself(&Self::__DERIVE_ONLY_NODES);
            #[doc(hidden)]
            const __DERIVE_ONLY_CIRCLE: [bool; #count] =
                ::state_graph_wiring::__private::in_a_circle(&Self::__DERIVE_ONLY_NODES);
            #[doc(hidden)]
            const __DERIVE_ONLY_ONE: [bool; #count] =
                ::state_graph_wiring::__private::only_one(&Self::__DERIVE_ONLY_NODES);
        }
        // evaluated by every build, so a mistake in the needs fails even under `cargo check`,
        // and the sentence names the machine
        #(
            const _: () = assert!(
                !<#app>::__DERIVE_ONLY_ITSELF[#level_indexes],
                #itself_sentences
            );
            const _: () = assert!(
                !<#app>::__DERIVE_ONLY_CIRCLE[#level_indexes],
                #circle_sentences
            );
        )*
        #(#facts)*
        impl ::state_graph_wiring::Wiring for #app {
            fn __derive_only_plan() -> ::state_graph_wiring::__private::Plan<Self>
            where
                Self: ::state_graph_wiring::Door,
            {
                ::state_graph_wiring::__private::Plan::new()
                    #(.machine::<#machine_types>(<#app>::__DERIVE_ONLY_LEVELS[#level_indexes]))*
            }
        }
        #(#stores)*
    })
}

/// The last path segment of a field's type, and its first type argument if it has one.
fn field_kind(ty: &Type) -> Option<(String, Option<&Type>)> {
    let Type::Path(path) = ty else { return None };
    let last = path.path.segments.last()?;
    let argument = match &last.arguments {
        PathArguments::AngleBracketed(args) => args.args.iter().find_map(|arg| match arg {
            GenericArgument::Type(ty) => Some(ty),
            _ => None,
        }),
        _ => None,
    };
    Some((last.ident.to_string(), argument))
}

fn type_name_of(ty: &Type) -> String {
    match ty {
        Type::Path(path) => path.path.segments.last().map_or_else(
            || ty.to_token_stream().to_string(),
            |segment| segment.ident.to_string(),
        ),
        other => other.to_token_stream().to_string(),
    }
}
