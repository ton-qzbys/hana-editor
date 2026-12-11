//! Hana Editor core. No Tauri dependency: the shell in `src-tauri` is a thin layer on top, and the MCP server (lane L7) uses
//! this crate too. Every lane adds its modules here; until a lane lands, its commands answer `EditorError::NotBuilt`.
pub mod contract;
pub mod error;
pub mod git;
pub mod handlers;
pub mod selftest;
pub mod settings;
pub mod terminal;
pub mod words;
