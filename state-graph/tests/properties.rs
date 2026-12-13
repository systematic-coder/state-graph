//! Random input sequences against the ComposeSend machine: the machine never
//! panics, a refusal hands back the state it was given, and a sending state
//! always carries the id of the last accepted send.

use proptest::prelude::*;
use state_graph::{machine, Machine, Step};

machine! {
    name: ComposeSend;
    refusals: "structmux.compose_props";
    derive: Debug, Clone, PartialEq;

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
        Idle     + Answer      => refused(no_send);
        Idle     + Abandoned   => refused(no_send);
        Editing  + KeyInput    => Editing | Idle                    by edit;
        Editing  + SendStarted => Sending                           by begin_send;
        Editing  + Answer      => refused(no_send);
        Editing  + Abandoned   => refused(no_send);
        Sending  + KeyInput    => refused(busy);
        Sending  + SendStarted => refused(busy);
        Sending  + Answer      => Answered | refused(stale_answer)  by matches_request;
        Sending  + Abandoned   => Editing                           by back_to_editing;
        Answered + KeyInput    => Editing                           by start_editing_after;
        Answered + SendStarted => refused(not_editing);
        Answered + Answer      => refused(already_answered);
        Answered + Abandoned   => refused(no_send);
    }
}

#[derive(Debug, Clone, PartialEq)]
pub enum Key {
    Letter(char),
    Backspace,
    ArrowLeft,
    Enter,
    Escape,
}

fn editing_from_key(c: Option<char>) -> Editing {
    match c {
        Some(c) => Editing {
            text: c.to_string(),
            cursor: 1,
        },
        None => Editing {
            text: String::new(),
            cursor: 0,
        },
    }
}

fn start_editing(_s: Idle, i: &KeyInput) -> Result<IdleKeyInput, (Idle, IdleKeyInputRefusal)> {
    let first = match i.key {
        Key::Letter(c) => Some(c),
        _ => None,
    };
    Ok(IdleKeyInput::Editing(editing_from_key(first)))
}

fn edit(s: Editing, i: &KeyInput) -> Result<EditingKeyInput, (Editing, EditingKeyInputRefusal)> {
    let Editing { mut text, cursor } = s;
    match i.key {
        Key::Letter(c) => {
            text.push(c);
            Ok(EditingKeyInput::Editing(Editing {
                text,
                cursor: cursor + 1,
            }))
        }
        Key::Backspace if text.is_empty() => Ok(EditingKeyInput::Idle(Idle)),
        Key::Backspace => {
            text.pop();
            Ok(EditingKeyInput::Editing(Editing {
                text,
                cursor: cursor.saturating_sub(1),
            }))
        }
        Key::Escape => Ok(EditingKeyInput::Idle(Idle)),
        Key::ArrowLeft | Key::Enter => Ok(EditingKeyInput::Editing(Editing { text, cursor })),
    }
}

fn begin_send(
    s: Editing,
    i: &SendStarted,
) -> Result<EditingSendStarted, (Editing, EditingSendStartedRefusal)> {
    Ok(EditingSendStarted::Sending(Sending {
        text: s.text,
        request: i.request,
    }))
}

fn back_to_editing(
    s: Sending,
    _i: &Abandoned,
) -> Result<SendingAbandoned, (Sending, SendingAbandonedRefusal)> {
    Ok(SendingAbandoned::Editing(Editing {
        cursor: s.text.len(),
        text: s.text,
    }))
}

fn start_editing_after(
    _s: Answered,
    i: &KeyInput,
) -> Result<AnsweredKeyInput, (Answered, AnsweredKeyInputRefusal)> {
    let first = match i.key {
        Key::Letter(c) => Some(c),
        _ => None,
    };
    Ok(AnsweredKeyInput::Editing(editing_from_key(first)))
}

fn matches_request(
    s: Sending,
    i: &Answer,
) -> Result<SendingAnswer, (Sending, SendingAnswerRefusal)> {
    if i.request == s.request {
        Ok(SendingAnswer::Answered(Answered { request: s.request }))
    } else {
        Err((s, SendingAnswerRefusal::StaleAnswer))
    }
}

fn key() -> impl Strategy<Value = Key> {
    prop_oneof![
        any::<char>().prop_map(Key::Letter),
        Just(Key::Backspace),
        Just(Key::ArrowLeft),
        Just(Key::Enter),
        Just(Key::Escape),
    ]
}

fn input() -> impl Strategy<Value = Input> {
    prop_oneof![
        key().prop_map(|key| Input::KeyInput(KeyInput { key })),
        (0u64..4).prop_map(|request| Input::SendStarted(SendStarted { request })),
        (0u64..4).prop_map(|request| Input::Answer(Answer { request })),
        Just(Input::Abandoned(Abandoned)),
    ]
}

proptest! {
    #[test]
    fn random_inputs_never_panic(inputs in prop::collection::vec(input(), 0..=200)) {
        let mut state = State::Idle(Idle);
        // The request id of the last SendStarted that moved the machine.
        let mut last_accepted: Option<u64> = None;

        for input in inputs {
            let before = state.clone();
            let send_id = match &input {
                Input::SendStarted(s) => Some(s.request),
                _ => None,
            };
            match ComposeSend::transition(state, input) {
                Step::Moved(next) => {
                    if let Some(id) = send_id {
                        last_accepted = Some(id);
                    }
                    state = next;
                }
                Step::Refused(prior, _reason) => {
                    prop_assert_eq!(&prior, &before);
                    state = prior;
                }
            }
            if let State::Sending(sending) = &state {
                prop_assert_eq!(Some(sending.request), last_accepted);
            }
        }
    }
}
