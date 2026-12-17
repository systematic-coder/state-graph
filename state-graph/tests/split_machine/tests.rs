use super::*;
use state_graph::{Machine, Step};

fn editing(text: &str) -> State {
    State::Editing(Editing {
        text: text.to_string(),
    })
}

#[test]
fn a_short_story_goes_through_the_split_machine() {
    let edited = Compose::transition(
        &editing(""),
        &Input::Edit(Edit {
            text: "hello".to_string(),
        }),
    );
    assert_eq!(edited, Step::Moved(editing("hello")));
    let sent = Compose::transition(&editing("hello"), &Input::Send(Send));
    let sending = State::Sending(Sending {
        text: "hello".to_string(),
    });
    assert_eq!(sent, Step::Moved(sending.clone()));
    assert_eq!(
        Compose::transition(&sending, &Input::Done(Done)),
        Step::Moved(State::Sent(Sent))
    );
    assert_eq!(
        Compose::transition(&State::Sent(Sent), &Input::Done(Done)),
        Step::Unchanged
    );
}

#[test]
fn an_empty_message_is_refused() {
    let step = Compose::transition(&editing(""), &Input::Send(Send));
    assert_eq!(step.refusal().map(Compose::refusal_name), Some("empty"));
}
