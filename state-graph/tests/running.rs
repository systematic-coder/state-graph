//! `Running`: one call steps the machine and says what happened.

use state_graph::{machine, Applied, Machine, Running};

mod light {
    use super::*;

    machine! {
        name: Light;
        refusals: "app.light";
        derive: Debug, Clone, PartialEq;

        states { Off, On { level: u8 } }
        inputs { Switch, Dim }

        start: Off;
        final: [];

        transitions {
            Off + Switch => On by turn_on;
            Off + Dim    => refused(dark);
            On  + Switch => Off;
            On  + Dim    => On | refused(at_minimum) by dim;
        }
    }

    fn turn_on(_s: &Off, _i: &Switch) -> Result<OffSwitch, OffSwitchRefusal> {
        Ok(OffSwitch::On(On { level: 3 }))
    }

    fn dim(s: &On, _i: &Dim) -> Result<OnDim, OnDimRefusal> {
        match s.level {
            0 => Err(OnDimRefusal::AtMinimum),
            n => Ok(OnDim::On(On { level: n - 1 })),
        }
    }

    #[test]
    fn refusal_keeps_state() {
        let mut run = Running::<Light>::start(State::Off(Off));
        let applied = run.apply(&Input::Dim(Dim));
        assert!(matches!(
            applied,
            Applied::Refused {
                reason: Refusal::Dark
            }
        ));
        assert_eq!(run.state(), &State::Off(Off));
    }

    #[test]
    fn moved_returns_empty_effects_without_reactions() {
        let mut run = Running::<Light>::start(State::Off(Off));
        match run.apply(&Input::Switch(Switch)) {
            Applied::Moved { effects } => assert!(effects.is_empty()),
            _ => panic!("expected a move"),
        }
        assert_eq!(run.state(), &State::On(On { level: 3 }));
        let _: &state_graph::NoShared = run.shared();
    }

    #[test]
    fn running_is_clone() {
        #[derive(Clone)]
        struct Holder {
            run: Running<Light>,
        }
        let mut a = Holder {
            run: Running::start(State::Off(Off)),
        };
        let b = a.clone();
        let _ = a.run.apply(&Input::Switch(Switch));
        assert_eq!(a.run.state(), &State::On(On { level: 3 }));
        assert_eq!(b.run.state(), &State::Off(Off));
    }

    #[test]
    fn running_and_applied_are_debug() {
        let mut run = Running::<Light>::start(State::Off(Off));
        let applied = run.apply(&Input::Switch(Switch));
        assert_eq!(format!("{applied:?}"), "Moved { effects: [] }");
        assert_eq!(
            format!("{run:?}"),
            "Running { state: On(On { level: 3 }), shared: NoShared }"
        );
        let applied = run.apply(&Input::Dim(Dim));
        assert_eq!(format!("{applied:?}"), "Moved { effects: [] }");
        let mut run = Running::<Light>::start(State::Off(Off));
        assert_eq!(
            format!("{:?}", run.apply(&Input::Dim(Dim))),
            "Refused { reason: Dark }"
        );
    }

    #[test]
    fn new_starts_from_a_state_with_data() {
        let mut run = Running::<Light>::new(State::On(On { level: 0 }), state_graph::NoShared);
        assert!(matches!(
            run.apply(&Input::Dim(Dim)),
            Applied::Refused {
                reason: Refusal::AtMinimum
            }
        ));
        let mut run = Running::<Light>::new(State::On(On { level: 2 }), state_graph::NoShared);
        let _ = run.apply(&Input::Dim(Dim));
        assert_eq!(run.state(), &State::On(On { level: 1 }));
    }
}

mod not_clone {
    use super::*;

    // Neither the state nor the machine's types derive Clone.
    struct Handle(u32);

    machine! {
        name: Door;
        refusals: "app.door";

        states { Shut, Open { handle: Handle } }
        inputs { Push }

        start: Shut;
        final: [Open];

        transitions {
            Shut + Push => Open by open;
            Open + Push => refused(already_open);
        }
    }

    fn open(_s: &Shut, _i: &Push) -> Result<ShutPush, ShutPushRefusal> {
        Ok(ShutPush::Open(Open { handle: Handle(7) }))
    }

    #[test]
    fn state_without_clone() {
        let mut run = Running::<Door>::start(State::Shut(Shut));
        assert!(matches!(
            run.apply(&Input::Push(Push)),
            Applied::Moved { .. }
        ));
        match run.state() {
            State::Open(open) => assert_eq!(open.handle.0, 7),
            State::Shut(_) => panic!("expected Open"),
        }
        assert!(matches!(
            run.apply(&Input::Push(Push)),
            Applied::Refused {
                reason: Refusal::AlreadyOpen
            }
        ));
        assert_eq!(Door::refusal_name(&Refusal::AlreadyOpen), "already_open");
    }
}
