use crate::Code;
use crate::HoldsMachine;
use core::fmt;
use state_graph::Machine;

/// Why a start was refused. The code of each reason is fixed and lives under `wiring.start`, so it
/// cannot clash with the `refusals:` namespace of a machine unless an app names its own
/// namespace `wiring.start`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum StartRefusal {
    /// The state given is not the machine's start state.
    WrongStartState,
    /// The id is taken.
    Duplicate,
    /// There is a `T`, and something names `Unique<T>`.
    OnlyOne,
    /// The parent that `parent_id` names is not there.
    ParentMissing,
    /// The `SameId` or `Parent` it needs is of the starter's type and is not the machine that
    /// sent the start.
    NotItsStarter,
}

impl Code for StartRefusal {
    fn code(&self) -> &'static str {
        match self {
            Self::WrongStartState => "wiring.start.wrong_start_state",
            Self::Duplicate => "wiring.start.duplicate",
            Self::OnlyOne => "wiring.start.only_one",
            Self::ParentMissing => "wiring.start.parent_missing",
            Self::NotItsStarter => "wiring.start.not_its_starter",
        }
    }
}

/// One refusal of a machine of one type: an input the machine turned down, with the machine's own
/// refusal value (`R` is the `Refusal` that its `machine!` wrote), or a start the program
/// refused.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Refused<R> {
    /// The machine refused an input.
    Input(R),
    /// A start was refused.
    Start(StartRefusal),
}

/// The full code: `namespace.reason` for an input (`setup.screen.not_offered`), and
/// `wiring.start.reason` for a start.
impl<R: coded_error::CodedError + fmt::Debug + Sync> Code for Refused<R> {
    fn code(&self) -> &'static str {
        match self {
            Self::Input(reason) => reason.code(),
            Self::Start(reason) => reason.code(),
        }
    }
}

/// The refusal of a machine type, as the report keeps it: `RefusedOf<Job>` names it without
/// naming the enum that `machine!` wrote, so it works when that enum sits in a private module.
pub type RefusedOf<T> = Refused<<<T as HoldsMachine>::Machine as Machine>::Refusal>;
