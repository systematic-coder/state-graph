//! Shapes the generated code must take: no derives forced on user types, one
//! code per shared reason, separate machines per module, and a machine with no
//! refusal at all.

use coded_error::{CodeCatalog, CodedError};
use state_graph::{machine, Machine, Step};

struct Editor(#[allow(dead_code)] String);

mod non_clone {
    use super::*;

    machine! {
        name: Typer;
        refusals: "app.typing";

        states { Idle, Typing { editor: Editor } }
        inputs { Start, Stop }

        start: Idle;
        final: [];

        transitions {
            Idle   + Start => Typing by open;
            Idle   + Stop  => refused(not_running);
            Typing + Start => refused(busy);
            Typing + Stop  => Idle;
        }
    }

    fn open(_s: &Idle, _i: &Start) -> Result<IdleStart, IdleStartRefusal> {
        Ok(IdleStart::Typing(Typing {
            editor: Editor(String::new()),
        }))
    }

    #[test]
    fn state_holding_a_non_clone_field_transitions() {
        let step = Typer::transition(&State::Idle(Idle), &Input::Start(Start));
        assert!(matches!(step, Step::Moved(State::Typing(_))));
    }
}

mod shared_reason {
    use super::*;

    machine! {
        name: Gate;
        refusals: "app.gate";

        states { A, B }
        inputs { Go, Stop }

        start: A;
        final: [];

        transitions {
            A + Go   => refused(busy) by refuse_a;
            A + Stop => B;
            B + Go   => refused(busy) by refuse_b;
            B + Stop => A;
        }
    }

    fn refuse_a(_s: &A, _i: &Go) -> Result<AGo, AGoRefusal> {
        Err(AGoRefusal::Busy)
    }

    fn refuse_b(_s: &B, _i: &Go) -> Result<BGo, BGoRefusal> {
        Err(BGoRefusal::Busy)
    }

    #[test]
    fn row_function_refusal_reaches_transition() {
        let step = Gate::transition(&State::A(A), &Input::Go(Go));
        assert!(matches!(step, Step::Refused(Refusal::Busy)));
    }

    #[test]
    fn both_row_refusals_convert_to_the_one_busy_code() {
        assert_eq!(Refusal::from(AGoRefusal::Busy), Refusal::Busy);
        assert_eq!(Refusal::from(BGoRefusal::Busy), Refusal::Busy);
        assert_eq!(Refusal::Busy.code(), "app.gate.busy");
    }

    #[test]
    fn refusal_enum_has_one_variant_per_distinct_reason() {
        assert_eq!(<Refusal as CodeCatalog>::codes().len(), 1);
    }
}

mod two_machines_a {
    use super::*;

    machine! {
        name: Lamp;
        refusals: "test.a";
        states { Off, On }
        inputs { Flip }
        start: Off;
        final: [];
        transitions {
            Off + Flip => On;
            On  + Flip => Off;
        }
    }

    #[test]
    fn first_machine_has_its_own_namespace() {
        assert_eq!(Lamp::GRAPH.refusal_namespace, "test.a");
    }
}

mod two_machines_b {
    use super::*;

    machine! {
        name: Lamp;
        refusals: "test.b";
        states { Off, On }
        inputs { Flip }
        start: Off;
        final: [];
        transitions {
            Off + Flip => On;
            On  + Flip => Off;
        }
    }

    #[test]
    fn second_machine_has_its_own_namespace() {
        assert_eq!(Lamp::GRAPH.refusal_namespace, "test.b");
    }
}

mod no_refusal {
    use super::*;

    machine! {
        name: Blink;
        refusals: "app.blink";
        states { On, Off }
        inputs { Tick }
        start: On;
        final: [];
        transitions {
            On  + Tick => Off;
            Off + Tick => On;
        }
    }

    #[test]
    fn machine_with_no_refusal_has_an_empty_catalog() {
        assert!(<Refusal as CodeCatalog>::codes().is_empty());
    }

    #[test]
    fn machine_with_no_refusal_still_transitions() {
        let step = Blink::transition(&State::On(On), &Input::Tick(Tick));
        assert!(matches!(step, Step::Moved(State::Off(Off))));
    }
}

mod keyword_reason {
    use super::*;

    machine! {
        name: Latch;
        refusals: "app.latch";

        states { A, B }
        inputs { X, Y }

        start: A;
        final: [B];

        transitions {
            A + X => B;
            A + Y => refused(final);
            B + X => refused(done);
            B + Y => refused(done);
        }
    }

    #[test]
    fn keyword_reason_is_a_refusal_with_its_code() {
        let step = Latch::transition(&State::A(A), &Input::Y(Y));
        assert!(matches!(step, Step::Refused(Refusal::Final)));
        assert_eq!(Refusal::Final.code(), "app.latch.final");
    }
}

mod result_state_names {
    use super::*;

    // Unit states named like the prelude `Result` variants. The helpers below
    // spell the prelude names out in full, as generated code must.
    machine! {
        name: Swap;
        refusals: "app.swap";

        states { Ok, Err }
        inputs { Go, Hold }

        start: Ok;
        final: [];

        transitions {
            Ok  + Go   => Err by go;
            Ok  + Hold => refused(busy) by hold;
            Err + Go   => refused(busy);
            Err + Hold => Ok;
        }
    }

    fn go(_s: &Ok, _i: &Go) -> ::core::result::Result<OkGo, OkGoRefusal> {
        ::core::result::Result::Ok(OkGo::Err(Err))
    }

    fn hold(_s: &Ok, _i: &Hold) -> ::core::result::Result<OkHold, OkHoldRefusal> {
        ::core::result::Result::Err(OkHoldRefusal::Busy)
    }

    #[test]
    fn states_named_ok_and_err_transition() {
        assert!(matches!(
            Swap::transition(&State::Ok(Ok), &Input::Go(Go)),
            Step::Moved(State::Err(_))
        ));
        assert!(matches!(
            Swap::transition(&State::Ok(Ok), &Input::Hold(Hold)),
            Step::Refused(Refusal::Busy)
        ));
        assert!(matches!(
            Swap::transition(&State::Err(Err), &Input::Hold(Hold)),
            Step::Moved(State::Ok(_))
        ));
    }
}

mod function_names_like_generated_locals {
    use super::*;

    #[derive(Clone)]
    pub struct Books;

    // Row functions named like the generated `transition_with` parameters.
    machine! {
        name: Echo;
        refusals: "app.echo";

        states { A, B }
        inputs { X, Y, Z }
        shared: Books;

        start: A;
        final: [B];

        transitions {
            A + X => B by state;
            A + Y => B by input;
            A + Z => B by shared;
            B + X => refused(done);
            B + Y => refused(done);
            B + Z => refused(done);
        }
    }

    fn state(_s: &A, _i: &X, _books: &mut Books) -> Result<AX, AXRefusal> {
        Ok(AX::B(B))
    }

    fn input(_s: &A, _i: &Y, _books: &mut Books) -> Result<AY, AYRefusal> {
        Ok(AY::B(B))
    }

    fn shared(_s: &A, _i: &Z, _books: &mut Books) -> Result<AZ, AZRefusal> {
        Ok(AZ::B(B))
    }

    #[test]
    fn a_row_function_may_share_a_name_with_a_generated_parameter() {
        let mut run = state_graph::Running::<Echo>::new(State::A(A), Books);
        assert!(matches!(
            run.apply(&Input::X(X)),
            state_graph::Applied::Moved { .. }
        ));
        let mut run = state_graph::Running::<Echo>::new(State::A(A), Books);
        assert!(matches!(
            run.apply(&Input::Y(Y)),
            state_graph::Applied::Moved { .. }
        ));
        let mut run = state_graph::Running::<Echo>::new(State::A(A), Books);
        assert!(matches!(
            run.apply(&Input::Z(Z)),
            state_graph::Applied::Moved { .. }
        ));
    }
}
