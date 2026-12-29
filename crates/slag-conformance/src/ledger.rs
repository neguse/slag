//! The ledger, which holds the state of every test line for every subject.

use std::collections::BTreeMap;
use std::fmt::Write;

use crate::directive::Kind;
use crate::subject::Side;

/// The states of `docs/conformance.md`.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum State {
    Pass,
    Fail,
    Unsupported,
    KnownDifference,
    OutOfScope,
    Undecided,
    BrokenOracle,
}

impl State {
    pub const ALL: [State; 7] = [
        State::Pass,
        State::Fail,
        State::Unsupported,
        State::KnownDifference,
        State::OutOfScope,
        State::Undecided,
        State::BrokenOracle,
    ];

    pub fn name(self) -> &'static str {
        match self {
            State::Pass => "合格",
            State::Fail => "不合格",
            State::Unsupported => "未対応",
            State::KnownDifference => "既知の差",
            State::OutOfScope => "対象外",
            State::Undecided => "未判定",
            State::BrokenOracle => "判定元の故障",
        }
    }

    pub fn parse(name: &str) -> Option<Self> {
        State::ALL.into_iter().find(|state| state.name() == name)
    }

    pub fn needs_reason(self) -> bool {
        matches!(
            self,
            State::KnownDifference | State::OutOfScope | State::Undecided
        )
    }
}

/// The result of one way to judge a line.
#[derive(Clone, Debug, PartialEq)]
pub struct Cell {
    pub method: String,
    pub state: State,
    /// The id of a reason in the table of reasons.
    pub reason: Option<String>,
}

impl Cell {
    pub fn new(method: &str, state: State, reason: Option<&str>) -> Self {
        Cell {
            method: method.to_string(),
            state,
            reason: reason.map(str::to_string),
        }
    }

    fn print(&self) -> String {
        let reason = self
            .reason
            .as_ref()
            .map_or(String::new(), |reason| format!(":{reason}"));
        format!("{}={}{reason}", self.method, self.state.name())
    }

    fn parse(text: &str) -> Option<Self> {
        let (method, rest) = text.split_once('=')?;
        let (state, reason) = match rest.split_once(':') {
            Some((state, reason)) => (state, Some(reason)),
            None => (rest, None),
        };
        Some(Cell::new(method, State::parse(state)?, reason))
    }
}

/// The path and the index of a line.
pub type Key = (String, usize);

#[derive(Clone, Debug, PartialEq)]
pub struct Row {
    pub kind: Kind,
    pub hash: String,
    pub upstream: Vec<Cell>,
    pub slag: Vec<Cell>,
}

impl Row {
    pub fn cells(&self, side: Side) -> &[Cell] {
        match side {
            Side::Upstream => &self.upstream,
            Side::Slag => &self.slag,
        }
    }

    pub fn cells_mut(&mut self, side: Side) -> &mut Vec<Cell> {
        match side {
            Side::Upstream => &mut self.upstream,
            Side::Slag => &mut self.slag,
        }
    }
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Ledger {
    pub rows: BTreeMap<Key, Row>,
}

const HEADER: &str = "path\tindex\thash\tkind\tupstream\tslag";

impl Ledger {
    /// Whether the ledger accepts that slag answers this line differently from upstream.
    pub fn has_known_difference(&self, key: &Key) -> bool {
        let is_known = |cell: &Cell| cell.state == State::KnownDifference;
        self.rows
            .get(key)
            .is_some_and(|row| row.cells(Side::Slag).iter().any(is_known))
    }

    pub fn print(&self) -> String {
        let mut text = format!("{HEADER}\n");
        for ((path, index), row) in &self.rows {
            let cells =
                |cells: &[Cell]| cells.iter().map(Cell::print).collect::<Vec<_>>().join(" ");
            let (upstream, slag) = (cells(&row.upstream), cells(&row.slag));
            let kind = row.kind.id();
            let _ = writeln!(
                text,
                "{path}\t{index}\t{}\t{kind}\t{upstream}\t{slag}",
                row.hash
            );
        }
        text
    }

    pub fn parse(text: &str) -> Result<Self, String> {
        let mut ledger = Ledger::default();
        let mut lines = text.lines();
        if lines.next() != Some(HEADER) {
            return Err("the ledger does not start with its header".into());
        }
        for (number, line) in (2..).zip(lines) {
            let row =
                Self::parse_row(line).ok_or(format!("ledger line {number}: cannot read it"))?;
            if ledger.rows.insert(row.0, row.1).is_some() {
                return Err(format!(
                    "ledger line {number}: the test line is listed twice"
                ));
            }
        }
        Ok(ledger)
    }

    fn parse_row(line: &str) -> Option<(Key, Row)> {
        let fields: Vec<&str> = line.split('\t').collect();
        let [path, index, hash, kind, upstream, slag] = fields.as_slice() else {
            return None;
        };
        let cells = |text: &str| -> Option<Vec<Cell>> {
            text.split_whitespace().map(Cell::parse).collect()
        };
        let row = Row {
            kind: Kind::parse(kind)?,
            hash: hash.to_string(),
            upstream: cells(upstream)?,
            slag: cells(slag)?,
        };
        Some(((path.to_string(), index.parse().ok()?), row))
    }
}

/// What a run says about one method.
#[derive(Clone, Debug, PartialEq)]
pub enum Verdict {
    /// The state is the same on every machine.
    Decided(State, Option<String>),
    /// This machine lacks a tool, so the run says nothing. The text is the id of the reason.
    Skipped(String),
}

/// The reason of a line that no run has reached yet.
pub const NOT_RUN: &str = "not-run";

/// Merges a verdict into the old cell of the same method.
///
/// A person may have written the old state or its reason, so a run only replaces what it contradicts.
/// Without the tool, a run says nothing about the state, but it can say why a line was never judged.
pub fn merge(old: Option<&Cell>, method: &str, verdict: &Verdict) -> Cell {
    let (state, reason) = match verdict {
        Verdict::Skipped(tool) => {
            let old = old.filter(|old| old.reason.as_deref() != Some(NOT_RUN));
            return old
                .cloned()
                .unwrap_or(Cell::new(method, State::Undecided, Some(tool)));
        }
        Verdict::Decided(state, reason) => (*state, reason.as_deref()),
    };
    let Some(old) = old else {
        return Cell::new(method, state, reason);
    };
    match (old.state, state) {
        (State::KnownDifference, State::Fail | State::Unsupported) => old.clone(),
        (before, now) if before == now => {
            Cell::new(method, state, reason.or(old.reason.as_deref()))
        }
        _ => Cell::new(method, state, reason),
    }
}

/// Whether a result says something that nobody has written down yet.
///
/// A line that passed has to pass, and a new failure needs an explanation, also where no machine has had the tool before.
/// A difference that is gone has to leave the ledger, because nobody would notice there if it came back.
pub fn is_news(old: Option<&Cell>, state: State) -> bool {
    match old.map_or(State::Undecided, |old| old.state) {
        State::Pass => state != State::Pass,
        State::Undecided => matches!(state, State::Fail | State::Unsupported),
        State::KnownDifference => state == State::Pass,
        _ => false,
    }
}

/// Reads the ids of the table of reasons, whose rows look like `| id | text |`.
pub fn reason_ids(table: &str) -> BTreeMap<String, String> {
    let rows = table.lines().filter_map(|line| {
        let mut columns = line.strip_prefix('|')?.split('|').map(str::trim);
        let id = columns.next()?.trim_matches('`');
        let is_id = !id.is_empty() && id.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'-');
        let text = columns.next()?;
        (is_id && !text.starts_with("--")).then(|| (id.to_string(), text.to_string()))
    });
    rows.collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn prints_and_reads_rows() {
        let text = format!(
            "{HEADER}\na/b.slang\t0\tab12\ttext\ttext=合格\ttext=対象外:out-cuda\nc\t1\t0\tdiag\twording=不合格 number=未判定:no-expectation\t\n"
        );
        let ledger = Ledger::parse(&text).unwrap();
        assert_eq!(ledger.rows.len(), 2);
        assert_eq!(ledger.print(), text);
        let twice = text.clone() + text.lines().nth(1).unwrap() + "\n";
        assert!(Ledger::parse(&twice).is_err());
        assert!(Ledger::parse(&text.replace("合格", "ごうかく")).is_err());
    }

    #[test]
    fn knows_the_lines_where_slag_may_differ() {
        let text = format!(
            "{HEADER}\na\t0\t0\ttext\ttext=合格\ttext=既知の差:more-supported\na\t1\t0\ttext\ttext=既知の差:x\ttext=不合格\n"
        );
        let ledger = Ledger::parse(&text).unwrap();
        let is_known = |index| ledger.has_known_difference(&("a".to_string(), index));
        assert_eq!([0, 1, 2].map(is_known), [true, false, false]);
    }

    #[test]
    fn keeps_what_a_person_wrote() {
        let known = Cell::new("text", State::KnownDifference, Some("spelling"));
        let fail = Verdict::Decided(State::Fail, None);
        let pass = Verdict::Decided(State::Pass, None);
        assert_eq!(merge(Some(&known), "text", &fail), known);
        assert_eq!(merge(Some(&known), "text", &pass).state, State::Pass);
        let explained = Cell::new("text", State::Fail, Some("old-binary"));
        assert_eq!(merge(Some(&explained), "text", &fail), explained);
    }

    #[test]
    fn keeps_the_state_when_a_tool_is_missing() {
        let skipped = Verdict::Skipped("tool-dxc".into());
        let pass = Cell::new("text", State::Pass, None);
        assert_eq!(merge(Some(&pass), "text", &skipped), pass);
        let new = merge(None, "text", &skipped);
        assert_eq!(
            (new.state, new.reason.as_deref()),
            (State::Undecided, Some("tool-dxc"))
        );
        let unreached = Cell::new("text", State::Undecided, Some(NOT_RUN));
        assert_eq!(merge(Some(&unreached), "text", &skipped), new);
    }

    #[test]
    fn tells_what_the_ledger_does_not_know() {
        let news = |old, now| {
            let old = Cell::new("text", old, Some("tool-tint"));
            is_news(Some(&old), now)
        };
        assert!(news(State::Pass, State::Fail) && news(State::Pass, State::Undecided));
        assert!(news(State::Undecided, State::Fail) && is_news(None, State::Unsupported));
        assert!(!news(State::Undecided, State::Pass) && !news(State::Pass, State::Pass));
        assert!(!news(State::KnownDifference, State::Fail));
        assert!(news(State::KnownDifference, State::Pass));
    }

    #[test]
    fn reads_the_table_of_reasons() {
        let ids = reason_ids("# x\n| id | 説明 |\n|---|---|\n| `tool-dxc` | DXCが要る。 |\n");
        assert_eq!(ids.get("tool-dxc").map(String::as_str), Some("DXCが要る。"));
        assert!(!ids.contains_key("---"));
    }
}
