//! ScriptHost trait and ScriptSqlBridge for rAthena script execution.
//! Provides the host-side interface the coroutine VM calls into for
//! NPC interaction, SQL access, and suspend/resume points.
//! Zero unsafe_code, no dependency on rathena-map, strict clippy.

use crate::vm::Value;
use thiserror::Error;

/// Result type for ScriptHost operations.
pub type ScriptHostResult<T> = Result<T, ScriptHostError>;

/// Errors raised by the ScriptHost.
#[derive(Debug, Clone, PartialEq, Eq, Error)]
pub enum ScriptHostError {
    #[error("attached rider {0} no longer exists (disconnected)")]
    RiderGone(u32),
    #[error("SQL query failed: {0}")]
    SqlError(String),
    #[error("host operation not supported: {0}")]
    NotSupported(String),
}

/// Bridge for SQL operations exposed to scripts via `query_sql` / `escape_sql`.
/// Implementations are provided by the embedding server (rathena-map) and
/// are intentionally decoupled from the script crate.
pub trait ScriptSqlBridge {
    /// Execute a read/write SQL query and return rows as columns of Values.
    fn query_sql(&mut self, query: &str) -> ScriptHostResult<Vec<Vec<Value>>>;

    /// Escape a string for safe inclusion in SQL literals.
    fn escape_sql(&mut self, s: &str) -> ScriptHostResult<String>;
}

/// Host interface for the coroutine VM.
/// The VM calls into this trait at suspend/resume points (mes, next, close,
/// close2, menu, select, prompt, input, sleep2, progressbar) and for SQL
/// access (query_sql, escape_sql).
///
/// Implementations are supplied by the embedding server (rathena-map) and
/// must NOT depend on rathena-map types — this trait uses only primitive
/// and script-crate types to keep the dependency direction correct.
pub trait ScriptHost {
    /// Return the currently attached rider/character ID, or None if none.
    fn attached_rid(&self) -> Option<u32>;

    /// Check whether the attached rider still exists (used after sleep2
    /// wakeup to detect disconnects).
    fn rider_exists(&self, rid: u32) -> bool;

    /// Show a message to the player (mes). Returns the next page token or
    /// None to continue.
    fn show_mes(&mut self, msg: &str) -> ScriptHostResult<Option<u32>>;

    /// Show the next page (next). Returns true if the client should wait
    /// for the next page.
    fn show_next(&mut self) -> ScriptHostResult<bool>;

    /// Close the NPC interaction (close). Returns true if the session ends.
    fn show_close(&mut self) -> ScriptHostResult<bool>;

    /// Close the client dialog but keep the server-side script running
    /// (close2). Returns true if the server-side script should continue.
    fn show_close2(&mut self) -> ScriptHostResult<bool>;

    /// Show a menu and return the selected option index.
    fn show_menu(&mut self, options: &[&str]) -> ScriptHostResult<usize>;

    /// Show a select list and return the selected option index.
    fn show_select(&mut self, options: &[&str]) -> ScriptHostResult<usize>;

    /// Show a prompt dialog and return the player's input.
    fn show_prompt(&mut self, msg: &str) -> ScriptHostResult<String>;

    /// Request an input dialog for a variable.
    fn show_input(&mut self, var_name: &str) -> ScriptHostResult<String>;

    /// Sleep for the given milliseconds (sleep2). Returns the wakeup tick.
    fn request_sleep2(&mut self, ms: u32) -> ScriptHostResult<i32>;

    /// Show a progress bar (progressbar).
    fn show_progressbar(&mut self, msg: &str, ms: u32) -> ScriptHostResult<()>;

    /// SQL bridge accessor.
    fn sql(&mut self) -> &mut dyn ScriptSqlBridge;
}

/// Blanket implementation so any `T: ScriptHost` can be used where
/// `&dyn ScriptHost` is needed.
impl<T: ScriptHost + ?Sized> ScriptHost for &mut T {
    fn attached_rid(&self) -> Option<u32> {
        (**self).attached_rid()
    }
    fn rider_exists(&self, rid: u32) -> bool {
        (**self).rider_exists(rid)
    }
    fn show_mes(&mut self, msg: &str) -> ScriptHostResult<Option<u32>> {
        (**self).show_mes(msg)
    }
    fn show_next(&mut self) -> ScriptHostResult<bool> {
        (**self).show_next()
    }
    fn show_close(&mut self) -> ScriptHostResult<bool> {
        (**self).show_close()
    }
    fn show_close2(&mut self) -> ScriptHostResult<bool> {
        (**self).show_close2()
    }
    fn show_menu(&mut self, options: &[&str]) -> ScriptHostResult<usize> {
        (**self).show_menu(options)
    }
    fn show_select(&mut self, options: &[&str]) -> ScriptHostResult<usize> {
        (**self).show_select(options)
    }
    fn show_prompt(&mut self, msg: &str) -> ScriptHostResult<String> {
        (**self).show_prompt(msg)
    }
    fn show_input(&mut self, var_name: &str) -> ScriptHostResult<String> {
        (**self).show_input(var_name)
    }
    fn request_sleep2(&mut self, ms: u32) -> ScriptHostResult<i32> {
        (**self).request_sleep2(ms)
    }
    fn show_progressbar(&mut self, msg: &str, ms: u32) -> ScriptHostResult<()> {
        (**self).show_progressbar(msg, ms)
    }
    fn sql(&mut self) -> &mut dyn ScriptSqlBridge {
        (**self).sql()
    }
}
