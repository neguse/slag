//! Other forms for the pages of messages.
//!
//! The library writes one page for people. What terminals and Visual Studio want is made from its lines, so there is only one place that decides what a message says.

use slag::base::Severity;

/// Splits `error[E30015]: text` into the kind, the number and the text. Notes and help have no number.
fn head(line: &str) -> Option<(&str, &str, &str)> {
    let (start, text) = line.split_once(": ")?;
    let (kind, code) = match start.split_once('[') {
        Some((kind, code)) => (kind, code.strip_suffix(']')?),
        None => (start, ""),
    };
    let kinds = [Severity::Error, Severity::Warning, Severity::Note].map(Severity::as_str);
    (kinds.contains(&kind) || kind == "help").then_some((kind, code, text))
}

/// Splits `  --> a.slang:3:7` into the path, the line and the column.
fn place(line: &str) -> Option<(&str, &str, &str)> {
    let place = line.trim_start().strip_prefix("--> ")?;
    let (rest, column) = place.rsplit_once(':')?;
    let (path, line) = rest.rsplit_once(':')?;
    Some((path, line, column))
}

/// The page with `a.slang(3,7): error E30015: text` as its first line, on which Visual Studio jumps to the place.
pub fn for_studio(page: &str) -> String {
    let mut out = String::new();
    // The place stands below the text, but belongs before it.
    let mut open: Option<String> = None;
    let close = |open: &mut Option<String>, out: &mut String, place: &str| {
        if let Some(text) = open.take() {
            *out += &format!("{place}{text}\n");
        }
    };
    for line in page.lines() {
        if let Some((kind, code, text)) = head(line) {
            close(&mut open, &mut out, "");
            let gap = if code.is_empty() { "" } else { " " };
            open = Some(format!("{kind}{gap}{code}: {text}"));
        } else if let Some((path, line, column)) = place(line) {
            close(&mut open, &mut out, &format!("{path}({line},{column}): "));
        } else {
            close(&mut open, &mut out, "");
            // Lines without a mark or text only make room on a page.
            if !line.trim_end().ends_with('|') {
                out += &format!("    {line}\n");
            }
        }
    }
    close(&mut open, &mut out, "");
    out
}

const RED: &str = "\x1b[31m";
const YELLOW: &str = "\x1b[33m";
const CYAN: &str = "\x1b[36m";
const BOLD: &str = "\x1b[1m";
const PLAIN: &str = "\x1b[0m";

/// The page with colors for a terminal.
pub fn painted(page: &str) -> String {
    let mut out = String::new();
    let mut main = CYAN;
    for line in page.lines() {
        if let Some((kind, code, text)) = head(line) {
            let color = match kind {
                "error" => RED,
                "warning" => YELLOW,
                _ => CYAN,
            };
            if !code.is_empty() {
                main = color;
            }
            out += &format!("{color}{kind}{PLAIN}");
            if !code.is_empty() {
                out += &format!("[{code}]");
            }
            out += &format!(": {BOLD}{text}{PLAIN}");
        } else if let Some((start, marks)) = line.split_once("| ")
            && start.trim().is_empty()
            && let Some(at) = marks.find(['^', '-'])
        {
            let (before, marks) = marks.split_at(at);
            let sign = if marks.starts_with('^') { main } else { CYAN };
            out += &format!("{start}| {before}{sign}{marks}{PLAIN}");
        } else {
            out += line;
        }
        out.push('\n');
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    const PAGE: &str = "\
error[E30015]: the name 'b' is not declared
 --> a.slang:12:9
   |
12 | int a = b;
   |         ^ here
   |
note: something else
 --> c:/b.slang:1:2
  |
1 | x
  | -
  |
help: declare it
";

    #[test]
    fn studio_gets_the_place_before_the_text() {
        assert_eq!(
            for_studio(PAGE),
            "\
a.slang(12,9): error E30015: the name 'b' is not declared
    12 | int a = b;
       |         ^ here
c:/b.slang(1,2): note: something else
    1 | x
      | -
help: declare it
"
        );
        assert_eq!(
            for_studio("error[E00017]: no such option\n"),
            "error E00017: no such option\n"
        );
    }

    #[test]
    fn colors_mark_the_kind_and_the_place() {
        let out = painted(PAGE);
        assert!(out.starts_with("\x1b[31merror\x1b[0m[E30015]: \x1b[1mthe name"));
        assert!(out.contains("   |         \x1b[31m^ here\x1b[0m\n"));
        assert!(out.contains("  | \x1b[36m-\x1b[0m\n"));
        // Without the colors it is the same page.
        let mut plain = out;
        for c in [RED, YELLOW, CYAN, BOLD, PLAIN] {
            plain = plain.replace(c, "");
        }
        assert_eq!(plain, PAGE);
    }
}
