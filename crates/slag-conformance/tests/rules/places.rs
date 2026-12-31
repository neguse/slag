//! Finds code that decides something by a place of the source.
//!
//! This reads words and knows no types.
//! It takes a name for a place when its type stands beside it in the same function or in a struct of the same file, and it always does so with `loc` and `span`.
//!
//! So it finds the usual ways to ask: to compare a place, to take it apart, to match it, to sort by it, and to use it as the key of a set or a map.
//! It misses a place that goes through something else first, such as a pattern with several names, a list, a text, `collect`, or another function.

use std::collections::BTreeSet;

/// These are always places.
const NAMES: [&str; 2] = ["loc", "span"];

/// The words, numbers and signs of a source with their lines, without comments and without what stands in quotes.
fn words(text: &str) -> Vec<(usize, &str)> {
    const LONG: [&str; 9] = ["==", "!=", "<=", ">=", "=>", "->", "::", "&&", "||"];
    let is_word = |c: char| c.is_alphanumeric() || c == '_';
    let (mut out, mut line, mut rest) = (Vec::new(), 1, text);
    while let Some(c) = rest.chars().next() {
        let raw = rest.strip_prefix('r').map(|r| r.trim_start_matches('#'));
        let is_raw = raw.is_some_and(|r| r.starts_with('"'));
        let long = LONG.iter().find(|l| rest.starts_with(**l));
        let (len, is_code) = if rest.starts_with("//") {
            (rest.find('\n').unwrap_or(rest.len()), false)
        } else if is_raw {
            let signs = rest.find('"').unwrap() - 1;
            let end = format!("\"{}", "#".repeat(signs));
            let start = signs + 2;
            (start + rest[start..].find(&end).unwrap() + end.len(), false)
        } else if c == '"' {
            let mut is_escaped = false;
            let end = rest[1..].find(|c| {
                let is_end = c == '"' && !is_escaped;
                is_escaped = c == '\\' && !is_escaped;
                is_end
            });
            (end.unwrap() + 2, false)
        } else if c == '\'' {
            // A lifetime has no second quote behind its first letter.
            let letter = rest[1..].chars().next().map_or(0, char::len_utf8);
            match rest[1..].starts_with('\\') {
                true => (3 + rest[3..].find('\'').unwrap() + 1, false),
                false if rest[1 + letter..].starts_with('\'') => (letter + 2, false),
                false => (1, false),
            }
        } else if let Some(long) = long {
            (long.len(), true)
        } else if is_word(c) {
            (rest.find(|c| !is_word(c)).unwrap_or(rest.len()), true)
        } else {
            (c.len_utf8(), !c.is_whitespace())
        };
        if is_code {
            out.push((line, &rest[..len]));
        }
        line += rest[..len].matches('\n').count();
        rest = &rest[len..];
    }
    out
}

fn is_name(w: &str) -> bool {
    w.starts_with(|c: char| c.is_alphanumeric() || c == '_')
}

/// How far a sign goes into brackets.
fn step(w: &str) -> i32 {
    match w {
        "(" | "[" | "{" => 1,
        ")" | "]" | "}" => -1,
        _ => 0,
    }
}

/// The words before the first of these signs, or before the end of the brackets around them.
fn until<'w, 'a>(w: &'w [&'a str], ends: &[&str]) -> &'w [&'a str] {
    let mut depth = 0;
    let end = w.iter().position(|w| {
        let is_end = depth == 0 && ends.contains(w);
        depth += step(w);
        is_end || depth < 0
    });
    &w[..end.unwrap_or(w.len())]
}

/// The operand in front of a sign.
fn before<'w, 'a>(w: &'w [&'a str]) -> &'w [&'a str] {
    const WORDS: [&str; 9] = [
        "if", "while", "match", "return", "in", "let", "mut", "else", "move",
    ];
    let (mut start, mut depth) = (w.len(), 0);
    while start > 0 {
        let c = w[start - 1];
        let is_next = is_name(c) && w.get(start).is_some_and(|n| is_name(n));
        let is_part = is_name(c) && !WORDS.contains(&c) && !is_next;
        if depth == 0 && !is_part && step(c) >= 0 && ![".", "::", "?"].contains(&c) {
            break;
        }
        depth -= step(c);
        start -= 1;
    }
    &w[start..]
}

/// The operand behind a sign.
fn behind<'w, 'a>(w: &'w [&'a str]) -> &'w [&'a str] {
    until(
        w,
        &[
            "==", "!=", "&&", "||", "{", ",", ";", "=>", "?", "<", ">", "|",
        ],
    )
}

/// The names with a type like that behind them.
fn declared<'a>(w: &[&'a str], types: &[&str]) -> BTreeSet<&'a str> {
    let (mut yes, mut no) = (BTreeSet::new(), BTreeSet::new());
    for k in 1..w.len().saturating_sub(1) {
        if w[k] == ":" && is_name(w[k - 1]) {
            let ty = until(&w[k + 1..], &[",", "=", ";", "|", "{"]);
            let is_place = has(ty, types) && !ty.iter().any(|w| w.starts_with("Fn"));
            if is_place { &mut yes } else { &mut no }.insert(w[k - 1]);
        }
    }
    // A name that has other types as well says nothing.
    yes.difference(&no).copied().collect()
}

fn has(w: &[&str], any: &[&str]) -> bool {
    w.iter().any(|w| any.contains(w))
}

struct Known<'a> {
    types: Vec<&'a str>,
    fields: BTreeSet<&'a str>,
    variables: BTreeSet<&'a str>,
}

impl Known<'_> {
    /// Whether an expression gives a place, or several things with a place among them.
    fn is_place(&self, w: &[&str]) -> bool {
        let is_whole = |inner: &[&str]| until(inner, &[]).len() == inner.len();
        match w {
            ["&" | "*", rest @ ..]
            | [rest @ .., ".", "start" | "end"]
            | [rest @ .., ".", "into" | "clone" | "unwrap", "(", ")"] => self.is_place(rest),
            [.., ".", "span", "(", ")"] => true,
            [.., ".", name] => NAMES.contains(name) || self.fields.contains(name),
            [name] => NAMES.contains(name) || self.variables.contains(name),
            [ty, "::", "NONE"] => self.types.contains(ty),
            [ty, "::", _, "(", inner @ .., ")"] if self.types.contains(ty) => is_whole(inner),
            ["Some", "(", inner @ .., ")"] | ["(", inner @ .., ")"] if is_whole(inner) => {
                let mut parts = inner;
                while !parts.is_empty() {
                    let part = until(parts, &[","]);
                    if self.is_place(part) {
                        return true;
                    }
                    parts = parts.get(part.len() + 1..).unwrap_or(&[]);
                }
                false
            }
            _ => false,
        }
    }

    /// Whether the word with this number asks something about a place.
    fn asks(&self, w: &[&str], k: usize) -> bool {
        let at = |n: usize| w.get(n).copied().unwrap_or("");
        let is_call = k > 1 && at(k - 1) == "." && at(k + 1) == "(";
        let argument = || {
            let all = until(&w[k + 2..], &[","]);
            // What a closure gives stands behind its parameters.
            match all {
                ["|", rest @ ..] => &rest[(until(rest, &["|"]).len() + 1).min(rest.len())..],
                all => all,
            }
        };
        match w[k] {
            "is_unknown" => k > 0 && [".", "::"].contains(&at(k - 1)),
            "NONE" if k > 1 && at(k - 1) == "::" && self.types.contains(&at(k - 2)) => {
                let rest = w[k + 1..].iter().find(|w| ![")", "]"].contains(w));
                let start = w[..k].iter().rposition(|w| [";", "{", "}"].contains(w));
                let line = &w[start.map_or(0, |s| s + 1)..k];
                let is_pattern = line.windows(2).any(|w| w == ["matches", "!"])
                    || line
                        .iter()
                        .rposition(|w| *w == "let")
                        .is_some_and(|l| !has(&line[l..], &["="]));
                is_pattern || matches!(rest, Some(&"=>" | &"|"))
            }
            "==" | "!=" => self.is_place(before(&w[..k])) || self.is_place(behind(&w[k + 1..])),
            "<" | ">" | "<=" | ">=" => {
                self.is_place(before(&w[..k])) && self.is_place(behind(&w[k + 1..]))
            }
            // The key of a set or of a map.
            "Set" | "Map" if at(k + 1) == "<" => {
                has(until(&w[k + 2..], &[",", ">", ";", "="]), &self.types)
            }
            "insert" | "contains" | "contains_key" | "get" | "entry" | "get_or_insert_with"
                if is_call =>
            {
                self.is_place(argument())
            }
            "min" | "max" | "cmp" | "eq" | "ne" if is_call => {
                self.is_place(before(&w[..k - 1])) || self.is_place(argument())
            }
            by if by.ends_with("_by_key") && is_call => self.is_place(argument()),
            "matches" if at(k + 1) == "!" && at(k + 2) == "(" => {
                self.is_place(until(&w[k + 3..], &[","]))
            }
            // Nobody here makes a place out of a number, so this takes one apart.
            "Loc" if at(k + 1) == "(" => self.types.contains(&"Loc"),
            // The number of a place.
            "0" if k > 1 && at(k - 1) == "." => self.is_place(before(&w[..k - 1])),
            "derive" if at(k + 1) == "(" => {
                let traits = until(&w[k + 2..], &[]);
                let rest = &w[k + 2 + traits.len()..];
                let item = rest.iter().position(|w| ["struct", "enum"].contains(w));
                let item = &rest[item.unwrap_or(rest.len())..];
                let head = until(item, &["{", "(", ";"]).len();
                let body = until(item.get(head + 1..).unwrap_or(&[]), &[]);
                has(traits, &["PartialEq", "Hash", "Ord"]) && has(body, &self.types)
            }
            _ => false,
        }
    }
}

/// The lines that compare places, or that go different ways with and without one.
pub fn asked(text: &str) -> Vec<usize> {
    let all = words(text);
    let w: Vec<&str> = all.iter().map(|(_, w)| *w).collect();
    // Other places, such as those in the output, may have the same names.
    // A message has a place inside.
    let is_other = w
        .windows(2)
        .any(|w| w == ["struct", "Loc"] || w == ["Loc", "{"]);
    let mut types = match is_other {
        true => vec!["Diag", "Span"],
        false => vec!["Diag", "Loc", "Span"],
    };
    let mut fields = Vec::new();
    for k in 0..w.len() {
        let rest = &w[k..];
        if w[k] == "type" && has(until(rest, &[";"]), &types) {
            types.push(w[k + 1]);
        }
        if w[k] == "struct" {
            let head = until(rest, &["{", "(", ";"]).len();
            if rest.get(head) == Some(&"{") {
                fields.extend_from_slice(until(&rest[head + 1..], &[]));
                fields.push(",");
            }
        }
    }
    let fields = declared(&fields, &types);
    let mut known = Known {
        types,
        fields,
        variables: BTreeSet::new(),
    };
    let starts = (0..w.len()).filter(|k| w[*k] == "fn");
    let starts: Vec<usize> = [0].into_iter().chain(starts).chain([w.len()]).collect();
    let mut found = BTreeSet::new();
    for range in starts.windows(2) {
        let here = &w[range[0]..range[1]];
        known.variables = declared(here, &known.types);
        for k in 0..here.len() {
            if here[k] == "let" {
                let rest = &here[k + 1..];
                let name = until(rest, &["=", ";"]);
                let value = until(
                    &rest[(name.len() + 1).min(rest.len())..],
                    &[";", "{", "else"],
                );
                if let ["mut", name] | [name] = name
                    && known.is_place(value)
                {
                    known.variables.insert(name);
                }
            }
        }
        let asking = (0..here.len()).filter(|k| known.asks(here, *k));
        found.extend(asking.map(|k| all[range[0] + k].0));
    }
    found.into_iter().collect()
}
