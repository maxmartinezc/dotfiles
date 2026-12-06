//! The dotfiles core: pure rules on plain data. Nothing here touches the
//! file system, Git, processes, or the terminal; the `dotfiles` command does
//! that, passes the facts in, and acts on the results.

pub mod adopt;
pub mod audit;
pub mod changes;
pub mod fingerprint;
pub mod interval;
pub mod link_plan;
pub mod manifest;
pub mod npm;
pub mod paths;
pub mod place;
pub mod plist;
pub mod release;
pub mod status;
pub mod steps;
pub mod tools;
pub mod watcher;
