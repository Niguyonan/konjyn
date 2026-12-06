//! KONJYN — a terminal toolkit for line-based combo lists.
//!
//! Every operation works on plain lines (the bytes between newlines), so the
//! same commands fit delimited dumps, wordlists, CSVs and any other list-shaped
//! text. The crate is std-only: no external dependencies.

pub mod config;
pub mod menu;
pub mod ops;
pub mod ui;
pub mod util;
