pub mod agents;
pub mod cli;
pub mod config;
pub mod doctor;
pub mod docx_export;
pub mod editor;
pub mod forensics;
pub mod installer;
pub mod llm;
pub mod modes;
pub mod retrieval;
pub mod verify;

pub const VERSION: &str = env!("CARGO_PKG_VERSION");
