//! A `same` group: one function for several states that stay where they are. The
//! function sees the input and the shared data, never the state.

#![allow(clippy::expect_used)]

use state_graph::{machine, Applied, Machine, Running};

#[derive(Clone, Debug, PartialEq, Default)]
pub struct Books {
    pub queued: u32,
}

mod grouped {
    use super::*;

    machine! {
        name: Desk;
        refusals: "app.desk";
        derive: Debug, Clone, PartialEq;

        states { Idle, Busy { job: u32 }, Closing }
        inputs { Queue, Finish, Start }
        shared: Books;

        start: Idle;
        final: [];

        transitions {
            [Idle, Busy] + Queue => same | refused(queue_full) by queue_up;
            Closing + Queue => refused(closing);
            Idle + Finish => Closing;
            Busy + Finish => Closing;
            Closing + Finish => Idle;
            Idle + Start => Busy by start_busy;
            [Busy, Closing] + Start => refused(already);
        }
    }

    fn start_busy(
        _s: &Idle,
        _i: &Start,
        _books: &mut Books,
    ) -> Result<IdleStart, IdleStartRefusal> {
        Ok(IdleStart::Busy(Busy { job: 1 }))
    }

    fn queue_up(_i: &Queue, books: &mut Books) -> Result<(), QueueUpRefusal> {
        books.queued += 1;
        if books.queued > 2 {
            return Err(QueueUpRefusal::QueueFull);
        }
        Ok(())
    }

    pub fn desk_rows() -> Vec<(String, String, Vec<String>)> {
        Desk::GRAPH
            .rows
            .iter()
            .map(|r| {
                (
                    r.state.to_string(),
                    r.input.to_string(),
                    r.targets.iter().map(|t| t.to_string()).collect(),
                )
            })
            .collect()
    }

    #[test]
    fn a_unit_state_and_a_state_with_data_both_stay() {
        let mut run = Running::<Desk>::new(State::Idle(Idle), Books::default());
        assert!(matches!(
            run.apply(&Input::Queue(Queue)),
            Applied::Moved { .. }
        ));
        assert_eq!(run.state(), &State::Idle(Idle));
        assert_eq!(run.shared().queued, 1);

        let busy = State::Busy(Busy { job: 7 });
        let mut run = Running::<Desk>::new(busy.clone(), Books::default());
        assert!(matches!(
            run.apply(&Input::Queue(Queue)),
            Applied::Moved { .. }
        ));
        assert_eq!(run.state(), &busy);
        assert_eq!(run.shared().queued, 1);
    }

    #[test]
    fn a_refusal_leaves_state_and_shared_data_as_they_were() {
        let mut run = Running::<Desk>::new(State::Idle(Idle), Books { queued: 2 });
        match run.apply(&Input::Queue(Queue)) {
            Applied::Refused { reason } => assert_eq!(reason, Refusal::QueueFull),
            other => panic!("expected a refusal, got {other:?}"),
        }
        assert_eq!(run.state(), &State::Idle(Idle));
        assert_eq!(run.shared(), &Books { queued: 2 });
    }
}

mod by_row {
    use super::*;

    machine! {
        name: Desk;
        refusals: "app.desk";
        derive: Debug, Clone, PartialEq;

        states { Idle, Busy { job: u32 }, Closing }
        inputs { Queue, Finish, Start }
        shared: Books;

        start: Idle;
        final: [];

        transitions {
            Idle + Queue => same | refused(queue_full) by queue_up;
            Busy + Queue => same | refused(queue_full) by queue_up_busy;
            Closing + Queue => refused(closing);
            Idle + Finish => Closing;
            Busy + Finish => Closing;
            Closing + Finish => Idle;
            Idle + Start => Busy by start_busy;
            [Busy, Closing] + Start => refused(already);
        }
    }

    fn start_busy(
        _s: &Idle,
        _i: &Start,
        _books: &mut Books,
    ) -> Result<IdleStart, IdleStartRefusal> {
        Ok(IdleStart::Busy(Busy { job: 1 }))
    }

    fn queue_up(_i: &Queue, _books: &mut Books) -> Result<(), QueueUpRefusal> {
        Ok(())
    }

    fn queue_up_busy(_i: &Queue, _books: &mut Books) -> Result<(), QueueUpBusyRefusal> {
        Ok(())
    }

    #[test]
    fn the_graph_equals_the_table_written_group_by_group() {
        let grouped = super::grouped::desk_rows();
        let single: Vec<_> = Desk::GRAPH
            .rows
            .iter()
            .map(|r| {
                (
                    r.state.to_string(),
                    r.input.to_string(),
                    r.targets.iter().map(|t| t.to_string()).collect::<Vec<_>>(),
                )
            })
            .collect();
        let mut a = grouped;
        let mut b = single;
        a.sort();
        b.sort();
        assert_eq!(a, b);
    }
}

mod plain {
    use super::*;

    machine! {
        name: Ping;
        refusals: "app.ping";
        derive: Debug, Clone, PartialEq;

        states { A, B { n: u32 } }
        inputs { Poke, Go }

        start: A;
        final: [];

        transitions {
            [A, B] + Poke => same;
            A + Go => B by to_b;
            B + Go => A;
        }
    }

    fn to_b(_s: &A, _i: &Go) -> Result<AGo, AGoRefusal> {
        Ok(AGo::B(B { n: 1 }))
    }

    #[test]
    fn same_without_a_function_moves_and_keeps_the_state() {
        let state = State::B(B { n: 4 });
        let step = Ping::transition(&state, &Input::Poke(Poke));
        assert_eq!(step, state_graph::Step::Moved(state));
        let step = Ping::transition(&State::A(A), &Input::Poke(Poke));
        assert_eq!(step, state_graph::Step::Moved(State::A(A)));
    }
}
