//! TodoSuper core: shared business logic for the desktop app and the uTools plugin.
//!
//! Storage is SQLite (bundled, no system dependency). The public surface is:
//! - `model`: task / project / tag / focus-session types
//! - `store`: persistence + queries
//! - `nl`: natural-language quick-add parsing
//! - `recur`: recurrence expansion
//! - `api`: tiny HTTP JSON API used by the uTools plugin and the desktop UI
//! - `export`: JSON / Markdown / CSV / ICS import & export

pub mod api;
pub mod export;
pub mod mcp;
pub mod model;
pub mod nl;
pub mod paths;
pub mod recur;
pub mod store;
pub mod update;

pub use model::*;
pub use store::Store;

/// Errors surfaced to both the HTTP API and the desktop UI.
#[derive(Debug)]
pub enum Error {
    Db(rusqlite::Error),
    Json(serde_json::Error),
    Io(std::io::Error),
    BadRequest(String),
    NotFound(String),
    Internal(String),
}

impl std::fmt::Display for Error {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Error::Db(e) => write!(f, "database error: {e}"),
            Error::Json(e) => write!(f, "json error: {e}"),
            Error::Io(e) => write!(f, "io error: {e}"),
            Error::BadRequest(m) => write!(f, "{m}"),
            Error::NotFound(m) => write!(f, "{m}"),
            Error::Internal(m) => write!(f, "{m}"),
        }
    }
}

impl std::error::Error for Error {}

impl From<rusqlite::Error> for Error {
    fn from(e: rusqlite::Error) -> Self {
        Error::Db(e)
    }
}
impl From<serde_json::Error> for Error {
    fn from(e: serde_json::Error) -> Self {
        Error::Json(e)
    }
}
impl From<std::io::Error> for Error {
    fn from(e: std::io::Error) -> Self {
        Error::Io(e)
    }
}

pub type Result<T> = std::result::Result<T, Error>;
