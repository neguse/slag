//! The part of LLVM's `FileCheck` that the upstream tests use.
//!
//! Regions, labels, and `DAG` groups follow `FileCheck::checkInput` and `FileCheckString::Check`, because the upstream rules were written against that behavior.

use std::collections::{BTreeMap, BTreeSet};

use crate::loose;
use crate::phi;
use crate::regex::{self, Node, Program};
use crate::rewrite::NEXT_RULE;

#[derive(Clone, Copy, Debug, PartialEq)]
enum Kind {
    Plain,
    Next,
    Same,
    Not,
    Dag,
    Label,
    Empty,
    /// Holds the `NOT` and `DAG` rules that follow the last positive rule.
    End,
}

#[derive(Clone, Copy, Debug, PartialEq)]
enum Format {
    Unsigned,
    Signed,
    LowerHex,
    UpperHex,
}

#[derive(Clone, Debug, PartialEq)]
enum Operand {
    Value(i64),
    Variable(String),
}

/// A `[[#...]]` block.
#[derive(Clone, Debug, PartialEq)]
struct Number {
    format: Option<Format>,
    define: Option<String>,
    /// Signed terms. An empty list accepts any number.
    terms: Vec<(i64, Operand)>,
}

#[derive(Clone, Debug, PartialEq)]
enum Part {
    Text(Node),
    Define(String, Node),
    Use(String),
    Number(Number),
}

#[derive(Clone, Debug)]
struct Pattern {
    kind: Kind,
    count: usize,
    /// The 1-based line of the rule in the test file.
    line: usize,
    text: String,
    parts: Vec<Part>,
    /// The same rule with the pairs of an `OpPhi` in other orders, which mean the same.
    reordered: Vec<Vec<Part>>,
}

/// A positive rule together with the `NOT` and `DAG` rules before it.
#[derive(Debug)]
struct Rule {
    before: Vec<Pattern>,
    pattern: Pattern,
}

#[derive(Default)]
struct Variables {
    text: BTreeMap<String, String>,
    numbers: BTreeMap<String, (i64, Format)>,
    /// The matches so far, in the order in which the rules were satisfied.
    found: Vec<Match>,
}

/// The place that satisfied a rule.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Match {
    /// The 1-based line of the rule.
    pub rule_line: usize,
    /// The 1-based first and last line of the match in the output.
    pub lines: (usize, usize),
}

impl Variables {
    fn note(&mut self, pattern: &Pattern, output: &str, (start, end): (usize, usize)) {
        if pattern.kind != Kind::End {
            // A match that ends with a line break does not reach into the next line.
            let last = start.max(end.saturating_sub(1));
            self.found.push(Match {
                rule_line: pattern.line,
                lines: (line_of(output, start) + 1, line_of(output, last) + 1),
            });
        }
    }
}

/// Counts the line breaks before a place.
fn line_of(output: &str, at: usize) -> usize {
    let before = &output.as_bytes()[..at];
    before.iter().filter(|&&byte| byte == b'\n').count()
}

/// Why the output does not satisfy the rules.
#[derive(Clone, Debug, PartialEq)]
pub struct Mismatch {
    /// The 1-based line of the rule, or 0 when the rules themselves are at fault.
    pub rule_line: usize,
    pub rule: String,
    pub message: String,
    /// The output around the place where the search failed.
    pub context: String,
}

impl Mismatch {
    fn of_rules(message: impl Into<String>) -> Self {
        Mismatch {
            rule_line: 0,
            rule: String::new(),
            message: message.into(),
            context: String::new(),
        }
    }
}

/// Checks `output` against the rules with `prefix` in `source`.
pub fn check(source: &str, prefix: &str, output: &str) -> Result<(), Mismatch> {
    let rules = parse_rules(source, prefix).map_err(Mismatch::of_rules)?;
    check_rules(&rules, &canonical(output), &mut Variables::default())
}

/// Lists where the rules match, up to the first one that does not.
pub fn trace(source: &str, prefix: &str, output: &str) -> Vec<Match> {
    let mut variables = Variables::default();
    if let Ok(rules) = parse_rules(source, prefix) {
        // The matches before a failure are the answer, and `check` reports the failure itself.
        let _ = check_rules(&rules, &canonical(output), &mut variables);
    }
    variables.found
}

/// Lists the lines of the positive rules that no part of the output satisfies, whatever their order and their variables are.
///
/// `check` stops at the first failure, and this shows what else is missing.
pub fn missing_anywhere(source: &str, prefix: &str, output: &str) -> Vec<(usize, String)> {
    let output = canonical(output);
    let rules = positive_rules(source, prefix).into_iter();
    let missing = rules.filter(|rule| !rule.is_in(&output));
    missing.map(|rule| (rule.line, rule.text)).collect()
}

/// Counts the different lines of the output that satisfy each positive rule by themselves.
///
/// An empty line counts for a rule that is satisfied by nothing at all.
pub fn breadth(source: &str, prefix: &str, output: &str) -> Vec<(usize, usize)> {
    let output = canonical(output);
    let lines: BTreeSet<&str> = output.split('\n').map(str::trim).chain([""]).collect();
    let count = |rule: Pattern| {
        (
            rule.line,
            lines.iter().filter(|line| rule.is_in(line)).count(),
        )
    };
    let rules = positive_rules(source, prefix).into_iter();
    rules.map(count).collect()
}

/// The positive rules without their order, with every use of a variable open.
fn positive_rules(source: &str, prefix: &str) -> Vec<Pattern> {
    let rules = parse_rules(source, prefix).unwrap_or_default();
    let all = rules
        .into_iter()
        .flat_map(|rule| rule.before.into_iter().chain([rule.pattern]));
    let is_positive =
        |pattern: &Pattern| !matches!(pattern.kind, Kind::Not | Kind::Empty | Kind::End);
    let any = || Part::Text(regex::parse(".*").expect("the expression is a constant"));
    let open = |part: Part| match part {
        Part::Use(_) | Part::Number(_) => any(),
        Part::Define(_, node) => Part::Text(node),
        Part::Text(_) => part,
    };
    let alone = |pattern: Pattern| Pattern {
        parts: pattern.parts.into_iter().map(open).collect(),
        reordered: Vec::new(),
        ..pattern
    };
    all.filter(is_positive).map(alone).collect()
}

impl Pattern {
    fn is_in(&self, output: &str) -> bool {
        let found = find(self, output, 0, output.len(), &mut Variables::default());
        !matches!(found, Ok(None))
    }
}

fn check_rules(rules: &[Rule], output: &str, variables: &mut Variables) -> Result<(), Mismatch> {
    let mut rest = 0;
    let mut first = 0;
    // Labels split the output into regions first, so that one failure cannot hide in the next region.
    for next in 0..=rules.len() {
        let (region_end, last) = match rules.get(next) {
            None => (output.len(), next),
            Some(rule) if rule.pattern.kind == Kind::Label => {
                let label = &rule.pattern;
                let (_, end) = find(label, output, rest, output.len(), variables)?
                    .ok_or_else(|| missing(label, output, rest, output.len(), variables))?;
                // The label closes this region, and its own `NOT` and `DAG` rules are checked here.
                (end, next + 1)
            }
            Some(_) => continue,
        };
        let mut at = rest;
        for rule in &rules[first..last] {
            at = check_rule(rule, output, at, region_end, variables)?;
        }
        first = last;
        rest = region_end;
    }
    Ok(())
}

/// Checks one rule inside `output[from..end]` and returns the end of its match.
fn check_rule(
    rule: &Rule,
    output: &str,
    from: usize,
    end: usize,
    variables: &mut Variables,
) -> Result<usize, Mismatch> {
    let mut forbidden = Vec::new();
    let from = check_group(&rule.before, output, from, end, variables, &mut forbidden)?;
    let pattern = &rule.pattern;
    let mut at = from;
    let mut start = None;
    for _ in 0..pattern.count {
        let (found, stop) = find(pattern, output, at, end, variables)?
            .ok_or_else(|| missing(pattern, output, at, end, variables))?;
        start.get_or_insert(found);
        at = stop;
    }
    let start = start.unwrap_or(from);
    let skipped = &output[from..start];
    let breaks = skipped.bytes().filter(|&byte| byte == b'\n').count();
    let misplaced = match pattern.kind {
        Kind::Next | Kind::Empty if breaks != 1 => Some(format!(
            "matches {breaks} lines below the previous match, not on the next line"
        )),
        Kind::Same if breaks != 0 => Some(format!(
            "matches {breaks} lines below the previous match, not on the same line"
        )),
        _ => None,
    };
    if let Some(message) = misplaced {
        return Err(mismatch(pattern, message, output, from, Some(start)));
    }
    check_absent(&forbidden, output, from, start, variables)?;
    variables.note(pattern, output, (start, at));
    Ok(at)
}

/// Checks the `DAG` groups of a rule, and leaves the trailing `NOT` rules in `forbidden`.
fn check_group<'a>(
    patterns: &'a [Pattern],
    output: &str,
    from: usize,
    end: usize,
    variables: &mut Variables,
    forbidden: &mut Vec<&'a Pattern>,
) -> Result<usize, Mismatch> {
    let mut start = from;
    let mut matched: Vec<(usize, usize)> = Vec::new();
    for (index, pattern) in patterns.iter().enumerate() {
        if pattern.kind == Kind::Not {
            forbidden.push(pattern);
            continue;
        }
        let mut at = start;
        let range = loop {
            let range = find(pattern, output, at, end, variables)?
                .ok_or_else(|| missing(pattern, output, start, end, variables))?;
            match matched
                .iter()
                .find(|old| range.0 < old.1 && old.0 < range.1)
            {
                Some(old) => at = old.1,
                None => break range,
            }
        };
        matched.push(range);
        variables.note(pattern, output, range);
        let group_ends = patterns
            .get(index + 1)
            .is_none_or(|next| next.kind == Kind::Not);
        if group_ends {
            let first = matched.iter().map(|range| range.0).min().unwrap_or(start);
            check_absent(forbidden, output, start, first, variables)?;
            forbidden.clear();
            start = matched.iter().map(|range| range.1).max().unwrap_or(start);
            matched.clear();
        }
    }
    Ok(start)
}

fn check_absent(
    forbidden: &[&Pattern],
    output: &str,
    from: usize,
    end: usize,
    variables: &mut Variables,
) -> Result<(), Mismatch> {
    for pattern in forbidden {
        if let Some((start, _)) = find(pattern, output, from, end, variables)? {
            let message = "the output contains text that the rule forbids".into();
            return Err(mismatch(pattern, message, output, from, Some(start)));
        }
    }
    Ok(())
}

/// Finds the first match of `pattern` in `output[from..end]` and stores its variables.
fn find(
    pattern: &Pattern,
    output: &str,
    from: usize,
    end: usize,
    variables: &mut Variables,
) -> Result<Option<(usize, usize)>, Mismatch> {
    let region = &output.as_bytes()[from..end.max(from)];
    match pattern.kind {
        Kind::End => return Ok(Some((end, end))),
        // The match starts after the line break, so that the rule counts exactly one break like `NEXT`.
        Kind::Empty => {
            let is_empty_line = |&at: &usize| {
                region[at] == b'\n' && region.get(at + 1).is_none_or(|&next| next == b'\n')
            };
            let found = (0..region.len()).find(is_empty_line);
            return Ok(found.map(|at| (from + at + 1, from + at + 1)));
        }
        _ => {}
    }
    let compile = |parts, is_exact| {
        Compiled::new(parts, variables, is_exact)
            .map_err(|message| mismatch(pattern, message, output, from, None))
    };
    let mut compiled = compile(&pattern.parts, true)?;
    let mut found = compiled.program.find(region);
    for parts in [&pattern.parts].into_iter().chain(&pattern.reordered) {
        if found.is_some() {
            break;
        }
        compiled = compile(parts, false)?;
        found = compiled.program.find(region);
    }
    let Some(found) = found else {
        return Ok(None);
    };
    for (slot, define) in compiled.defines.iter().enumerate() {
        let Some((start, stop)) = found.captures[slot] else {
            continue;
        };
        let text = String::from_utf8_lossy(&region[start..stop]);
        // An optional space after a variable can end up inside of it.
        let text = if compiled.is_exact {
            &text
        } else {
            text.trim_end()
        }
        .to_string();
        match define {
            Define::Text(name) => drop(variables.text.insert(name.clone(), text)),
            Define::Number(name, format) => {
                let radix = if matches!(format, Format::LowerHex | Format::UpperHex) {
                    16
                } else {
                    10
                };
                let value = i128::from_str_radix(&text, radix).unwrap_or_default() as i64;
                variables.numbers.insert(name.clone(), (value, *format));
            }
        }
    }
    Ok(Some((from + found.start, from + found.end)))
}

enum Define {
    Text(String),
    Number(String, Format),
}

/// A pattern with the current values of its variables filled in.
struct Compiled {
    program: Program,
    /// What each capture slot defines.
    defines: Vec<Define>,
    /// The pattern is what the rule says, letter by letter.
    is_exact: bool,
}

impl Compiled {
    fn new(parts: &[Part], variables: &Variables, is_exact: bool) -> Result<Self, String> {
        let mut defines: Vec<Define> = Vec::new();
        let mut nodes = Vec::new();
        for part in parts {
            match part {
                Part::Text(node) => nodes.push(node.clone()),
                Part::Define(name, node) => {
                    nodes.push(Node::Capture(defines.len(), Box::new(node.clone())));
                    defines.push(Define::Text(name.clone()));
                }
                Part::Use(name) => {
                    let same_rule = defines
                        .iter()
                        .rposition(|define| matches!(define, Define::Text(other) if other == name));
                    match (same_rule, variables.text.get(name)) {
                        (Some(slot), _) => nodes.push(Node::Backref(slot)),
                        (None, Some(value)) => nodes.push(regex::literal(value)),
                        (None, None) => {
                            return Err(format!("the variable `{name}` is not defined"));
                        }
                    }
                }
                Part::Number(number) => {
                    let (value, format) = number.evaluate(variables)?;
                    let node = match value {
                        Some(value) => regex::literal(&format.print(value)),
                        None => format.any(),
                    };
                    match &number.define {
                        Some(name) => {
                            nodes.push(Node::Capture(defines.len(), Box::new(node)));
                            defines.push(Define::Number(name.clone(), format));
                        }
                        None => nodes.push(node),
                    }
                }
            }
        }
        let node = match is_exact {
            true => Node::Cat(nodes),
            false => loose::loosen(nodes),
        };
        Ok(Compiled {
            program: Program::new(&node, defines.len()),
            defines,
            is_exact,
        })
    }
}

impl Format {
    fn print(self, value: i64) -> String {
        match self {
            Format::Unsigned | Format::Signed => value.to_string(),
            Format::LowerHex => format!("{value:x}"),
            Format::UpperHex => format!("{value:X}"),
        }
    }

    fn any(self) -> Node {
        let digits = match self {
            Format::Unsigned => "[0-9]+",
            Format::Signed => "-?[0-9]+",
            Format::LowerHex => "[0-9a-f]+",
            Format::UpperHex => "[0-9A-F]+",
        };
        regex::parse(digits).expect("the expression is a constant")
    }
}

impl Number {
    /// Returns the value that the terms ask for, and the format to print or read it with.
    fn evaluate(&self, variables: &Variables) -> Result<(Option<i64>, Format), String> {
        let mut format = self.format;
        let mut total = 0i64;
        for (sign, operand) in &self.terms {
            let value = match operand {
                Operand::Value(value) => *value,
                Operand::Variable(name) => {
                    let (value, own) = variables
                        .numbers
                        .get(name)
                        .ok_or_else(|| format!("the numeric variable `{name}` is not defined"))?;
                    format = format.or(Some(*own));
                    *value
                }
            };
            total = total.wrapping_add(sign.wrapping_mul(value));
        }
        let value = (!self.terms.is_empty()).then_some(total);
        Ok((value, format.unwrap_or(Format::Unsigned)))
    }

    /// Parses the inside of `[[#...]]`.
    fn parse(text: &str, line: usize) -> Result<Self, String> {
        let error = || format!("cannot read the numeric expression `[[#{text}]]`");
        let mut rest = text.trim();
        let mut format = None;
        if let Some(tail) = rest.strip_prefix('%') {
            let end = tail.find([',', ':']).unwrap_or(tail.len());
            format = Some(match tail[..end].trim_end().chars().next_back() {
                Some('u') => Format::Unsigned,
                Some('d') => Format::Signed,
                Some('x') => Format::LowerHex,
                Some('X') => Format::UpperHex,
                _ => return Err(error()),
            });
            rest = tail[end..].trim_start_matches(',').trim();
        }
        let mut define = None;
        if let Some((name, tail)) = rest.split_once(':') {
            define = Some(name.trim().to_string());
            rest = tail.trim();
        }
        rest = rest.strip_prefix("==").unwrap_or(rest).trim();
        let mut terms = Vec::new();
        let mut sign = 1;
        while !rest.is_empty() {
            let end = rest[1..]
                .find(['+', '-', ' '])
                .map_or(rest.len(), |at| at + 1);
            let word = &rest[..end];
            let operand = match word {
                "@LINE" => Operand::Value(line as i64),
                _ if word.starts_with("0x") => {
                    Operand::Value(i64::from_str_radix(&word[2..], 16).map_err(|_| error())?)
                }
                _ if word.starts_with(|c: char| c.is_ascii_digit()) => {
                    Operand::Value(word.parse().map_err(|_| error())?)
                }
                _ if word.starts_with(|c: char| c.is_ascii_alphabetic() || c == '_') => {
                    Operand::Variable(word.to_string())
                }
                _ => return Err(error()),
            };
            terms.push((sign, operand));
            rest = rest[end..].trim_start();
            if let Some(operator) = rest.chars().next() {
                sign = match operator {
                    '+' => 1,
                    '-' => -1,
                    _ => return Err(error()),
                };
                rest = rest[1..].trim_start();
                if rest.is_empty() {
                    return Err(error());
                }
            }
        }
        Ok(Number {
            format,
            define,
            terms,
        })
    }
}

/// Collapses horizontal space and drops carriage returns, as FileCheck does to both inputs.
fn canonical(text: &str) -> String {
    let mut result = String::with_capacity(text.len());
    let mut chars = text.chars().peekable();
    while let Some(c) = chars.next() {
        match c {
            '\r' if chars.peek() == Some(&'\n') => {}
            ' ' | '\t' => {
                while chars.next_if(|&next| next == ' ' || next == '\t').is_some() {}
                result.push(' ');
            }
            _ => result.push(c),
        }
    }
    result
}

fn is_word(byte: u8) -> bool {
    byte.is_ascii_alphanumeric() || byte == b'-' || byte == b'_'
}

/// Finds `prefix` where it is not the tail of a longer word.
fn find_prefix(line: &str, prefix: &str, accepts: impl Fn(&str) -> bool) -> Option<usize> {
    line.match_indices(prefix)
        .find(|&(at, _)| {
            let free = at == 0 || !is_word(line.as_bytes()[at - 1]);
            free && accepts(&line[at + prefix.len()..])
        })
        .map(|(at, _)| at)
}

/// Reads the suffix, the modifiers, and the colon after a prefix.
fn parse_suffix(text: &str) -> Option<(Kind, usize, bool, &str)> {
    let mut count = 1;
    let mut rest = text;
    let mut kind = Kind::Plain;
    if let Some(tail) = text.strip_prefix('-') {
        let end = tail.find([':', '{']).unwrap_or(tail.len());
        rest = &tail[end..];
        kind = match &tail[..end] {
            "NEXT" => Kind::Next,
            "SAME" => Kind::Same,
            "NOT" => Kind::Not,
            "DAG" => Kind::Dag,
            "LABEL" => Kind::Label,
            "EMPTY" => Kind::Empty,
            name => {
                count = name.strip_prefix("COUNT-")?.parse().ok()?;
                Kind::Plain
            }
        };
    }
    let mut is_literal = false;
    if let Some(tail) = rest.strip_prefix('{') {
        let (modifiers, tail) = tail.split_once('}')?;
        is_literal = modifiers
            .split(',')
            .all(|modifier| modifier.trim() == "LITERAL");
        if !is_literal {
            return None;
        }
        rest = tail;
    }
    Some((kind, count, is_literal, rest.strip_prefix(':')?))
}

/// Finds the rule with `prefix` in a line of a test.
fn rule_start(line: &str, prefix: &str) -> Option<usize> {
    let at = find_prefix(line, prefix, |rest| parse_suffix(rest).is_some())?;
    // A rule behind `COM:` or `RUN:` is a comment.
    let is_comment = ["COM", "RUN"].iter().any(|comment| {
        find_prefix(line, comment, |rest| rest.starts_with(':')).is_some_and(|c| c < at)
    });
    (!is_comment).then_some(at)
}

pub fn has_rule(line: &str, prefix: &str) -> bool {
    rule_start(line, prefix).is_some()
}

fn parse_rules(source: &str, prefix: &str) -> Result<Vec<Rule>, String> {
    let mut rules = Vec::new();
    let mut before = Vec::new();
    let source = canonical(source);
    let lines = source.split('\n').enumerate();
    let lines =
        lines.flat_map(|(index, line)| line.split(NEXT_RULE).map(move |line| (index, line)));
    for (index, line) in lines {
        let Some(at) = rule_start(line, prefix) else {
            continue;
        };
        let Some((kind, count, is_literal, text)) = parse_suffix(&line[at + prefix.len()..]) else {
            continue;
        };
        let text = text.trim_matches([' ', '\t']);
        let number = index + 1;
        if text.is_empty() && kind != Kind::Empty {
            return Err(format!("line {number}: the rule is empty"));
        }
        let parts = match is_literal {
            true => vec![Part::Text(regex::literal(text))],
            false => {
                let mut parts =
                    parse_parts(text, number).map_err(|error| format!("line {number}: {error}"))?;
                if kind == Kind::Not {
                    // What an expression forbids is as wide as its author wanted it.
                    parts.iter_mut().for_each(close_expression);
                }
                parts
            }
        };
        let others = if is_literal {
            Vec::new()
        } else {
            phi::other_orders(text)
        };
        let others = others.iter().map(|text| parse_parts(text, number));
        let reordered = others.collect::<Result<_, _>>()?;
        let pattern = Pattern {
            kind,
            count,
            line: number,
            text: text.to_string(),
            parts,
            reordered,
        };
        match kind {
            Kind::Not | Kind::Dag => before.push(pattern),
            Kind::Next | Kind::Same | Kind::Empty if rules.is_empty() => {
                return Err(format!(
                    "line {number}: the rule needs an earlier plain rule"
                ));
            }
            _ => rules.push(Rule {
                before: std::mem::take(&mut before),
                pattern,
            }),
        }
    }
    if !before.is_empty() {
        let pattern = Pattern {
            kind: Kind::End,
            count: 1,
            line: 0,
            text: String::new(),
            parts: Vec::new(),
            reordered: Vec::new(),
        };
        rules.push(Rule { before, pattern });
    }
    if rules.is_empty() {
        return Err(format!("the file has no rule with the prefix `{prefix}`"));
    }
    Ok(rules)
}

/// Keeps an expression apart, so that only what stands literally in the rule is read tolerantly.
fn close_expression(part: &mut Part) {
    if let Part::Text(node) = part {
        let is_literal =
            matches!(node, Node::Cat(nodes) if nodes.iter().all(|n| matches!(n, Node::Byte(_))));
        if !is_literal {
            *node = Node::Alt(vec![std::mem::replace(node, Node::Seam)]);
        }
    }
}

fn parse_parts(text: &str, line: usize) -> Result<Vec<Part>, String> {
    let mut parts = Vec::new();
    let mut rest = text;
    while !rest.is_empty() {
        if let Some(tail) = rest.strip_prefix("{{") {
            let end = tail.find("}}").ok_or("`{{` has no `}}`")?;
            parts.push(Part::Text(regex::parse(&tail[..end])?));
            rest = &tail[end + 2..];
        } else if rest.starts_with("[[[") {
            // The block starts at the last two brackets, as in `buffer[[[INDEX:.*]]]`.
            parts.push(Part::Text(regex::literal("[")));
            rest = &rest[1..];
        } else if let Some(tail) = rest.strip_prefix("[[") {
            let end = block_end(tail).ok_or("`[[` has no `]]`")?;
            let block = &tail[..end];
            rest = &tail[end + 2..];
            parts.push(if let Some(expression) = block.strip_prefix('#') {
                Part::Number(Number::parse(expression, line)?)
            } else if block.starts_with("@LINE") {
                Part::Number(Number::parse(block, line)?)
            } else if let Some((name, expression)) = block.split_once(':') {
                Part::Define(name.to_string(), regex::parse(expression)?)
            } else {
                Part::Use(block.to_string())
            });
        } else {
            let end = [rest.find("{{"), rest.find("[[")]
                .into_iter()
                .flatten()
                .min();
            let (fixed, tail) = rest.split_at(end.unwrap_or(rest.len()));
            parts.push(Part::Text(regex::literal(fixed)));
            rest = tail;
        }
    }
    Ok(parts)
}

/// Finds the `]]` that closes a block, skipping the brackets of its expression.
fn block_end(text: &str) -> Option<usize> {
    let bytes = text.as_bytes();
    let mut depth = 0usize;
    let mut at = 0;
    while at < bytes.len() {
        match bytes[at] {
            b']' if depth == 0 && bytes.get(at + 1) == Some(&b']') => return Some(at),
            b'\\' => at += 1,
            b'[' => depth += 1,
            b']' => depth = depth.saturating_sub(1),
            _ => {}
        }
        at += 1;
    }
    None
}

fn missing(
    pattern: &Pattern,
    output: &str,
    from: usize,
    end: usize,
    variables: &Variables,
) -> Mismatch {
    let mut message = "no match in the rest of the output".to_string();
    for part in &pattern.parts {
        if let Part::Use(name) = part
            && let Some(value) = variables.text.get(name)
        {
            message += &format!(", with [[{name}]] = `{value}`");
        }
    }
    let near = closest_line(&pattern.text, output, from, end);
    mismatch(pattern, message, output, from, near)
}

/// Finds the line that shares the most words with the rule, as a hint for the reader.
fn closest_line(rule: &str, output: &str, from: usize, end: usize) -> Option<usize> {
    fn words(text: &str) -> impl Iterator<Item = &str> {
        text.split(|c: char| !c.is_alphanumeric() && c != '_')
            .filter(|word| word.len() > 1)
    }
    let wanted: Vec<&str> = words(rule).collect();
    let mut best = (0, None);
    let mut at = from;
    for line in output[from..end.max(from)].split_inclusive('\n') {
        let mut found: Vec<&str> = words(line).filter(|word| wanted.contains(word)).collect();
        found.sort_unstable();
        found.dedup();
        if found.len() > best.0 {
            best = (found.len(), Some(at));
        }
        at += line.len();
    }
    best.1
}

fn mismatch(
    pattern: &Pattern,
    message: String,
    output: &str,
    from: usize,
    near: Option<usize>,
) -> Mismatch {
    let suffix = match pattern.kind {
        Kind::Plain | Kind::End if pattern.count > 1 => format!("COUNT-{} ", pattern.count),
        Kind::Plain | Kind::End => String::new(),
        kind => format!("{kind:?} ").to_uppercase(),
    };
    let line_of = |at: usize| line_of(output, at);
    let start = line_of(from);
    let mut shown: Vec<usize> = (start..start + 4).collect();
    if let Some(near) = near.map(line_of) {
        shown.extend(near.saturating_sub(1)..near + 2);
    }
    shown.sort_unstable();
    shown.dedup();
    let mut context = String::new();
    let mut previous = None;
    for (number, line) in output.lines().enumerate() {
        if shown.binary_search(&number).is_err() {
            continue;
        }
        if previous.is_some_and(|previous: usize| previous + 1 != number) {
            context += "      ...\n";
        }
        let mark = if near.map(line_of) == Some(number) {
            '>'
        } else {
            ' '
        };
        context += &format!("{mark}{:5} {line}\n", number + 1);
        previous = Some(number);
    }
    Mismatch {
        rule_line: pattern.line,
        rule: format!("{suffix}{}", pattern.text),
        message,
        context,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn passes(rules: &str, output: &str) -> bool {
        check(rules, "CHECK", output).is_ok()
    }

    #[test]
    fn matches_rules_in_order() {
        assert!(passes("// CHECK: a\n// CHECK: b", "x a\ny\nb z"));
        assert!(!passes("// CHECK: b\n// CHECK: a", "x a\ny\nb z"));
        assert!(passes("// CHECK: a   b", "a \t b"));
        assert!(passes("// CHECK{LITERAL}: [[a]]{{b}}", "x [[a]]{{b}}"));
    }

    #[test]
    fn ignores_other_prefixes_and_comments() {
        assert!(passes(
            "//XCHECK: q\n//CHECK2: q\n//COM: CHECK: q\n//CHECK: a",
            "a"
        ));
        let error = check("// OTHER: a", "CHECK", "a").unwrap_err();
        assert!(error.message.contains("no rule"));
    }

    #[test]
    fn checks_line_distance() {
        assert!(passes("CHECK: a\nCHECK-NEXT: b\nCHECK-SAME: c", "a\nb c"));
        assert!(!passes("CHECK: a\nCHECK-NEXT: b", "a\n\nb"));
        assert!(!passes("CHECK: a\nCHECK-NEXT: b", "a b"));
        assert!(!passes("CHECK: a\nCHECK-SAME: b", "a\nb"));
        assert!(passes("CHECK: a\nCHECK-EMPTY:\nCHECK-NEXT: b", "a\n\nb"));
        assert!(!passes("CHECK: a\nCHECK-EMPTY:", "a\nb\n\n"));
    }

    #[test]
    fn rejects_forbidden_text_between_matches() {
        let rules = "CHECK: one\nCHECK-NOT: bad\nCHECK: two";
        assert!(passes(rules, "bad one\ntwo bad"));
        assert!(!passes(rules, "one\nbad\ntwo"));
        assert!(!passes("CHECK: one\nCHECK-NOT: bad", "one\nbad"));
    }

    #[test]
    fn matches_dag_rules_in_any_order_without_overlap() {
        let rules = "CHECK-DAG: b\nCHECK-DAG: a\nCHECK: end";
        assert!(passes(rules, "a\nb\nend"));
        assert!(!passes("CHECK-DAG: ab\nCHECK-DAG: ab", "ab"));
        assert!(passes("CHECK-DAG: ab\nCHECK-DAG: ab", "ab ab"));
        // The `NOT` splits the groups, so `a` must come after `b`.
        let split = "CHECK-DAG: b\nCHECK-NOT: x\nCHECK-DAG: a";
        assert!(passes(split, "b\na"));
        assert!(!passes(split, "a\nb"));
        assert!(!passes(split, "b\nx\na"));
    }

    #[test]
    fn keeps_each_label_in_its_own_region() {
        let rules = "CHECK-LABEL: f\nCHECK: x\nCHECK-LABEL: g\nCHECK: y";
        assert!(passes(rules, "f\nx\ng\ny"));
        assert!(!passes(rules, "f\ng\nx\ny"));
        let not = "CHECK-LABEL: f\nCHECK-NOT: x\nCHECK-LABEL: g";
        assert!(passes(not, "f\ng\nx"));
        assert!(!passes(not, "f\nx\ng"));
    }

    #[test]
    fn counts_repeated_matches() {
        assert!(passes("CHECK-COUNT-2: a", "a\nb\na"));
        assert!(!passes("CHECK-COUNT-3: a", "a\nb\na"));
    }

    #[test]
    fn carries_variables_between_rules() {
        let rules = "CHECK: [[ID:%[0-9]+]] = add\nCHECK: use [[ID]]{{$}}";
        assert!(passes(rules, "%12 = add\nuse %1\nuse %12"));
        assert!(!passes(rules, "%12 = add\nuse %1\nuse %123"));
        assert!(passes("CHECK: [[A:[a-z]]][[A]]", "ab cc"));
        assert!(!passes("CHECK: [[UNKNOWN]]", "a"));
    }

    #[test]
    fn reads_a_block_inside_brackets() {
        assert!(passes(
            "// CHECK: a[[[X:[a-z]+]]] = [[X]];",
            "a[tid] = tid;"
        ));
        assert!(!passes("// CHECK: a[[[X:[a-z]+]]] = [[X]];", "a[tid] = a;"));
    }

    #[test]
    fn matches_line_breaks_as_space() {
        let rule = "// CHECK: struct S{{[[:space:]]*[{][[:space:]]*}}int x;";
        assert!(passes(rule, "// no\nstruct S\n{\n  int x;\n};"));
        assert!(!passes(
            "// CHECK: struct S{{.*}}int x;",
            "struct S\n{ int x;"
        ));
    }

    #[test]
    fn evaluates_numbers_and_lines() {
        assert!(passes("CHECK: a[[#N:]]\nCHECK: b[[#N+2]]", "a7\nb8\nb9"));
        assert!(passes("CHECK: [[#%X,N:]]\nCHECK: [[#N+1]]", "1F\n20"));
        assert!(passes(
            "CHECK: ([[# @LINE+1]])\nCHECK: ([[@LINE-1]])",
            "(2) (1)"
        ));
        assert!(passes("CHECK: x[[#]]y", "x12y"));
        assert!(passes("CHECK: [[#N: == 4]]\nCHECK: [[#N]]", "3 4 4"));
    }

    #[test]
    fn explains_a_mismatch() {
        let error = check("\n// CHECK: float value", "CHECK", "one\nint value\ntwo").unwrap_err();
        assert_eq!(error.rule_line, 2);
        assert_eq!(error.rule, "float value");
        assert!(
            error.context.contains(">    2 int value"),
            "{}",
            error.context
        );
    }
}
