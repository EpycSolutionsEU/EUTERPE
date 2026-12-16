//! SQLite storage.
//!
//! The schema is created on start-up with `CREATE TABLE IF NOT EXISTS`, which is
//! enough for a self-hosted single-node deployment: the operator can point
//! `EUTERPE_DB` at a file and back it up like any other SQLite database. Writes
//! are serialised through one connection, which keeps the implementation simple
//! without giving up correctness.

use std::path::Path;
use std::sync::Mutex;

use rusqlite::Connection;

use crate::error::{ApiError, ApiResult};
use crate::schema;

/// A handle to the SQLite database.
pub struct Db {
    conn: Mutex<Connection>,
}

impl Db {
    /// Open (or create) the database at `path`.
    pub fn open(path: &Path) -> ApiResult<Self> {
        if let Some(parent) = path.parent() {
            std::fs::create_dir_all(parent)
                .map_err(|err| ApiError::Internal(format!("create db dir: {err}")))?;
        }
        let conn = Connection::open(path)
            .map_err(|err| ApiError::Internal(format!("open database: {err}")))?;
        Self::from_connection(conn)
    }

    /// Open an in-memory database (used by tests).
    pub fn open_in_memory() -> ApiResult<Self> {
        let conn = Connection::open_in_memory()
            .map_err(|err| ApiError::Internal(format!("open database: {err}")))?;
        Self::from_connection(conn)
    }

    fn from_connection(conn: Connection) -> ApiResult<Self> {
        conn.pragma_update(None, "journal_mode", "WAL")
            .map_err(|err| ApiError::Internal(format!("enable WAL: {err}")))?;
        conn.pragma_update(None, "foreign_keys", "ON")
            .map_err(|err| ApiError::Internal(format!("enable foreign keys: {err}")))?;
        let db = Db {
            conn: Mutex::new(conn),
        };
        db.migrate()?;
        Ok(db)
    }

    /// Create every table this backend needs.
    fn migrate(&self) -> ApiResult<()> {
        self.with(|conn| {
            conn.execute_batch(schema::SCHEMA)
                .map_err(|err| ApiError::Internal(format!("migrate: {err}")))?;
            Ok(())
        })
    }

    /// Run `f` with exclusive access to the connection.
    ///
    /// The guard is never held across an `await`: callers run synchronous
    /// statements inside the closure.
    pub fn with<T>(&self, f: impl FnOnce(&Connection) -> ApiResult<T>) -> ApiResult<T> {
        let guard = self
            .conn
            .lock()
            .map_err(|_| ApiError::Internal("database lock poisoned".into()))?;
        f(&guard)
    }
}
