//! `open_devcontainer` — Windows Explorer shell extension that adds a
//! conditional "Open in Devcontainer" command.

mod devcontainer;

#[cfg(windows)]
mod com;
