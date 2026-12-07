//! The trace (#248): a bounded, readable history of why the game's rules did or did not run,
//! for the editor's debugger and `farm-player --headless --trace`.
//!
//! An entry answers one question a creator asks without reading code: why an event did not
//! fire (the first thing that stopped it, and each condition with what the game held), what
//! changed a flag or a variable, why a recipe was not made, why a machine waits, and what a
//! decision hook decided.
//!
//! The trace lives in the [`EngineContext`], not in the state: it is never saved or hashed, it
//! draws no random numbers, and conditions are pure, so a game traces to the same state hashes
//! as it runs without. It is off unless a host turns it on ([`EngineContext::set_tracing`]).

use crate::engine_types::EngineContext;
use crate::schema::GameState;
use serde::Serialize;
use std::collections::VecDeque;

/// What an entry is about.
pub mod kinds {
    /// An event whose trigger happened: fired, or what stopped it.
    pub const EVENT: &str = "event";
    /// A creator action: ran, or the condition that stopped it.
    pub const ACTION: &str = "action";
    /// A flag or a variable changed.
    pub const VARIABLE: &str = "variable";
    /// A recipe the player could not make or load.
    pub const RECIPE: &str = "recipe";
    /// A machine that waits with a finished job.
    pub const MACHINE: &str = "machine";
    /// A decision hook was asked.
    pub const DECISION: &str = "decision";
    /// Every kind.
    pub const ALL: [&str; 6] = [EVENT, ACTION, VARIABLE, RECIPE, MACHINE, DECISION];
}

/// How many entries a trace keeps unless told otherwise.
pub const DEFAULT_CAPACITY: usize = 500;

/// One line under an entry: a condition and what the game held, a plugin's answer, a note.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct TraceDetail {
    /// `true`: it held; `false`: it stopped the rule; absent: a note.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub ok: Option<bool>,
    pub text: String,
}

impl TraceDetail {
    /// A line that held.
    pub fn passed(text: impl Into<String>) -> Self {
        Self { ok: Some(true), text: text.into() }
    }

    /// A line that stopped the rule.
    pub fn failed(text: impl Into<String>) -> Self {
        Self { ok: Some(false), text: text.into() }
    }

    /// A line that is neither.
    pub fn note(text: impl Into<String>) -> Self {
        Self { ok: None, text: text.into() }
    }

    /// A line for a check that came out `ok`.
    pub fn check(ok: bool, text: impl Into<String>) -> Self {
        Self { ok: Some(ok), text: text.into() }
    }
}

/// One thing the trace explains.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct TraceEntry {
    /// Counts up from 1 over the session; a repeated entry keeps its first number.
    pub seq: u64,
    /// The game day and minute of the day it (last) happened at.
    pub day: u32,
    pub minute: u32,
    /// One of [`kinds`].
    pub kind: String,
    /// What it is about: an event, action, recipe or machine type id, a flag or variable name,
    /// a decision.
    pub subject: String,
    /// `fired`, `skipped`, `ran`, `changed`, `blocked`, `waiting`, `decided`, `default`.
    pub result: String,
    /// The answer in a sentence.
    pub summary: String,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub details: Vec<TraceDetail>,
    /// What set it off: `event <id>`, `action <id>`, `script <id>`, … Absent: the game itself.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub cause: Option<String>,
    /// How many times in a row it happened this way.
    pub count: u32,
}

/// The recorder.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Trace {
    capacity: usize,
    entries: VecDeque<TraceEntry>,
    next_seq: u64,
    causes: Vec<String>,
}

impl Default for Trace {
    fn default() -> Self {
        Self::with_capacity(DEFAULT_CAPACITY)
    }
}

impl Trace {
    /// A trace that keeps the last `capacity` entries (at least one).
    pub fn with_capacity(capacity: usize) -> Self {
        Self { capacity: capacity.max(1), entries: VecDeque::new(), next_seq: 1, causes: Vec::new() }
    }

    /// The entries, oldest first.
    pub fn entries(&self) -> impl ExactSizeIterator<Item = &TraceEntry> {
        self.entries.iter()
    }

    /// Forget every entry (the numbering goes on).
    pub fn clear(&mut self) {
        self.entries.clear();
    }

    /// What is setting things off now.
    pub fn cause(&self) -> Option<&str> {
        self.causes.last().map(String::as_str)
    }

    fn push(&mut self, mut entry: TraceEntry) {
        if let Some(last) = self.entries.back_mut() {
            if last.kind == entry.kind
                && last.subject == entry.subject
                && last.result == entry.result
                && last.summary == entry.summary
                && last.details == entry.details
                && last.cause == entry.cause
            {
                last.count = last.count.saturating_add(1);
                last.day = entry.day;
                last.minute = entry.minute;
                return;
            }
        }
        entry.seq = self.next_seq;
        self.next_seq += 1;
        if self.entries.len() == self.capacity {
            self.entries.pop_front();
        }
        self.entries.push_back(entry);
    }
}

/// Keeps a cause on the trace while it lives ([`EngineContext::trace_cause`]).
#[derive(Debug)]
pub struct CauseGuard<'a> {
    ctx: &'a EngineContext,
    active: bool,
}

impl Drop for CauseGuard<'_> {
    fn drop(&mut self) {
        if self.active {
            if let Some(trace) = &self.ctx.trace {
                trace.borrow_mut().causes.pop();
            }
        }
    }
}

impl EngineContext {
    /// Turn the trace on (keeping what it holds) or off (dropping it).
    pub fn set_tracing(&mut self, on: bool) {
        match (on, self.trace.is_some()) {
            (true, false) => self.trace = Some(std::cell::RefCell::new(Trace::default())),
            (false, true) => self.trace = None,
            _ => {}
        }
    }

    /// Whether the trace is on. Callers check it before they work out what to record.
    pub fn tracing(&self) -> bool {
        self.trace.is_some()
    }

    /// The trace's entries, oldest first (empty when it is off).
    pub fn trace_entries(&self) -> Vec<TraceEntry> {
        self.trace.as_ref().map_or_else(Vec::new, |trace| trace.borrow().entries.iter().cloned().collect())
    }

    /// Forget the trace's entries.
    pub fn clear_trace(&self) {
        if let Some(trace) = &self.trace {
            trace.borrow_mut().clear();
        }
    }

    /// Record an entry at the state's day and time. Does nothing with the trace off.
    pub fn trace(
        &self,
        state: &GameState,
        kind: &str,
        subject: &str,
        result: &str,
        summary: String,
        details: Vec<TraceDetail>,
    ) {
        let at = (state.clock.day, crate::units::whole_minute(state.clock.time_minutes));
        self.trace_at(at, kind, subject, result, summary, details);
    }

    /// [`Self::trace`] at a `(day, minute)` read earlier, for code that holds the state mutably.
    pub fn trace_at(
        &self,
        (day, minute): (u32, u32),
        kind: &str,
        subject: &str,
        result: &str,
        summary: String,
        details: Vec<TraceDetail>,
    ) {
        let Some(trace) = &self.trace else { return };
        let mut trace = trace.borrow_mut();
        let cause = trace.cause().map(str::to_owned);
        trace.push(TraceEntry {
            seq: 0,
            day,
            minute,
            kind: kind.to_owned(),
            subject: subject.to_owned(),
            result: result.to_owned(),
            summary,
            details,
            cause,
            count: 1,
        });
    }

    /// Name what sets off the entries recorded while the guard lives.
    pub fn trace_cause(&self, cause: impl FnOnce() -> String) -> CauseGuard<'_> {
        match &self.trace {
            Some(trace) => {
                trace.borrow_mut().causes.push(cause());
                CauseGuard { ctx: self, active: true }
            }
            None => CauseGuard { ctx: self, active: false },
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn entry(subject: &str) -> TraceEntry {
        TraceEntry {
            seq: 0,
            day: 1,
            minute: 360,
            kind: kinds::EVENT.to_owned(),
            subject: subject.to_owned(),
            result: "skipped".to_owned(),
            summary: "no".to_owned(),
            details: vec![TraceDetail::failed("flag met is not set")],
            cause: None,
            count: 1,
        }
    }

    #[test]
    fn a_repeated_entry_counts_up_and_keeps_its_number() {
        let mut trace = Trace::with_capacity(3);
        trace.push(entry("a"));
        trace.push(TraceEntry { minute: 370, ..entry("a") });
        trace.push(entry("b"));
        let entries: Vec<_> = trace.entries().collect();
        assert_eq!(entries.len(), 2);
        assert_eq!((entries[0].seq, entries[0].count, entries[0].minute), (1, 2, 370));
        assert_eq!(entries[1].seq, 2);
    }

    #[test]
    fn the_oldest_entries_fall_off() {
        let mut trace = Trace::with_capacity(2);
        for subject in ["a", "b", "c"] {
            trace.push(entry(subject));
        }
        let subjects: Vec<_> = trace.entries().map(|entry| entry.subject.as_str()).collect();
        assert_eq!(subjects, ["b", "c"]);
        assert_eq!(serde_json::to_value(trace.entries().next().unwrap()).unwrap()["details"][0]["ok"], false);
    }
}
