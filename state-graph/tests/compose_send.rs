//! The spec's ComposeSend machine: row functions written here, in this module.

use state_graph::{machine, Machine, Step};

machine! {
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

#[test]
fn stale_answer_hands_the_sending_state_back_intact() {
    let state = State::Sending(Sending {
        text: "hi".to_string(),
        request: 7,
    });
    match ComposeSend::transition(state, Input::Answer(Answer { request: 6 })) {
        Step::Refused(State::Sending(s), reason) => {
            assert_eq!(s.text, "hi");
            assert_eq!(s.request, 7);
            assert_eq!(reason, Refusal::StaleAnswer);
        }
        _ => panic!("expected the stale answer to be refused"),
    }
}

#[test]
fn matching_answer_moves_to_answered() {
    let state = State::Sending(Sending {
        text: "hi".to_string(),
        request: 7,
    });
    match ComposeSend::transition(state, Input::Answer(Answer { request: 7 })) {
        Step::Moved(State::Answered(a)) => assert_eq!(a.request, 7),
        _ => panic!("expected the matching answer to move the machine"),
    }
}

#[test]
fn send_started_moves_the_text_into_sending() {
    let state = State::Editing(Editing {
        text: "hi".to_string(),
        cursor: 2,
    });
    match ComposeSend::transition(state, Input::SendStarted(SendStarted { request: 9 })) {
        Step::Moved(State::Sending(s)) => {
            assert_eq!(s.text, "hi");
            assert_eq!(s.request, 9);
        }
        _ => panic!("expected the send to start"),
    }
}

#[test]
fn state_name_is_the_declared_name() {
    let state = State::Sending(Sending {
        text: String::new(),
        request: 1,
    });
    assert_eq!(state.name(), "Sending");
}
