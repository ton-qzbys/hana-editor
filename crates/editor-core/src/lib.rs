//! Hana Editor core. No Tauri dependency: the shell in `src-tauri` is a thin layer on top, and the MCP server (lane L7) uses
//! this crate too. Every lane adds its modules here; until a lane lands, its commands answer `EditorError::NotBuilt`.
pub mod contract;
pub mod error;
pub mod handlers;
pub mod jdk;
pub mod l4;
pub mod mcp;
pub mod mcp_log;
pub mod mcp_tools;
pub mod run;
pub mod selftest;
pub mod settings;
pub mod status_file;
pub mod words;
