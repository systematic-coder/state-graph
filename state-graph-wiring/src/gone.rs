use core::fmt::Debug;

/// A value, usually one enum of the app, that a host or a test acts on. The report holds the
/// value itself, so nobody compares text.
pub trait Code: Debug + Sync {
    /// A short stable name for this value, for logs and for the host's own tables.
    fn code(&self) -> &'static str;
}

/// What a message or an edit does when its target is not there.
#[derive(Clone, Copy, Debug)]
pub enum Gone {
    /// It is expected; the text says why.
    Ignore(&'static str),
    /// The report carries this code.
    Report(&'static dyn Code),
}
