//! Sound on its way to the speakers.

pub(crate) mod audioproxy;
pub(crate) mod autoeq;
pub(crate) mod autopause;
pub(crate) mod eqstore;
pub(crate) mod meters;
pub(crate) mod preview;
#[cfg(target_os = "linux")]
pub(crate) mod pwtap;
pub(crate) mod spectrum;
