//! Real I/O the commands use directly: files, links, backups, Git, and the
//! watcher's files. Nothing here decides anything; tests run it on temporary
//! folders and scratch Git repositories.

pub mod backups;
pub mod files;
pub mod git;
pub mod links;
pub mod plists;
pub mod process;
pub mod repo;
pub mod watch_state;
