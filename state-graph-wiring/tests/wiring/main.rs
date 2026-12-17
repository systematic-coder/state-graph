//! One test binary, so the shared domain in `support` is used by every module and nothing in it
//! is dead code.
mod cross_crate;
mod errors;
mod levels;
mod limits;
mod messages;
mod needed;
mod no_std;
mod shared;
mod store;
mod support;
