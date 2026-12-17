/// A point in the program's one counter. A larger stamp is later, whatever its type or id.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord)]
pub struct Stamp(u64);

/// The program-wide counter. Every stamp comes from here, so an id that was removed and added
/// again never looks like the machine that held it before.
#[derive(Clone, Debug, Default)]
pub(crate) struct Versions {
    counter: u64,
}

impl Versions {
    pub(crate) fn stamp(&mut self) -> Stamp {
        self.counter += 1;
        Stamp(self.counter)
    }
}
