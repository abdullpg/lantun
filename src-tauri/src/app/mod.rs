//! Starting the app and keeping it running: boot, setup, events and the command list.

use super::*;

#[cfg(target_os = "linux")]
mod linux;
#[cfg(target_os = "linux")]
pub(crate) use linux::*;
mod boot;
pub(crate) use boot::*;
mod setup;
pub(crate) use setup::*;
mod migrate;
pub(crate) mod paths;
pub(crate) use migrate::*;
mod handlers;
pub(crate) use handlers::*;
mod events;
pub(crate) use events::*;
mod pump;
pub(crate) use pump::*;

#[cfg(test)]
mod tests;
