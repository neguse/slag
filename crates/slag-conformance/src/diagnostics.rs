//! Judges diagnostics.
//!
//! Upstream pins the wording of its diagnostics in annotations such as `//CHECK:  ^^^ undefined identifier`.
//! slag writes its own wording, so each annotation is translated once into the number, the severity, and the position of the upstream row that it consumed.
//! [`check_wording`] is the original rule, and [`check_numbers`] is the rule for the translation.

/// A span inside one line, or across lines when `end.0` is greater than `start.0`.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct Position {
    /// `None` is the test file itself.
    pub file: Option<String>,
    pub start: (u32, u32),
    pub end: (u32, u32),
}

impl Position {
    /// Whether a diagnostic at `found` is where upstream has this position.
    ///
    /// Upstream prints a position without an extent when it could not find out where the token ends, which says nothing about the end.
    fn covers(&self, found: &Position) -> bool {
        let has_extent = self.end != self.start;
        self.file == found.file
            && self.start == found.start
            && (!has_extent || self.end == found.end)
    }
}

/// One row of `-enable-machine-readable-diagnostics`.
#[derive(Clone, Debug, PartialEq)]
pub struct Row {
    pub code: String,
    pub severity: String,
    pub file: String,
    pub start: (u32, u32),
    pub end: (u32, u32),
    pub message: String,
}

impl Row {
    fn describe(&self) -> String {
        let (line, column) = self.start;
        let place = format!(
            "{}:{line}:{column}-{}:{}",
            self.file, self.end.0, self.end.1
        );
        format!(
            "{} {} at {place}: {}",
            self.severity, self.code, self.message
        )
    }

    /// Returns true for a row that starts a diagnostic, not for a label, a note, or some advice of one.
    fn is_primary(&self) -> bool {
        !matches!(
            self.severity.as_str(),
            "span" | "note" | "note-span" | "help"
        )
    }
}

/// Reads the tab-separated rows and skips all other text.
pub fn parse_rows(text: &str) -> Vec<Row> {
    let mut rows: Vec<Row> = Vec::new();
    for line in text.split('\n') {
        let fields: Vec<&str> = line.trim_end_matches('\r').splitn(8, '\t').collect();
        let [code, severity, file, numbers @ .., message] = fields.as_slice() else {
            continue;
        };
        if numbers.len() != 4 || !code.starts_with(['E', 'S']) {
            continue;
        }
        let number = |at: usize| numbers[at].parse().unwrap_or(0);
        rows.push(Row {
            code: code.to_string(),
            severity: severity.to_string(),
            file: file.to_string(),
            start: (number(0), number(1)),
            end: (number(2), number(3)),
            message: message.to_string(),
        });
    }
    rows
}

/// Returns the line that the first diagnostic points at, in either form of the diagnostics.
pub fn first_line(text: &str) -> Option<u32> {
    if let Some(row) = parse_rows(text).first() {
        return Some(row.start.0);
    }
    // The form for people has the place on the second line, as in ` --> a.slang:12:3`.
    if let Some((_, place)) = text.split_once("--> ") {
        let mut numbers = place.lines().next()?.rsplit(':').skip(1);
        return numbers.next()?.trim().parse().ok();
    }
    // A compiler behind upstream has its own form, as in `glslang: a.slang(40): error : ...`.
    text.lines().find_map(|line| {
        let (place, _) = line.split_once("): ")?;
        place.rsplit_once('(')?.1.parse().ok()
    })
}

/// Drops the rows that the upstream harness does not see: rows without text, and labels that repeat their diagnostic.
pub fn upstream_rows(text: &str) -> Vec<Row> {
    let mut rows: Vec<Row> = Vec::new();
    for row in parse_rows(text) {
        let repeats = |old: &Row| {
            old.is_primary()
                && Row {
                    severity: row.severity.clone(),
                    ..old.clone()
                } == row
        };
        let hidden = row.message.is_empty() || (row.severity == "span" && rows.iter().any(repeats));
        if !hidden {
            rows.push(row);
        }
    }
    rows
}

/// An expectation that a test file writes in a comment.
#[derive(Clone, Debug, PartialEq)]
pub struct Annotation {
    /// The 1-based line of the comment.
    pub line: u32,
    /// The source line and the columns that the carets point at.
    pub carets: Option<(u32, u32, u32)>,
    pub text: String,
}

/// Returns true if the line starts with `marker`, a name, and a colon, like `//CHECK:`.
fn starts_annotation(line: &str, marker: &str) -> bool {
    let name = line
        .strip_prefix(marker)
        .and_then(|rest| rest.split_once(':'));
    name.is_some_and(|(name, _)| {
        !name.is_empty()
            && name
                .bytes()
                .all(|b| b.is_ascii_alphanumeric() || b == b'_' || b == b'-')
    })
}

/// Reads the annotations with `prefix`, as upstream's `parseAnnotations` does.
pub fn parse_annotations(source: &str, prefix: &str) -> Vec<Annotation> {
    enum State {
        Source,
        /// Inside `/*PREFIX:`, whose annotations point at this source line.
        Block(u32),
        /// Inside the block of another prefix.
        OtherBlock,
    }
    let line_marker = format!("//{prefix}:");
    let block_marker = format!("/*{prefix}:");
    let mut annotations = Vec::new();
    let mut state = State::Source;
    let mut source_line = 0;
    for (number, line) in (1..).zip(source.split('\n')) {
        let line = line.trim_end_matches('\r');
        let trimmed = line.trim();
        let (target, content) = match state {
            State::OtherBlock | State::Block(_) if trimmed.starts_with("*/") => {
                state = State::Source;
                continue;
            }
            State::OtherBlock => continue,
            State::Block(target) => (target, trimmed),
            State::Source if trimmed.starts_with(&block_marker) => {
                state = State::Block(source_line);
                continue;
            }
            State::Source if starts_annotation(trimmed, "/*") => {
                if !trimmed.contains("*/") {
                    state = State::OtherBlock;
                }
                continue;
            }
            State::Source => match trimmed.strip_prefix(&line_marker) {
                Some(content) => (source_line, content),
                None => {
                    if !trimmed.is_empty() && !starts_annotation(trimmed, "//") {
                        source_line = number;
                    }
                    continue;
                }
            },
        };
        let caret_text = content.find('^').map(|at| &content[at..]);
        let text = caret_text
            .map_or(content, |text| text.trim_start_matches('^'))
            .trim();
        if text.is_empty() {
            continue;
        }
        let carets = line.find('^').filter(|_| caret_text.is_some()).map(|at| {
            let width = line[at..].bytes().take_while(|&b| b == b'^').count() as u32;
            let column = at as u32 + 1;
            (target, column, column + width)
        });
        annotations.push(Annotation {
            line: number,
            carets,
            text: text.to_string(),
        });
    }
    annotations
}

/// Judges with the upstream rule and returns the index of the row that each annotation consumed.
pub fn check_wording(
    annotations: &[Annotation],
    rows: &[Row],
    exhaustive: bool,
) -> Result<Vec<usize>, String> {
    let mut used = vec![false; rows.len()];
    let mut consumed = Vec::new();
    let mut problems = String::new();
    for annotation in annotations {
        let found = rows.iter().enumerate().position(|(index, row)| {
            !used[index] && points_at(annotation, row) && says(&annotation.text, row)
        });
        match found {
            Some(index) => {
                used[index] = true;
                consumed.push(index);
            }
            None => {
                let place = annotation
                    .carets
                    .map_or(String::new(), |(line, start, end)| {
                        format!(" at {line}:{start}-{line}:{end}")
                    });
                problems += &format!(
                    "line {}: missing{place}: {}\n",
                    annotation.line, annotation.text
                );
            }
        }
    }
    let left: Vec<&Row> = rows
        .iter()
        .zip(&used)
        .filter(|(_, used)| !**used)
        .map(|(row, _)| row)
        .collect();
    if exhaustive || !problems.is_empty() {
        for row in &left {
            problems += &format!("not annotated: {}\n", row.describe());
        }
    } else if left.is_empty() && !rows.is_empty() {
        problems += "every row is annotated, so `non-exhaustive` is not needed\n";
    }
    if problems.is_empty() {
        Ok(consumed)
    } else {
        Err(problems)
    }
}

fn points_at(annotation: &Annotation, row: &Row) -> bool {
    let Some((line, start, end)) = annotation.carets else {
        return true;
    };
    // A single caret also marks a diagnostic that points between two characters.
    let is_point = row.start.1 == row.end.1 && end == start + 1;
    row.start == (line, start) && (row.end.1 == end || is_point)
}

fn says(text: &str, row: &Row) -> bool {
    row.message.contains(text)
        || row.severity.contains(text)
        || row.code.contains(text)
        || format!("{} {}", row.severity, row.code).contains(text)
}

/// What an annotation asks for, without its wording.
#[derive(Clone, Debug, PartialEq)]
pub struct Expectation {
    pub severity: String,
    /// `None` for a note that upstream prints without a number.
    pub code: Option<String>,
    /// `None` where upstream gives no position in the user's source.
    pub position: Option<Position>,
}

impl Expectation {
    /// Translates the row that an annotation consumed.
    ///
    /// `text_of` returns the text of the files of the test, and nothing for the core library and for text that upstream generates.
    pub fn new(row: &Row, test: &str, text_of: impl Fn(&str) -> Option<String>) -> Self {
        let text = text_of(&row.file);
        let has_position = row.start.0 > 0 && (row.file == test || text.is_some());
        let position = has_position.then(|| {
            let mut position = Position::of(row, test);
            // Upstream counts the characters before a token, and then looks for its end behind that number of bytes.
            if text.is_some_and(|text| !is_ascii_until(&text, row.end)) {
                position.end = position.start;
            }
            position
        });
        Expectation {
            severity: row.severity.clone(),
            code: (row.code != "E").then(|| row.code.clone()),
            position,
        }
    }

    pub fn describe(&self) -> String {
        let code = self.code.as_deref().unwrap_or("-");
        let place = self
            .position
            .as_ref()
            .map_or("-".to_string(), Position::print);
        format!("{}\t{code}\t{place}", self.severity)
    }

    /// Reads the form that [`Expectation::describe`] writes.
    pub fn parse(text: &str) -> Option<Self> {
        let mut fields = text.split('\t');
        let (severity, code, place) = (fields.next()?, fields.next()?, fields.next()?);
        Some(Expectation {
            severity: severity.to_string(),
            code: (code != "-").then(|| code.to_string()),
            position: match place {
                "-" => None,
                _ => Some(Position::parse(place)?),
            },
        })
    }
}

/// Whether a line has only characters of one byte before a column.
fn is_ascii_until(text: &str, (line, column): (u32, u32)) -> bool {
    let line = text.lines().nth(line.saturating_sub(1) as usize);
    let mut before = line.unwrap_or_default().chars().take(column as usize);
    before.all(|c| c.is_ascii())
}

impl Position {
    fn of(row: &Row, test: &str) -> Self {
        Position {
            file: (row.file != test).then(|| row.file.clone()),
            start: row.start,
            end: row.end,
        }
    }

    fn print(&self) -> String {
        let file = self
            .file
            .as_ref()
            .map_or(String::new(), |file| format!("{file}:"));
        format!(
            "{file}{}:{}-{}:{}",
            self.start.0, self.start.1, self.end.0, self.end.1
        )
    }

    fn parse(text: &str) -> Option<Self> {
        let point = |text: &str| {
            let (line, column) = text.split_once(':')?;
            Some((line.parse().ok()?, column.parse().ok()?))
        };
        let (left, end) = text.rsplit_once('-')?;
        let split = left.match_indices(':').rev().nth(1).map(|(at, _)| at);
        let (file, start) = match split {
            Some(at) => (Some(left[..at].to_string()), &left[at + 1..]),
            None => (None, left),
        };
        Some(Position {
            file,
            start: point(start)?,
            end: point(end)?,
        })
    }
}

/// A diagnostic with every position that it mentions.
struct Diagnostic<'a> {
    row: &'a Row,
    positions: Vec<Position>,
}

/// Judges by number, severity, and position.
///
/// A diagnostic fits an expectation when the expected position is among its positions, because slag may choose another main position.
/// Extra labels and notes are fine, but an extra error or warning is not, unless the test is not exhaustive.
pub fn check_numbers(
    expected: &[Expectation],
    rows: &[Row],
    test: &str,
    exhaustive: bool,
) -> Result<(), String> {
    let mut diagnostics: Vec<Diagnostic> = Vec::new();
    let mut notes: Vec<Diagnostic> = Vec::new();
    for row in rows {
        let position = Position::of(row, test);
        if row.is_primary() {
            diagnostics.push(Diagnostic {
                row,
                positions: vec![position],
            });
            continue;
        }
        if row.severity == "note" {
            notes.push(Diagnostic {
                row,
                positions: vec![position.clone()],
            });
        } else if let Some(note) = notes.last_mut().filter(|_| row.code == "E") {
            note.positions.push(position.clone());
        }
        if let Some(owner) = diagnostics.last_mut() {
            owner.positions.push(position);
        }
    }
    let mut problems = String::new();
    let is_label = |e: &&Expectation| matches!(e.severity.as_str(), "span" | "note-span");
    let is_note = |e: &&Expectation| e.severity == "note";
    // A label belongs to a diagnostic that another expectation may already hold, so it consumes nothing.
    for label in expected.iter().filter(is_label) {
        if !diagnostics
            .iter()
            .any(|diagnostic| fits(label, diagnostic, true))
        {
            problems += &missing(label, &diagnostics);
        }
    }
    let wanted: Vec<&Expectation> = expected.iter().filter(is_note).collect();
    let (unmatched, _) = pair(&wanted, &notes);
    for &index in &unmatched {
        problems += &missing(wanted[index], &notes);
    }
    let wanted: Vec<&Expectation> = expected
        .iter()
        .filter(|e| !is_label(e) && !is_note(e))
        .collect();
    let (unmatched, extra) = pair(&wanted, &diagnostics);
    for &index in &unmatched {
        problems += &missing(wanted[index], &diagnostics);
    }
    if exhaustive {
        for index in extra {
            problems += &format!("unexpected: {}\n", diagnostics[index].row.describe());
        }
    }
    if problems.is_empty() {
        Ok(())
    } else {
        Err(problems)
    }
}

/// Upstream calls an error fatal when it stops there at once. Where a compiler stops is its own affair.
fn without_fatal(severity: &str) -> &str {
    severity.strip_prefix("fatal ").unwrap_or(severity)
}

fn fits(wanted: &Expectation, found: &Diagnostic, any_severity: bool) -> bool {
    (any_severity || without_fatal(&wanted.severity) == without_fatal(&found.row.severity))
        && wanted
            .code
            .as_ref()
            .is_none_or(|code| *code == found.row.code)
        && wanted
            .position
            .as_ref()
            .is_none_or(|position| found.positions.iter().any(|p| position.covers(p)))
}

/// Gives each expectation its own diagnostic, and returns the expectations and the diagnostics that stay alone.
///
/// A diagnostic with several positions can fit several expectations, so a greedy choice could take it from the only one that needs it.
fn pair(wanted: &[&Expectation], found: &[Diagnostic]) -> (Vec<usize>, Vec<usize>) {
    fn claim(
        index: usize,
        wanted: &[&Expectation],
        found: &[Diagnostic],
        owners: &mut [Option<usize>],
        tried: &mut [bool],
    ) -> bool {
        for candidate in 0..found.len() {
            if tried[candidate] || !fits(wanted[index], &found[candidate], false) {
                continue;
            }
            tried[candidate] = true;
            let is_free = match owners[candidate] {
                None => true,
                Some(owner) => claim(owner, wanted, found, owners, tried),
            };
            if is_free {
                owners[candidate] = Some(index);
                return true;
            }
        }
        false
    }
    let mut owners = vec![None; found.len()];
    let unmatched = (0..wanted.len())
        .filter(|&index| {
            !claim(
                index,
                wanted,
                found,
                &mut owners,
                &mut vec![false; found.len()],
            )
        })
        .collect();
    let extra = (0..found.len())
        .filter(|&index| owners[index].is_none())
        .collect();
    (unmatched, extra)
}

fn missing(wanted: &Expectation, found: &[Diagnostic]) -> String {
    let mut text = format!("missing: {}\n", wanted.describe().replace('\t', " "));
    let same_code = |d: &&Diagnostic| wanted.code.as_ref().is_some_and(|code| *code == d.row.code);
    for diagnostic in found.iter().filter(same_code) {
        let places: Vec<String> = diagnostic.positions.iter().map(Position::print).collect();
        text += &format!(
            "  same number: {} at {}\n",
            diagnostic.row.severity,
            places.join(", ")
        );
    }
    text
}

#[cfg(test)]
mod tests {
    use super::*;

    const SOURCE: &str = "\
int f() { return x; }
//CHECK:         ^ undefined
//CHECK: E30015

/*OTHER:
  ^ ignored
*/
y;
/*CHECK:
^ span E1
*/
";

    fn row(code: &str, severity: &str, line: u32, start: u32, end: u32, message: &str) -> String {
        format!("{code}\t{severity}\tt.slang\t{line}\t{start}\t{line}\t{end}\t{message}\n")
    }

    #[test]
    fn finds_the_line_of_the_first_diagnostic() {
        let row = "E30015\terror\ta.slang\t7\t1\t7\t2\tundefined\n";
        assert_eq!(first_line(row), Some(7));
        let text = "error[E30015]: undefined\n  --> a.slang:12:3\n   |\n";
        assert_eq!(first_line(text), Some(12));
        let text = "glslang:  a.slang(40): error :  '@' : unexpected token\n";
        assert_eq!(first_line(text), Some(40));
        assert_eq!(first_line("done\n"), None);
    }

    #[test]
    fn reads_annotations_and_their_source_lines() {
        let found = parse_annotations(SOURCE, "CHECK");
        let carets: Vec<_> = found.iter().map(|a| a.carets).collect();
        assert_eq!(carets, [Some((1, 18, 19)), None, Some((8, 1, 2))]);
        assert_eq!(found[1].text, "E30015");
    }

    #[test]
    fn judges_wording_like_upstream() {
        let annotations = parse_annotations(SOURCE, "CHECK");
        let mut text = row("E30015", "error", 1, 18, 19, "undefined identifier");
        text += &row("E30015", "span", 1, 18, 19, "undefined identifier");
        text += &row("E30015", "span", 1, 5, 6, "in 'f'");
        text += &row("E1", "span", 8, 1, 2, "label");
        let rows = upstream_rows(&text);
        assert_eq!(rows.len(), 3, "the repeated label is dropped");
        assert_eq!(check_wording(&annotations, &rows, true), Ok(vec![0, 1, 2]));
        let error = check_wording(&annotations, &rows, false).unwrap_err();
        assert!(error.contains("not needed"));
        let error = check_wording(&annotations[..2], &rows, true).unwrap_err();
        assert!(error.contains("not annotated: span E1"), "{error}");
        assert!(check_wording(&annotations, &rows[1..], true).is_err());
    }

    fn expect(severity: &str, code: &str, place: &str) -> Expectation {
        Expectation::parse(&format!("{severity}\t{code}\t{place}")).unwrap()
    }

    #[test]
    fn accepts_the_expected_position_anywhere_in_a_diagnostic() {
        let expected = [
            expect("error", "E1", "3:5-3:9"),
            expect("span", "E1", "1:1-1:2"),
        ];
        let mut text = row("E1", "error", 9, 1, 4, "own wording");
        text += &row("E1", "span", 3, 5, 9, "");
        text += &row("E1", "span", 1, 1, 2, "");
        let judge = |text: &str| check_numbers(&expected, &parse_rows(text), "t.slang", true);
        assert_eq!(judge(&text), Ok(()));
        assert!(judge(&text.replace("E1", "E2")).is_err());
        assert!(judge(&text.replace("error", "warning")).is_err());
        assert!(judge(&text.replace("\t3\t5", "\t3\t6")).is_err());
        let extra = text.clone() + &row("E7", "error", 1, 1, 2, "second");
        assert!(judge(&extra).unwrap_err().contains("unexpected: error E7"));
        assert_eq!(
            check_numbers(&expected, &parse_rows(&extra), "t.slang", false),
            Ok(())
        );
    }

    #[test]
    fn a_position_without_an_extent_only_says_where_something_starts() {
        let judge = |place: &str| {
            let rows = parse_rows(&row("E1", "error", 3, 5, 9, ""));
            check_numbers(&[expect("error", "E1", place)], &rows, "t.slang", true)
        };
        assert_eq!(judge("3:5-3:5"), Ok(()));
        assert!(judge("3:5-3:6").is_err());
        assert!(judge("3:4-3:4").is_err());
    }

    #[test]
    fn an_error_can_stand_for_a_fatal_one() {
        let expected = [expect("fatal error", "E1", "1:1-1:2")];
        let judge = |severity: &str| {
            let rows = parse_rows(&row("E1", severity, 1, 1, 2, ""));
            check_numbers(&expected, &rows, "t.slang", true)
        };
        assert_eq!(judge("error"), Ok(()));
        assert_eq!(judge("fatal error"), Ok(()));
        assert!(judge("warning").is_err());
    }

    #[test]
    fn gives_each_error_its_own_diagnostic() {
        let expected = [
            expect("error", "E1", "1:1-1:2"),
            expect("error", "E1", "2:1-2:2"),
        ];
        let first = row("E1", "error", 1, 1, 2, "") + &row("E1", "span", 2, 1, 2, "");
        assert!(check_numbers(&expected, &parse_rows(&first), "t.slang", true).is_err());
        // The first expectation must give way, because the second diagnostic only fits it.
        let both = first + &row("E1", "error", 1, 1, 2, "");
        assert_eq!(
            check_numbers(&expected, &parse_rows(&both), "t.slang", true),
            Ok(())
        );
    }

    #[test]
    fn matches_notes_without_a_number_by_position_or_count() {
        let expected = [expect("note", "-", "4:1-4:2"), expect("note", "-", "-")];
        let error = row("E1", "error", 1, 1, 2, "");
        let one = error.clone() + &row("E", "note", 4, 1, 2, "here");
        let two = one.clone() + &row("E", "note", 5, 1, 2, "there");
        assert!(check_numbers(&expected, &parse_rows(&one), "t.slang", false).is_err());
        assert_eq!(
            check_numbers(&expected, &parse_rows(&two), "t.slang", false),
            Ok(())
        );
    }

    #[test]
    fn translates_rows_and_reads_them_back() {
        let text = row("E1", "error", 3, 5, 9, "x") + "E\tnote\tother.slang\t1\t2\t1\t3\ty\n";
        let text = text + "E2\terror\tcore.meta.slang\t1\t2\t1\t3\tz\n";
        let text_of = |file: &str| (file == "other.slang").then(|| "abc\n".to_string());
        let translate = |row: &Row| Expectation::new(row, "t.slang", text_of);
        let expected: Vec<_> = parse_rows(&text).iter().map(translate).collect();
        let printed: Vec<_> = expected.iter().map(Expectation::describe).collect();
        assert_eq!(
            printed,
            [
                "error\tE1\t3:5-3:9",
                "note\t-\tother.slang:1:2-1:3",
                "error\tE2\t-"
            ]
        );
        let read: Vec<_> = printed
            .iter()
            .filter_map(|text| Expectation::parse(text))
            .collect();
        assert_eq!(read, expected);
    }

    #[test]
    fn ends_behind_other_characters_are_unknown() {
        let text_of = |_: &str| Some("ab /* é */ cd ef\nab é\n".to_string());
        let place = |line, start, end| {
            let rows = parse_rows(&row("E1", "error", line, start, end, "x"));
            Expectation::new(&rows[0], "t.slang", text_of).describe()
        };
        assert_eq!(place(1, 1, 3), "error\tE1\t1:1-1:3");
        assert_eq!(place(1, 12, 13), "error\tE1\t1:12-1:12");
        assert_eq!(place(2, 1, 3), "error\tE1\t2:1-2:3");
        assert_eq!(place(2, 4, 6), "error\tE1\t2:4-2:4");
    }
}
