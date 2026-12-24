//! Accepts a rule in the spelling of another compiler.
//!
//! The rules of upstream's tests were copied from its own output, with its spaces, its extra parentheses, and its literals.
//! None of these can change what a program means, so a rule that fails as it is written gets a second try in which they may differ.
//! The second try accepts everything that the first one accepts, so it also makes rules that forbid something stricter.
//!
//! - Spaces are optional, except where they keep two words or two operators apart.
//! - Parentheses in the rule are optional around one operand, such as a name or a call, and around a whole argument or a whole value. Where they decide the order of two operators they stay necessary.
//! - An integer literal is the same as a suffix, as a conversion, or bare, as long as its sign stays. As an index its sign does not matter either.

use crate::regex::Node;

/// Turns the exact form of a rule into the tolerant one.
pub fn loosen(nodes: Vec<Node>) -> Node {
    let mut items = Vec::new();
    for node in nodes {
        flatten(node, &mut items);
    }
    let optional = extra_parentheses(&items);
    let mut result = Vec::new();
    let mut at = 0;
    while at < items.len() {
        if let Some((node, end)) = literal(&items, at) {
            result.push(node);
            at = end;
        } else if items[at] == Node::Byte(b' ') {
            // The space is written by `gap`, which sees both of its neighbours.
            at += 1;
            continue;
        } else {
            let item = items[at].clone();
            result.push(match optional[at] {
                true => Node::Repeat(Box::new(item), 0, Some(1)),
                false => item,
            });
            at += 1;
        }
        result.extend(gap(&items, at));
    }
    let leading = matches!(items.first(), Some(Node::Byte(b' ')));
    if leading {
        result.splice(0..0, gap(&items, 0));
    }
    Node::Cat(result)
}

fn flatten(node: Node, items: &mut Vec<Node>) {
    match node {
        Node::Cat(parts) => parts.into_iter().for_each(|part| flatten(part, items)),
        other => items.push(other),
    }
}

fn byte(item: Option<&Node>) -> Option<u8> {
    match item {
        Some(Node::Byte(byte)) => Some(*byte),
        _ => None,
    }
}

fn is_word_byte(byte: u8) -> bool {
    byte.is_ascii_alphanumeric() || byte == b'_'
}

/// Returns true if the item can only match parts of a name or a number.
fn is_word(item: &Node) -> bool {
    match item {
        Node::Byte(byte) => is_word_byte(*byte),
        Node::Set(_) => (0..=255u8).all(|byte| !item.accepts(byte) || is_word_byte(byte)),
        Node::Cat(parts) | Node::Alt(parts) => parts.iter().all(is_word),
        Node::Repeat(inner, ..) | Node::Capture(_, inner) => is_word(inner),
        // A captured name was a word when it was captured, or its own rule already told more.
        Node::Backref(_) => true,
        Node::LineStart | Node::LineEnd | Node::WordBoundary | Node::NumberEnd => false,
    }
}

/// Finds the next item from `at` on that is not a space.
fn next_solid(items: &[Node], at: usize) -> Option<usize> {
    (at..items.len()).find(|&index| items[index] != Node::Byte(b' '))
}

fn previous_solid(items: &[Node], at: usize) -> Option<usize> {
    (0..at)
        .rev()
        .find(|&index| items[index] != Node::Byte(b' '))
}

/// Describes the space between the item before `at` and the next one.
fn gap(items: &[Node], at: usize) -> Option<Node> {
    let space = || Node::Byte(b' ');
    let optional = || Node::Repeat(Box::new(space()), 0, Some(1));
    let has_space = items.get(at) == Some(&space());
    let before = previous_solid(items, at).map(|index| &items[index]);
    let after = next_solid(items, at).map(|index| &items[index]);
    let is_needed = match (before, after) {
        (Some(before), Some(after)) => match (byte(Some(before)), byte(Some(after))) {
            (Some(a), Some(b)) => (is_word_byte(a) && is_word_byte(b)) || is_one_token(a, b),
            // An expression of the rule may match anything, so only the other side can tell.
            (Some(a), None) => is_word_byte(a),
            (None, Some(b)) => is_word_byte(b),
            (None, None) => true,
        },
        (Some(end), None) | (None, Some(end)) => is_word(end) || byte(Some(end)).is_none(),
        (None, None) => true,
    };
    match (has_space, is_needed) {
        (true, true) => Some(space()),
        // A sign before a name belongs to the name, as in `%id` and `"text"`.
        (false, false) if !byte(before).is_some_and(|byte| b"%\"@#.\\".contains(&byte)) => {
            after.is_some().then(optional)
        }
        (true, false) => Some(optional()),
        _ => None,
    }
}

/// Returns true if the two signs mean something else when nothing separates them.
fn is_one_token(a: u8, b: u8) -> bool {
    match (a, b) {
        (b'+' | b'-' | b'&' | b'|' | b'<' | b':' | b'/' | b'=', _) if a == b => true,
        (_, b'=') => b"=!<>+-*/%&|^".contains(&a),
        (b'-', b'>') | (b'/', b'*') | (b'*', b'/') => true,
        _ => false,
    }
}

/// Finds the bracket that closes the one at `open`.
fn closing(items: &[Node], open: usize) -> Option<usize> {
    let mut depth = 0usize;
    for (index, item) in items.iter().enumerate().skip(open) {
        match byte(Some(item)) {
            Some(b'(' | b'[' | b'{') => depth += 1,
            Some(b')' | b']' | b'}') => {
                depth = depth.checked_sub(1)?;
                if depth == 0 {
                    return Some(index);
                }
            }
            _ => {}
        }
    }
    None
}

/// Marks the parentheses that do not change the order of the operators.
fn extra_parentheses(items: &[Node]) -> Vec<bool> {
    let mut extra = vec![false; items.len()];
    for open in 0..items.len() {
        if byte(items.get(open)) != Some(b'(') {
            continue;
        }
        let (Some(close), Some(before)) = (closing(items, open), previous_solid(items, open))
        else {
            continue;
        };
        let content = &items[open + 1..close];
        let after = next_solid(items, close + 1);
        let is_return = ends_with(&items[..=before], "return");
        let sign = byte(items.get(before));
        // After a name the parentheses hold arguments, and after `>` they hold those of a constructor.
        let is_call = !is_return
            && match sign {
                Some(sign) => {
                    is_word_byte(sign)
                        || b")]\"".contains(&sign)
                        || (sign == b'>' && before + 1 == open)
                }
                None => true,
            };
        if is_call || content.is_empty() {
            continue;
        }
        let ends = byte(after.map(|index| &items[index]));
        let is_assigned = sign == Some(b'=')
            && !byte(before.checked_sub(1).map(|index| &items[index]))
                .is_some_and(|byte| b"=!<>".contains(&byte));
        let starts_value =
            is_return || is_assigned || sign.is_some_and(|sign| b"(,[{".contains(&sign));
        let is_whole = starts_value
            && ends.is_some_and(|sign| b"),;]}".contains(&sign))
            && !has_comma(content);
        // `(int)x` is a conversion, so something has to end the operand.
        let ends_operand = ends.is_some_and(|sign| !is_word_byte(sign) && !b"(\"".contains(&sign));
        if is_whole || (ends_operand && is_operand(content)) {
            extra[open] = true;
            extra[close] = true;
        }
    }
    extra
}

fn ends_with(items: &[Node], word: &str) -> bool {
    let start = items.len().checked_sub(word.len());
    start.is_some_and(|start| {
        let same = items[start..].iter().zip(word.bytes());
        same.into_iter()
            .all(|(item, wanted)| byte(Some(item)) == Some(wanted))
            && (start == 0 || !is_word(&items[start - 1]))
    })
}

fn has_comma(items: &[Node]) -> bool {
    let mut at = 0;
    while at < items.len() {
        match byte(items.get(at)) {
            Some(b',') => return true,
            Some(b'(' | b'[' | b'{') => at = closing(items, at).unwrap_or(at),
            _ => {}
        }
        at += 1;
    }
    false
}

/// Returns true for a name, a call, a member, or an element, which no operator can split.
fn is_operand(items: &[Node]) -> bool {
    let mut at = 0;
    while at < items.len() {
        match byte(items.get(at)) {
            Some(b'.') if at > 0 => at += 1,
            Some(b'(' | b'[') if at > 0 => match closing(items, at) {
                Some(end) => at = end + 1,
                None => return false,
            },
            Some(b'<') if at > 0 => {
                let is_type =
                    |item: &Node| is_word(item) || matches!(byte(Some(item)), Some(b',' | b' '));
                let end = (at + 1..items.len()).find(|&index| !is_type(&items[index]));
                match end {
                    Some(end) if byte(items.get(end)) == Some(b'>') => at = end + 1,
                    _ => return false,
                }
            }
            _ if is_word(&items[at]) => at += 1,
            _ => return false,
        }
    }
    !items.is_empty()
}

/// Reads an integer literal at `at`, and returns its other spellings and its end.
fn literal(items: &[Node], at: usize) -> Option<(Node, usize)> {
    let text: Vec<u8> = items[at..]
        .iter()
        .map_while(|item| byte(Some(item)))
        .collect();
    let is_free = at == 0 || !(is_word(&items[at - 1]) || byte(items.get(at - 1)) == Some(b'.'));
    if !is_free {
        return None;
    }
    let (is_signed, digits, length) = read_literal(&text)?;
    // More text may follow the number inside of an expression of the rule.
    let next = items.get(at + length);
    if next.is_some_and(|item| is_word(item) || matches!(byte(Some(item)), Some(b'.')))
        || (next.is_some() && byte(next).is_none())
    {
        return None;
    }
    let before = previous_solid(items, at).and_then(|index| byte(items.get(index)));
    let after = next_solid(items, at + length).and_then(|index| byte(items.get(index)));
    let is_index = before == Some(b'[') && after == Some(b']');
    let mut forms = Vec::new();
    if is_signed || is_index {
        forms.extend([
            format!("int({digits})"),
            format!("i32({digits})"),
            format!("{digits}L"),
            digits.clone(),
        ]);
    }
    if !is_signed || is_index {
        forms.extend([
            format!("uint({digits})"),
            format!("u32({digits})"),
            format!("{digits}U"),
            format!("{digits}u"),
        ]);
    }
    let form = |text: &String| {
        let mut nodes: Vec<Node> = text.bytes().map(Node::Byte).collect();
        if !text.ends_with(')') {
            nodes.push(Node::NumberEnd);
        }
        Node::Cat(nodes)
    };
    Some((Node::Alt(forms.iter().map(form).collect()), at + length))
}

/// Returns the sign, the digits, and the length of an integer literal at the start of `text`.
fn read_literal(text: &[u8]) -> Option<(bool, String, usize)> {
    let digits = |from: usize| {
        let count = text[from..]
            .iter()
            .take_while(|byte| byte.is_ascii_digit())
            .count();
        (count > 0).then(|| {
            (
                String::from_utf8_lossy(&text[from..from + count]).into_owned(),
                from + count,
            )
        })
    };
    for (name, is_signed) in [
        ("int(", true),
        ("i32(", true),
        ("uint(", false),
        ("u32(", false),
    ] {
        if text.starts_with(name.as_bytes()) {
            let (number, end) = digits(name.len())?;
            return (text.get(end) == Some(&b')')).then_some((is_signed, number, end + 1));
        }
    }
    let (number, end) = digits(0)?;
    let suffix = text[end..]
        .iter()
        .take_while(|&&byte| is_word_byte(byte))
        .count();
    match &text[end..end + suffix] {
        b"" | b"L" => Some((true, number, end + suffix)),
        b"U" | b"u" => Some((false, number, end + suffix)),
        _ => None,
    }
}
