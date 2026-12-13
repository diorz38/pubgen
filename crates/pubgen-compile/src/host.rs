//! The host surface the publication compiler runs against.
//!
//! Generation used to live behind `&mut DesignApp`, which tied every compile to a
//! running window. The compiler only ever needs four things from its host:
//!
//! * `run` — execute one registered engine command (the same mutation surface a
//!   panel uses through `DesignApp::run`),
//! * `doc` — read the open document (page count, margins, page labels),
//! * `now_unix` — the current time, fixed by tests so PDF timestamps stay
//!   reproducible, and
//! * `session_mut` — the engine session, for the work that is not a command: the
//!   chart emitter mutates stories directly.
//!
//! Anything UI-only (dialogs, previews, repaint) stays in `ui-egui`; the compiler
//! itself never touches a window.

use designcraft_engine::{DocState, Session};
use serde_json::Value;

/// What the compiler needs from whoever hosts the engine session.
pub trait CompileHost {
    /// Execute a registered command by id, returning its JSON result.
    ///
    /// This is the single mutation surface: every layout change goes through a
    /// registered command, exactly like `DesignApp::run` in the GUI.
    fn run(&mut self, id: &str, params: Value) -> Result<Value, String>;

    /// The open document, if any, for page counts, margins and section state.
    fn doc(&self) -> Option<&DocState>;

    /// Unix seconds for timestamps. Hosts that must produce reproducible files
    /// return a fixed value; the desktop host returns the real clock.
    fn now_unix(&self) -> i64;

    /// The engine session behind this host, when it keeps one.
    ///
    /// The chart emitter is not an engine command: it creates stories directly, so a
    /// chart card needs the session itself. The provided `None` keeps existing hosts
    /// compiling; such a host reports the chart card instead of drawing it.
    fn session_mut(&mut self) -> Option<&mut Session> {
        None
    }
}

/// A headless host: a bare engine `Session` with no window behind it.
pub struct HeadlessHost {
    session: Session,
    /// When set, `now_unix` returns this instead of the wall clock. Tests set it
    /// so byte-identical builds can be compared.
    fixed_now: Option<i64>,
}

impl HeadlessHost {
    /// A host over a fresh, empty engine session.
    pub fn new() -> Self {
        Self { session: Session::new(), fixed_now: None }
    }

    /// Pin the clock. Used by reproducible builds and tests.
    pub fn with_fixed_now(mut self, now_unix: i64) -> Self {
        self.fixed_now = Some(now_unix);
        self
    }

    /// The wrapped session, for callers that need engine access beyond the trait
    /// (for example `Session::edit` in generation helpers).
    pub fn session(&self) -> &Session {
        &self.session
    }

    /// Mutable access to the wrapped session.
    pub fn session_mut(&mut self) -> &mut Session {
        &mut self.session
    }
}

impl Default for HeadlessHost {
    fn default() -> Self {
        Self::new()
    }
}

impl CompileHost for HeadlessHost {
    fn run(&mut self, id: &str, params: Value) -> Result<Value, String> {
        self.session.execute(id, &params).map_err(|e| e.to_string())
    }

    fn doc(&self) -> Option<&DocState> {
        self.session.active()
    }

    fn session_mut(&mut self) -> Option<&mut Session> {
        Some(&mut self.session)
    }

    fn now_unix(&self) -> i64 {
        if let Some(now) = self.fixed_now {
            return now;
        }
        std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_secs() as i64).unwrap_or(0)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn fixed_now_is_returned_verbatim() {
        let host = HeadlessHost::new().with_fixed_now(1_700_000_000);
        assert_eq!(host.now_unix(), 1_700_000_000);
    }

    #[test]
    fn fresh_host_has_no_document() {
        let host = HeadlessHost::new();
        assert!(host.doc().is_none());
    }
}
