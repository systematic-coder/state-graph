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

/// Writes the plumbing for an app struct whose fields are `Machines<T>`, `Computed<C>` and
/// `ComputedEach<C>`.
#[proc_macro_derive(Wiring)]
pub fn wiring(input: TokenStream) -> TokenStream {
    let input = parse_macro_input!(input as DeriveInput);
    wiring_impl(&input)
        .unwrap_or_else(Error::into_compile_error)
        .into()
}

fn holds_machine_impl(input: &DeriveInput) -> syn::Result<TokenStream2> {
    let name = &input.ident;
    let cannot_read =
        "HoldsMachine: write this field as `Locked<..>` with the name of one machine in the brackets";
    if !input.generics.params.is_empty() {
        return Err(Error::new(
            input.generics.span(),
            format!("HoldsMachine: `{name}` has type parameters, and a struct that holds a machine takes none: write one struct for each type"),
        ));
    }
    let Data::Struct(data) = &input.data else {
        return Err(Error::new(
            name.span(),
            format!("HoldsMachine: `{name}` is not a struct: write a struct with a field `machine: Locked<..>`; the states of the machine go in `machine!`"),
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
                format!("HoldsMachine: `{name}` has no field of type `Locked<..>`: add `machine: Locked<..>` with the name of the machine, and write `Locked` itself, not an alias"),
            ))
        }
        [(member, machine, _)] => (member, machine),
        [(_, _, first), (_, _, second), ..] => {
            return Err(Error::new(
                name.span(),
                format!(
                    "HoldsMachine: `{name}` has two `Locked<..>` fields (`{first}`, `{second}`), and a struct holds exactly one machine: write a struct for each"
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
                let value = meta.value()?;
                let at = value.span();
                id = Some(value.parse::<Type>().map_err(|_| {
                    Error::new(at, "HoldsMachine: after `id =` goes a type, such as `CallId`: write a type for the id and name it here")
                })?);
                Ok(())
            } else {
                Err(meta.error("HoldsMachine: write `#[machine(id = YourIdType)]`"))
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
            format!("Wiring: the app struct takes no type parameters: write `struct {app}` without them"),
        ));
    }
    let Data::Struct(data) = &input.data else {
        return Err(Error::new(
            app.span(),
            format!("Wiring: `{app}` is not a struct: write a struct with one field `Machines<..>` for each kind of machine"),
        ));
    };

    let mut errors: Option<Error> = None;
    let mut add_error = |error: Error| match &mut errors {
        Some(all) => all.combine(error),
        none => *none = Some(error),
    };
    let mut held: Vec<(String, String)> = Vec::new();
    let mut stores = Vec::new();
    let mut machine_types = Vec::new();
    let mut computed_types: Vec<&Type> = Vec::new();
    let mut each_types: Vec<&Type> = Vec::new();
    let mut computed_members: Vec<Member> = Vec::new();
    let mut each_members: Vec<Member> = Vec::new();
    for (index, field) in data.fields.iter().enumerate() {
        let member = match &field.ident {
            Some(ident) => Member::Named(ident.clone()),
            None => Member::Unnamed(index.into()),
        };
        let label = field
            .ident
            .as_ref()
            .map_or_else(|| index.to_string(), ToString::to_string);
        let kind = field_kind(&field.ty);
        if let Some((name, Some(argument))) = &kind {
            let what = format!("{name}<{}>", argument.to_token_stream()).replace(' ', "");
            if let Some((_, first)) = held.iter().find(|(other, _)| *other == what) {
                add_error(Error::new(
                    field.ty.span(),
                    format!("the app struct has two fields `{what}` (`{first}`, `{label}`): one field holds everything of its type, so take one out, or write a second struct when these are two kinds"),
                ));
            }
            held.push((what, label.clone()));
        }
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
            Some(("Computed", Some(value))) => {
                computed_types.push(value);
                computed_members.push(member);
            }
            Some(("ComputedEach", Some(value))) => {
                each_types.push(value);
                each_members.push(member);
            }
            _ => {
                let shown = type_name_of(&field.ty);
                add_error(Error::new(
                    field.ty.span(),
                    format!(
                        "field `{label}` of the app struct is a `{shown}`, and the app struct holds only `Machines<..>`, `Computed<..>` and `ComputedEach<..>`, under these names and no alias: put other data in a struct that holds a machine"
                    ),
                ));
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
                "`{name}` has its own type in its `Needs`: a machine cannot live because of its own kind. Read them in a machine of another type"
            )
        })
        .collect();
    let parent_itself_sentences: Vec<String> = names
        .iter()
        .map(|name| {
            format!(
                "`{name}` has `Parent<{name}>`: a parent must be a machine of another type. Keep the id of the other machine in the struct and use `send_to`"
            )
        })
        .collect();
    let starter_sentences: Vec<String> = names
        .iter()
        .map(|name| {
            format!(
                "`{name}` is started by a machine and does not need it. Put `SameId`, `Unique` or `Parent` of the machine in its `StartedBy` into its `Needs` (`Every` does not count), so that it ends with it, or write `const MAY_OUTLIVE: Option<&'static str> = Some(\"why\");` to say why it may live on"
            )
        })
        .collect();
    let pointless_sentences: Vec<String> = names
        .iter()
        .map(|name| {
            format!(
                "`{name}` has `MAY_OUTLIVE` but needs the machine that starts it, so it cannot outlive it: take `MAY_OUTLIVE` out"
            )
        })
        .collect();
    let outside_sentences: Vec<String> = names
        .iter()
        .map(|name| {
            format!(
                "`{name}` has `MAY_OUTLIVE` but is started from `Outside`, which is no machine it could outlive: take `MAY_OUTLIVE` out"
            )
        })
        .collect();
    let clash_sentences: Vec<String> = names
        .iter()
        .map(|name| {
            format!(
                "`{name}` has the same full name as another machine type of the app (two versions of one crate?): the app cannot tell them apart"
            )
        })
        .collect();
    let two_parents_sentences: Vec<String> = names
        .iter()
        .map(|name| {
            format!(
                "`{name}` has `Parent` of the same type twice in its `Needs`: a machine has at most one parent of each type. Take one out, and keep the other id in the struct for `send_to`"
            )
        })
        .collect();
    let no_reason_sentences: Vec<String> = names
        .iter()
        .map(|name| {
            format!(
                "`{name}` sets `MAY_OUTLIVE = Some(\"\")`: say in words why it may live on after its starter"
            )
        })
        .collect();
    let circle_sentences: Vec<String> = names
        .iter()
        .map(|name| {
            format!(
                "the needs of `{name}` go in a circle: it needs machines that, through their own needs, need it. Take one of the needs out, and tell that machine with a message instead"
            )
        })
        .collect();
    let value_count = computed_types.len();
    let each_count = each_types.len();
    let all_value_count = value_count + each_count;
    let each_indexes: Vec<usize> = (value_count..all_value_count).collect();
    let value_indexes: Vec<usize> = (0..value_count).collect();
    let value_names: Vec<String> = computed_types
        .iter()
        .map(|ty| quote!(#ty).to_string().replace(' ', ""))
        .collect();
    let value_itself_sentences: Vec<String> = value_names
        .iter()
        .map(|name| {
            format!(
                "`{name}` reads `Computed<{name}>`, its own value: a value cannot read itself. Read the machines instead"
            )
        })
        .collect();
    let value_circle_sentences: Vec<String> = value_names
        .iter()
        .map(|name| {
            format!(
                "`{name}` is in a circle of values: it reads values that, through their own reads, read `{name}` again. Let one of them read machines instead of a value"
            )
        })
        .collect();
    let mut facts = Vec::new();
    for (me_index, me) in machine_types.iter().enumerate() {
        for (t_index, t) in machine_types.iter().enumerate() {
            facts.push(quote! {
                impl ::state_graph_wiring::__private::Facts<#app, #t> for #me {
                    type Me = #me;
                    type SameIdNeeded =
                        ::state_graph_wiring::__private::Is<{ <#app>::__DERIVE_ONLY_SAME_ID_GRID[#me_index][#t_index] }>;
                    fn id(id: &<#me as ::state_graph_wiring::HoldsMachine>::Id)
                        -> &<#me as ::state_graph_wiring::HoldsMachine>::Id { id }
                }
                impl ::state_graph_wiring::__private::UniqueParentFact<#app, #t> for #me {
                    type Needed =
                        ::state_graph_wiring::__private::Is<{ <#app>::__DERIVE_ONLY_OTHER_GRID[#me_index][#t_index] }>;
                }
            });
        }
        facts.push(quote! {
            impl ::state_graph_wiring::__private::UniqueParentFact<#app, #me> for ::state_graph_wiring::Outside {
                type Needed = ::state_graph_wiring::__private::Is<0>;
            }
            impl ::state_graph_wiring::__private::UniqueParentFact<#app, #me> for ::state_graph_wiring::Nothing {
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
                    starter: <<#machine_types as ::state_graph_wiring::Wired<#app>>::StartedBy
                        as ::state_graph_wiring::__private::Starter<#app>>::AT,
                    outlives: <#machine_types as ::state_graph_wiring::Wired<#app>>::MAY_OUTLIVE.is_some(),
                    no_reason: matches!(
                        <#machine_types as ::state_graph_wiring::Wired<#app>>::MAY_OUTLIVE,
                        Some(why) if why.is_empty()
                    ),
                }),*
            ];
            #[doc(hidden)]
            const __DERIVE_ONLY_VALUE_READS: [::state_graph_wiring::__private::Deps; #value_count] = [
                #(<<#computed_types as ::state_graph_wiring::Compute<#app>>::Reads
                    as ::state_graph_wiring::__private::ValueRead<#app, ::state_graph_wiring::Outside>>::DEPS),*
            ];
            #[doc(hidden)]
            const __DERIVE_ONLY_READS: [::state_graph_wiring::__private::Deps; #all_value_count] = [
                #(Self::__DERIVE_ONLY_VALUE_READS[#value_indexes],)*
                #(<<#each_types as ::state_graph_wiring::ComputeEach<#app>>::Reads
                    as ::state_graph_wiring::__private::ValueRead<
                        #app,
                        <#each_types as ::state_graph_wiring::ComputeEach<#app>>::Of,
                    >>::DEPS,)*
            ];
            #[doc(hidden)]
            const __DERIVE_ONLY_VALUES: [::state_graph_wiring::__private::Node; #value_count] = [
                #(::state_graph_wiring::__private::Node {
                    name: "",
                    needs: ::state_graph_wiring::__private::only_values(
                        &Self::__DERIVE_ONLY_VALUE_READS[#value_indexes],
                    ),
                    starter: None,
                    outlives: false,
                    no_reason: false,
                }),*
            ];
            #[doc(hidden)]
            const __DERIVE_ONLY_VALUE_LEVELS: [usize; #value_count] =
                ::state_graph_wiring::__private::levels(&Self::__DERIVE_ONLY_VALUES);
            #[doc(hidden)]
            const __DERIVE_ONLY_VALUE_ITSELF: [bool; #value_count] =
                ::state_graph_wiring::__private::reads_itself(&Self::__DERIVE_ONLY_VALUES);
            #[doc(hidden)]
            const __DERIVE_ONLY_VALUE_CIRCLE: [bool; #value_count] =
                ::state_graph_wiring::__private::in_a_circle(&Self::__DERIVE_ONLY_VALUES);
            #[doc(hidden)]
            const __DERIVE_ONLY_LEVELS: [usize; #count] =
                ::state_graph_wiring::__private::levels(&Self::__DERIVE_ONLY_NODES);
            #[doc(hidden)]
            const __DERIVE_ONLY_ITSELF: [bool; #count] =
                ::state_graph_wiring::__private::reads_itself(&Self::__DERIVE_ONLY_NODES);
            #[doc(hidden)]
            const __DERIVE_ONLY_SAME_ID_GRID: [[u8; #count]; #count] =
                ::state_graph_wiring::__private::same_id_grid(&Self::__DERIVE_ONLY_NODES);
            #[doc(hidden)]
            const __DERIVE_ONLY_OTHER_GRID: [[u8; #count]; #count] =
                ::state_graph_wiring::__private::unique_and_parent_grid(&Self::__DERIVE_ONLY_NODES);
            #[doc(hidden)]
            const __DERIVE_ONLY_START_FAULT: [u8; #count] =
                ::state_graph_wiring::__private::start_faults(&Self::__DERIVE_ONLY_NODES);
            #[doc(hidden)]
            const __DERIVE_ONLY_CIRCLE: [bool; #count] =
                ::state_graph_wiring::__private::in_a_circle(&Self::__DERIVE_ONLY_NODES);
            #[doc(hidden)]
            const __DERIVE_ONLY_ONE: [bool; #count] =
                ::state_graph_wiring::__private::only_one(
                    &Self::__DERIVE_ONLY_NODES,
                    &Self::__DERIVE_ONLY_READS,
                );
        }
        // evaluated by every build, so a mistake in the needs fails even under `cargo check`,
        // and the sentence names the machine
        #(
            const _: () = assert!(
                !<#app>::__DERIVE_ONLY_ITSELF[#level_indexes],
                #itself_sentences
            );
            const _: () = match <#app>::__DERIVE_ONLY_START_FAULT[#level_indexes] {
                0 => {}
                1 => panic!(#parent_itself_sentences),
                2 => panic!(#starter_sentences),
                3 => panic!(#pointless_sentences),
                4 => panic!(#outside_sentences),
                6 => panic!(#two_parents_sentences),
                7 => panic!(#no_reason_sentences),
                _ => panic!(#clash_sentences),
            };
            const _: () = assert!(
                !<#app>::__DERIVE_ONLY_CIRCLE[#level_indexes],
                #circle_sentences
            );
        )*
        #(
            const _: () = assert!(
                !<#app>::__DERIVE_ONLY_VALUE_ITSELF[#value_indexes],
                #value_itself_sentences
            );
            const _: () = assert!(
                !<#app>::__DERIVE_ONLY_VALUE_CIRCLE[#value_indexes],
                #value_circle_sentences
            );
            impl ::state_graph_wiring::__private::HasComputed<#computed_types> for #app {
                const AT: usize = #value_indexes;
            }
            // the field holds no data and nothing else reads it: this line stops a private app
            // struct from getting a warning that the field is never read, and it fails when the
            // field's type is not the crate's own `Computed`
            const _: fn(&#app) = |app| {
                let _: &::state_graph_wiring::Computed<#computed_types> = &app.#computed_members;
            };
        )*
        #(
            impl ::state_graph_wiring::__private::HasComputedEach<#each_types> for #app {
                const AT: usize = #each_indexes;
            }
            // as for `Computed` fields
            const _: fn(&#app) = |app| {
                let _: &::state_graph_wiring::ComputedEach<#each_types> = &app.#each_members;
            };
        )*
        #(#facts)*
        impl ::state_graph_wiring::Wiring for #app {
            fn __derive_only_plan() -> ::state_graph_wiring::__private::Plan<Self>
            where
                Self: ::state_graph_wiring::Door,
            {
                ::state_graph_wiring::__private::Plan::<Self>::new()
                    #(.machine::<#machine_types>(<#app>::__DERIVE_ONLY_LEVELS[#level_indexes]))*
                    #(.value::<#computed_types>(<#app>::__DERIVE_ONLY_VALUE_LEVELS[#value_indexes]))*
                    #(.each_value::<#each_types>())*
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
