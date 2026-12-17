//! Syntax of the `machine!` table. Meaning is checked later (Task 3).

use crate::model::{Field, Kind, Reaction, RowDecl, Shared, Table, Unchanged, UNCHANGED_ALONE};
use syn::ext::IdentExt;
use syn::parse::{Parse, ParseStream};
use syn::punctuated::Punctuated;
use syn::{
    braced, bracketed, parenthesized, token, Error, Ident, LitStr, Path, Result, Token, Type,
};

/// True when the next token is the bare word `word`. `final` is a Rust keyword, so
/// words are read with `parse_any`.
fn at_word(input: ParseStream, word: &str) -> bool {
    input
        .fork()
        .call(Ident::parse_any)
        .is_ok_and(|found| found == word)
}

fn expect_word(input: ParseStream, word: &str) -> Result<()> {
    let found = Ident::parse_any(input)?;
    if found == word {
        Ok(())
    } else {
        Err(Error::new(
            found.span(),
            format!("expected `{word}`, found `{found}`"),
        ))
    }
}

/// `word:` for the header lines that take a value.
fn header(input: ParseStream, word: &str) -> Result<()> {
    expect_word(input, word)?;
    input.parse::<Token![:]>()?;
    Ok(())
}

/// An optional flag line such as `acyclic;`.
fn flag(input: ParseStream, word: &str) -> Result<bool> {
    if !at_word(input, word) {
        return Ok(false);
    }
    expect_word(input, word)?;
    input.parse::<Token![;]>()?;
    Ok(true)
}

fn braced_kinds(input: ParseStream) -> Result<Vec<Kind>> {
    let body;
    braced!(body in input);
    Ok(Punctuated::<Kind, Token![,]>::parse_terminated(&body)?
        .into_iter()
        .collect())
}

fn bracketed_idents(input: ParseStream) -> Result<Vec<Ident>> {
    let body;
    bracketed!(body in input);
    Ok(
        Punctuated::<Ident, Token![,]>::parse_terminated_with(&body, Ident::parse_any)?
            .into_iter()
            .collect(),
    )
}

impl Parse for Table {
    fn parse(input: ParseStream) -> Result<Self> {
        header(input, "name")?;
        let name = input.parse::<Ident>()?;
        input.parse::<Token![;]>()?;

        header(input, "refusals")?;
        let namespace = input.parse::<LitStr>()?;
        input.parse::<Token![;]>()?;

        let mut derives = Vec::new();
        if at_word(input, "derive") {
            header(input, "derive")?;
            derives = Punctuated::<Path, Token![,]>::parse_separated_nonempty(input)?
                .into_iter()
                .collect();
            input.parse::<Token![;]>()?;
        }

        expect_word(input, "states")?;
        let states = braced_kinds(input)?;
        expect_word(input, "inputs")?;
        let inputs = braced_kinds(input)?;

        // Header order: shared, given, reactions. Each at most once.
        let mut shared = None;
        let mut given = Vec::new();
        let mut reactions = Vec::new();
        let mut last = 0;
        loop {
            let (rank, word) = if at_word(input, "shared") {
                (1, "shared")
            } else if at_word(input, "given") {
                (2, "given")
            } else if at_word(input, "reactions") {
                (3, "reactions")
            } else {
                break;
            };
            let span = Ident::parse_any(&input.fork())?.span();
            if rank == last {
                let again = match word {
                    "shared" => "declare the shared data once",
                    "given" => "declare the given facts once",
                    _ => "list all reactions in one block",
                };
                return Err(Error::new(
                    span,
                    format!("`{word}` is declared twice: {again}"),
                ));
            }
            if rank < last {
                let before = ["", "shared", "given", "reactions"][last];
                return Err(Error::new(
                    span,
                    format!("`{word}` goes before `{before}`: move it up"),
                ));
            }
            last = rank;
            match rank {
                1 => shared = Some(parse_shared(input)?),
                2 => given = parse_given(input)?,
                _ => reactions = parse_reactions(input)?,
            }
        }

        header(input, "start")?;
        let start = input.parse::<Ident>()?;
        input.parse::<Token![;]>()?;

        header(input, "final")?;
        let finals = bracketed_idents(input)?;
        input.parse::<Token![;]>()?;

        let acyclic = flag(input, "acyclic")?;
        let reach_final = flag(input, "reach_final")?;

        if at_word(input, "shared") {
            return Err(input.error("`shared` goes after `inputs` and before `start`: move it up"));
        }
        if at_word(input, "given") {
            return Err(input.error("`given` goes after `shared` and before `start`: move it up"));
        }
        if at_word(input, "reactions") {
            return Err(
                input.error("`reactions` goes after `given` and before `start`: move it up")
            );
        }
        expect_word(input, "transitions")?;
        let body;
        braced!(body in input);
        let mut rows = Vec::new();
        let mut written = 0;
        while !body.is_empty() {
            rows.extend(parse_rows(&body, written)?);
            written += 1;
        }

        Ok(Table {
            name,
            namespace,
            derives,
            states,
            inputs,
            shared,
            given,
            reactions,
            start,
            finals,
            acyclic,
            reach_final,
            rows,
        })
    }
}

/// `shared: Type;` with an optional `except [State, ..]` after the type.
fn parse_shared(input: ParseStream) -> Result<Shared> {
    header(input, "shared")?;
    let ty = input.parse::<Type>()?;
    let mut except = Vec::new();
    if at_word(input, "except") {
        expect_word(input, "except")?;
        except = bracketed_idents(input)?;
    }
    input.parse::<Token![;]>()?;
    Ok(Shared { ty, except })
}

impl Parse for Kind {
    fn parse(input: ParseStream) -> Result<Self> {
        let name = input.parse::<Ident>()?;
        let mut fields = Vec::new();
        if input.peek(token::Brace) {
            let body;
            braced!(body in input);
            fields = Punctuated::<Field, Token![,]>::parse_terminated(&body)?
                .into_iter()
                .collect();
        }
        Ok(Kind { name, fields })
    }
}

impl Parse for Field {
    fn parse(input: ParseStream) -> Result<Self> {
        let name = Ident::parse_any(input)?;
        input.parse::<Token![:]>()?;
        let ty = input.parse::<Type>()?;
        Ok(Field { name, ty })
    }
}

/// `given { open_items: usize, limit: u32 }`: the facts the caller supplies for each step.
fn parse_given(input: ParseStream) -> Result<Vec<Field>> {
    let word = Ident::parse_any(input)?;
    let body;
    braced!(body in input);
    let fields: Vec<Field> = Punctuated::<Field, Token![,]>::parse_terminated(&body)?
        .into_iter()
        .collect();
    if fields.is_empty() {
        return Err(Error::new(
            word.span(),
            "`given` lists no facts: delete the block or name a fact",
        ));
    }
    Ok(fields)
}

/// `reactions { close_items -> CloseItems; finish -> RunFinished; }`
fn parse_reactions(input: ParseStream) -> Result<Vec<Reaction>> {
    expect_word(input, "reactions")?;
    let body;
    braced!(body in input);
    let mut reactions = Vec::new();
    while !body.is_empty() {
        let function = body.parse::<Path>()?;
        body.parse::<Token![->]>()?;
        let effect = body.parse::<Path>()?;
        body.parse::<Token![;]>()?;
        reactions.push(Reaction { function, effect });
    }
    Ok(reactions)
}

/// One alternative on the right of `=>`: a target state, `refused(reason)`, or `unchanged`
/// (with a reason in quotes when it is the whole row).
enum Alt {
    Target(Ident),
    Refusal(Ident),
    Unchanged(Ident, Option<LitStr>),
}

impl Parse for Alt {
    fn parse(input: ParseStream) -> Result<Self> {
        let word = input.parse::<Ident>()?;
        if word == "refused" && input.peek(token::Paren) {
            let body;
            parenthesized!(body in input);
            // A reason may be a keyword (`refused(final)`), so read it with `parse_any`.
            let reason = Ident::parse_any(&body)?;
            if body.peek(Token![,]) {
                body.parse::<Token![,]>()?;
                let message = match Ident::parse_any(&body) {
                    Ok(second) => format!(
                        "`refused(..)` takes one reason: write `refused({reason}) | refused({second})`"
                    ),
                    Err(_) => "`refused(..)` takes one reason: write one `refused(reason)` for each".to_string(),
                };
                return Err(Error::new(word.span(), message));
            }
            if !body.is_empty() {
                return Err(body.error("expected one refusal reason"));
            }
            return Ok(Alt::Refusal(reason));
        }
        if word == "unchanged" {
            if !input.peek(token::Paren) {
                return Ok(Alt::Unchanged(word, None));
            }
            let body;
            parenthesized!(body in input);
            let needs_reason = || Error::new(word.span(), "`unchanged` needs a reason in quotes");
            let reason = body.parse::<LitStr>().map_err(|_| needs_reason())?;
            if reason.value().is_empty() || !body.is_empty() {
                return Err(needs_reason());
            }
            return Ok(Alt::Unchanged(word, Some(reason)));
        }
        Ok(Alt::Target(word))
    }
}

/// One side of a row: a single name, or a bracketed group of names.
struct Side {
    names: Vec<Ident>,
    /// Written with brackets, even around one name.
    grouped: bool,
}

fn parse_side(input: ParseStream) -> Result<Side> {
    if !input.peek(token::Bracket) {
        return Ok(Side {
            names: vec![input.parse::<Ident>()?],
            grouped: false,
        });
    }
    let body;
    let bracket = bracketed!(body in input);
    let names = Punctuated::<Ident, Token![,]>::parse_terminated(&body)?
        .into_iter()
        .collect::<Vec<_>>();
    if names.is_empty() {
        return Err(Error::new(
            bracket.span.join(),
            "empty group: write at least one name",
        ));
    }
    Ok(Side {
        names,
        grouped: true,
    })
}

/// Reads one written row and expands it to one `RowDecl` per (state, input) pair, state-major.
/// A group is expanded here, before any check, so every later stage sees one row per pair.
fn parse_rows(input: ParseStream, written: usize) -> Result<Vec<RowDecl>> {
    let states = parse_side(input)?;
    input.parse::<Token![+]>()?;
    let inputs = parse_side(input)?;
    let arrow = input.parse::<Token![=>]>()?;
    let alts = Punctuated::<Alt, Token![|]>::parse_separated_nonempty(input)?;

    let mut function = None;
    if at_word(input, "by") {
        expect_word(input, "by")?;
        function = Some(input.parse::<Path>()?);
    }
    let mut no_effects = None;
    if at_word(input, "no_effects") {
        expect_word(input, "no_effects")?;
        let reason;
        parenthesized!(reason in input);
        let reason = reason.parse::<LitStr>()?;
        if reason.value().trim().is_empty() {
            return Err(Error::new(
                reason.span(),
                "`no_effects` needs a reason: write `no_effects(\"why this row causes nothing\")`",
            ));
        }
        no_effects = Some(reason.value());
    }
    input.parse::<Token![;]>()?;

    let grouped = states.grouped || inputs.grouped;
    if grouped && function.is_none() && alts.len() != 1 {
        return Err(Error::new(
            arrow.spans[0],
            "a grouped row without a function takes one plain result: `refused(reason)`, \
             `unchanged(\"why\")` or one unit target. To choose between several results, \
             add `by f` (the function sees the input, not the state); \
             a row that needs its state is written on its own",
        ));
    }
    if grouped && function.is_some() && inputs.names.len() > 1 {
        return Err(Error::new(
            inputs.names[1].span(),
            "a group with a function takes one input: write `[A, B] + X by f`, \
             and give each other input its own line",
        ));
    }

    let mut targets = Vec::new();
    let mut refusals = Vec::new();
    let mut unchanged = Unchanged::Never;
    let mut same: Option<Ident> = None;
    for alt in alts {
        match alt {
            Alt::Target(target) if target == "same" => {
                if same.is_some() {
                    return Err(Error::new(target.span(), "`same` is written twice"));
                }
                if !matches!(unchanged, Unchanged::Never) {
                    return Err(Error::new(
                        target.span(),
                        "write the targets before `unchanged`",
                    ));
                }
                same = Some(target);
            }
            Alt::Target(target) => {
                if !matches!(unchanged, Unchanged::Never) {
                    return Err(Error::new(
                        target.span(),
                        "write the targets before `unchanged`",
                    ));
                }
                targets.push(target);
            }
            Alt::Refusal(reason) => refusals.push(reason),
            Alt::Unchanged(word, reason) => {
                match (&unchanged, &reason) {
                    (Unchanged::Never, _) => {}
                    (Unchanged::Decided, None) => {
                        return Err(Error::new(word.span(), "`unchanged` is written twice"));
                    }
                    _ => return Err(Error::new(word.span(), UNCHANGED_ALONE)),
                }
                unchanged = match reason {
                    Some(reason) => Unchanged::Always(reason),
                    None => Unchanged::Decided,
                };
            }
        }
    }

    if let Some(word) = &same {
        if !targets.is_empty() {
            return Err(Error::new(
                word.span(),
                "`same` stays in the state, so it cannot be combined with another target: \
                 write `same` with `refused(..)` or `unchanged` only, or list every state to move to",
            ));
        }
    }

    let mut rows = Vec::new();
    for (at, state) in states.names.iter().enumerate() {
        // A row's errors, a repeated pair among them, are reported at the row's span: the
        // state. The exception is a group of inputs when the state is not the repeat: then
        // the span is the input, so the error points at the name that repeats.
        let state_repeats = states.names[..at].iter().any(|seen| seen == state);
        for event in &inputs.names {
            let row_span = if state_repeats || !inputs.grouped {
                state.span()
            } else {
                event.span()
            };
            rows.push(RowDecl {
                state: state.clone(),
                input: event.clone(),
                targets: if same.is_some() {
                    vec![state.clone()]
                } else {
                    targets.clone()
                },
                refusals: refusals.clone(),
                function: function.clone(),
                unchanged: unchanged.clone(),
                no_effects: no_effects.clone(),
                same: same.is_some(),
                grouped,
                written,
                span: row_span,
            });
        }
    }
    Ok(rows)
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::expect_used)]
pub(crate) mod tests {
    use super::*;
    use quote::quote;

    pub(crate) fn toggle() -> Table {
        syn::parse2::<Table>(quote! {
            name: Toggle;
            refusals: "app.toggle";
            states { Off, TurningOn, On, TurningOff }
            inputs { Tap, Saved, Failed }
            start: Off;
            final: [];
            transitions {
                Off        + Tap    => TurningOn;
                Off        + Saved  => refused(not_saving);
                Off        + Failed => refused(not_saving);
                TurningOn  + Tap    => refused(busy);
                TurningOn  + Saved  => On;
                TurningOn  + Failed => Off;
                On         + Tap    => TurningOff;
                On         + Saved  => refused(not_saving);
                On         + Failed => refused(not_saving);
                TurningOff + Tap    => refused(busy);
                TurningOff + Saved  => Off;
                TurningOff + Failed => On;
            }
        })
        .unwrap()
    }

    fn compose_send() -> Table {
        syn::parse2::<Table>(quote! {
            name: ComposeSend;
            refusals: "structmux.compose";
            states {
                Idle,
                Editing  { text: String, cursor: usize },
                Sending  { text: String, request: u64 },
                Answered { request: u64 },
            }
            inputs {
                KeyInput    { key: Key },
                SendStarted { request: u64 },
                Answer      { request: u64 },
                Abandoned,
            }
            start: Idle;
            final: [];
            transitions {
                Idle     + KeyInput    => Editing                           by start_editing;
                Idle     + SendStarted => refused(not_editing);
                Editing  + KeyInput    => Editing | Idle                    by edit;
                Editing  + SendStarted => Sending                           by begin_send;
                Sending  + Answer      => Answered | refused(stale_answer)  by matches_request;
                Sending  + Abandoned   => Editing                           by back_to_editing;
                Answered + KeyInput    => Editing                           by start_editing_after;
            }
        })
        .unwrap()
    }

    fn names(idents: &[Ident]) -> Vec<String> {
        idents.iter().map(|i| i.to_string()).collect()
    }

    fn row<'a>(table: &'a Table, state: &str, input: &str) -> &'a RowDecl {
        table
            .rows
            .iter()
            .find(|r| r.state == state && r.input == input)
            .unwrap()
    }

    #[test]
    fn parses_toggle() {
        let t = toggle();
        assert_eq!(t.name, "Toggle");
        assert_eq!(t.namespace.value(), "app.toggle");
        assert_eq!(t.states.len(), 4);
        assert_eq!(t.inputs.len(), 3);
        assert_eq!(t.rows.len(), 12);
        assert_eq!(t.start, "Off");
        assert!(t.finals.is_empty());
        assert!(!t.acyclic && !t.reach_final);
        assert!(t.derives.is_empty());
        assert_eq!(names(&row(&t, "TurningOn", "Saved").targets), ["On"]);
        assert!(row(&t, "TurningOn", "Saved").refusals.is_empty());
        assert_eq!(names(&row(&t, "Off", "Saved").refusals), ["not_saving"]);
        assert!(row(&t, "Off", "Saved").function.is_none());
    }

    #[test]
    fn parses_compose_send() {
        let t = compose_send();
        let editing = t.states.iter().find(|k| k.name == "Editing").unwrap();
        let fields: Vec<(String, String)> = editing
            .fields
            .iter()
            .map(|f: &Field| {
                let ty = &f.ty;
                (f.name.to_string(), quote!(#ty).to_string())
            })
            .collect();
        assert_eq!(
            fields,
            [
                ("text".to_string(), "String".to_string()),
                ("cursor".to_string(), "usize".to_string()),
            ]
        );
        let sending = row(&t, "Sending", "Answer");
        assert_eq!(names(&sending.targets), ["Answered"]);
        assert_eq!(names(&sending.refusals), ["stale_answer"]);
        let function = sending.function.as_ref().unwrap();
        assert_eq!(quote!(#function).to_string(), "matches_request");
        let idle_key: &Kind = t.states.iter().find(|k| k.name == "Idle").unwrap();
        assert!(idle_key.fields.is_empty());
    }

    #[test]
    fn parses_flags_and_derive() {
        let t = syn::parse2::<Table>(quote! {
            name: Toggle;
            refusals: "app.toggle";
            derive: Debug, PartialEq;
            states { Off }
            inputs { Tap }
            start: Off;
            final: [Off];
            acyclic;
            reach_final;
            transitions { Off + Tap => Off; }
        })
        .unwrap();
        assert_eq!(t.derives.len(), 2);
        let derives: Vec<String> = t.derives.iter().map(|p| quote!(#p).to_string()).collect();
        assert_eq!(derives, ["Debug", "PartialEq"]);
        assert_eq!(names(&t.finals), ["Off"]);
        assert!(t.acyclic);
        assert!(t.reach_final);
    }

    #[test]
    fn parses_keyword_refusal_reason() {
        let t = syn::parse_str::<Table>(
            "name: M; refusals: \"app.m\"; states { A } inputs { X } start: A; \
             final: []; transitions { A + X => refused(final); }",
        )
        .unwrap();
        assert_eq!(names(&row(&t, "A", "X").refusals), ["final"]);
    }

    #[test]
    fn parses_empty_final() {
        let t = toggle();
        assert!(t.finals.is_empty());
    }

    #[test]
    fn rejects_unknown_header() {
        let err = syn::parse2::<Table>(quote! {
            name: Toggle;
            refusals: "app.toggle";
            colour: Red;
        })
        .err()
        .unwrap();
        assert!(err.to_string().contains("expected"), "got: {err}");
    }
}
