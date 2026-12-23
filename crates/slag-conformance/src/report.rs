//! Prints results for people.

use std::collections::BTreeMap;
use std::fmt::Write;
use std::path::Path;

use crate::directive::Kind;
use crate::ledger::{Ledger, State, Verdict};
use crate::runner::Outcome;
use crate::subject::Side;
use crate::work::Test;

/// Prints a test line the way its file writes it.
pub fn describe(test: &Test) -> String {
    let directive = &test.directive;
    let options: Vec<String> = directive
        .options
        .iter()
        .map(|(key, value)| match value.is_empty() {
            true => key.clone(),
            false => format!("{key}={value}"),
        })
        .collect();
    let (index, kind, command) = (directive.index, test.kind.id(), &directive.command);
    let args = directive.args.join(" ");
    format!(
        "{}:{}\t{index}\t{kind}\t{command}({}):{args}",
        test.path,
        directive.line,
        options.join(",")
    )
}

/// Explains one verdict. A line that passes is silent, unless the reader asked for everything.
pub fn outcome(test: &Test, outcome: &Outcome, root: &Path, is_verbose: bool) -> String {
    let (label, reason) = match &outcome.verdict {
        Verdict::Decided(state, reason) => (state.name(), reason.clone()),
        Verdict::Skipped(tool) => ("skipped", Some(tool.clone())),
    };
    let needs_text = match &outcome.verdict {
        Verdict::Decided(state, _) => {
            matches!(
                state,
                State::Fail | State::BrokenOracle | State::Unsupported
            )
        }
        Verdict::Skipped(reason) => reason == "runner-error",
    };
    if !needs_text && !is_verbose {
        return String::new();
    }
    let reason = reason.map_or(String::new(), |reason| format!(" ({reason})"));
    let mut text = format!("{label}{reason} {} {}\n", outcome.method, describe(test));
    if !outcome.commands.is_empty() {
        let _ = writeln!(text, "  $ cd {}", root.display());
    }
    for command in &outcome.commands {
        let _ = writeln!(text, "  $ {command}");
    }
    for line in outcome.detail.lines() {
        let _ = writeln!(text, "  {line}");
    }
    if is_verbose {
        for (title, body) in [("expected", &outcome.expected), ("actual", &outcome.actual)] {
            let _ = writeln!(text, "--- {title}\n{}", body.trim_end());
        }
        text += "---\n";
    }
    text + "\n"
}

/// Counts the verdicts of a run.
#[derive(Default)]
pub struct Tally {
    states: BTreeMap<State, usize>,
    skipped: BTreeMap<String, usize>,
}

impl Tally {
    pub fn add(&mut self, outcome: &Outcome) {
        match &outcome.verdict {
            Verdict::Decided(state, _) => *self.states.entry(*state).or_default() += 1,
            Verdict::Skipped(tool) => *self.skipped.entry(tool.clone()).or_default() += 1,
        }
    }

    pub fn failures(&self) -> usize {
        let count = |state: State| self.states.get(&state).copied().unwrap_or(0);
        count(State::Fail) + count(State::Unsupported) + count(State::BrokenOracle)
    }

    pub fn print(&self) -> String {
        let states = self
            .states
            .iter()
            .map(|(state, count)| format!("{} {count}", state.name()));
        let mut parts: Vec<String> = states.collect();
        let total: usize = self.skipped.values().sum();
        if total > 0 {
            let tools: Vec<String> = self
                .skipped
                .iter()
                .map(|(tool, count)| format!("{tool} {count}"))
                .collect();
            parts.push(format!("skipped {total} ({})", tools.join(", ")));
        }
        parts.join(", ") + "\n"
    }
}

/// Counts the states of the ledger, by kind and method.
pub fn summary(ledger: &Ledger) -> String {
    let mut text = String::new();
    for (side, name) in [(Side::Upstream, "upstream"), (Side::Slag, "slag")] {
        let mut counts: BTreeMap<(Kind, &str), BTreeMap<State, usize>> = BTreeMap::new();
        for row in ledger.rows.values() {
            for cell in row.cells(side) {
                let states = counts.entry((row.kind, &cell.method)).or_default();
                *states.entry(cell.state).or_default() += 1;
            }
        }
        let names: Vec<&str> = State::ALL.iter().map(|state| state.name()).collect();
        let _ = writeln!(text, "| {name} | 判定 | {} | 合計 |", names.join(" | "));
        let _ = writeln!(text, "|---|---|{}", "---:|".repeat(names.len() + 1));
        for ((kind, method), states) in counts {
            let _ = write!(text, "| {} | {method} |", kind.id());
            for state in State::ALL {
                let _ = write!(text, " {} |", states.get(&state).copied().unwrap_or(0));
            }
            let _ = writeln!(text, " {} |", states.values().sum::<usize>());
        }
        text += "\n";
    }
    let _ = writeln!(text, "{} rows", ledger.rows.len());
    text
}

/// Finds rows that do not match the pinned revision, and states without a reason.
pub fn structure(
    ledger: &Ledger,
    tests: &[Test],
    reasons: &BTreeMap<String, String>,
) -> Vec<String> {
    let mut problems = Vec::new();
    let mut unseen = ledger.rows.clone();
    for test in tests {
        let index = test.directive.index;
        let place = format!("{} {index}", test.path);
        match unseen.remove(&(test.path.clone(), index)) {
            None => problems.push(format!("{place}: the ledger has no row")),
            Some(row) if row.hash != test.hash => {
                problems.push(format!(
                    "{place}: the test changed, so its states are out of date"
                ));
            }
            Some(row) if row.kind != test.kind => {
                problems.push(format!("{place}: the kind should be `{}`", test.kind.id()));
            }
            Some(_) => {}
        }
    }
    problems.extend(
        unseen
            .keys()
            .map(|(path, index)| format!("{path} {index}: the pinned revision has no such line")),
    );
    for ((path, index), row) in &ledger.rows {
        for side in [Side::Upstream, Side::Slag] {
            if row.cells(side).is_empty() {
                problems.push(format!("{path} {index}: a subject has no state"));
            }
            for cell in row.cells(side) {
                let (method, state) = (&cell.method, cell.state.name());
                match &cell.reason {
                    None if cell.state.needs_reason() => {
                        problems.push(format!("{path} {index} {method}: {state} needs a reason"));
                    }
                    Some(reason) if !reasons.contains_key(reason) => {
                        problems.push(format!(
                            "{path} {index} {method}: the reason `{reason}` is not in the table"
                        ));
                    }
                    _ => {}
                }
            }
        }
    }
    problems
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::directive;
    use crate::ledger::{Cell, Row};

    fn test() -> Test {
        let directive = directive::parse("a.slang", "//TEST:SIMPLE(diag=C,x):-v")
            .unwrap()
            .remove(0);
        Test {
            kind: Kind::Diag,
            path: "a.slang".into(),
            directive,
            hash: "1".into(),
        }
    }

    fn ledger(cell: Cell, hash: &str) -> Ledger {
        let row = Row {
            kind: Kind::Diag,
            hash: hash.into(),
            upstream: vec![cell.clone()],
            slag: vec![cell],
        };
        Ledger {
            rows: [(("a.slang".to_string(), 0), row)].into(),
        }
    }

    #[test]
    fn describes_a_line() {
        assert_eq!(describe(&test()), "a.slang:1\t0\tdiag\tSIMPLE(diag=C,x):-v");
    }

    #[test]
    fn finds_gaps_in_the_ledger() {
        let reasons = [("no-slagc".to_string(), String::new())].into();
        let problems =
            |cell: Cell, hash: &str| structure(&ledger(cell, hash), &[test()], &reasons).len();
        assert_eq!(problems(Cell::new("number", State::Pass, None), "1"), 0);
        assert_eq!(problems(Cell::new("number", State::Pass, None), "2"), 1);
        assert_eq!(
            problems(Cell::new("number", State::Undecided, None), "1"),
            2
        );
        assert_eq!(
            problems(Cell::new("number", State::Undecided, Some("other")), "1"),
            2
        );
        assert_eq!(
            problems(Cell::new("number", State::Undecided, Some("no-slagc")), "1"),
            0
        );
        assert_eq!(structure(&Ledger::default(), &[test()], &reasons).len(), 1);
        let extra = ledger(Cell::new("number", State::Pass, None), "1");
        assert_eq!(structure(&extra, &[], &reasons).len(), 1);
    }

    #[test]
    fn counts_states() {
        let text = summary(&ledger(Cell::new("number", State::Pass, None), "1"));
        assert!(
            text.contains("| diag | number | 1 | 0 | 0 | 0 | 0 | 0 | 0 | 1 |"),
            "{text}"
        );
    }
}
