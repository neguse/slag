//! The orders in which the pairs of an `OpPhi` can be written.
//!
//! Each pair names a value and the block that brings it, so their order says nothing.
//! It depends on the order in which a compiler has visited the blocks.

/// More pairs have too many orders to try all of them.
const MOST_PAIRS: usize = 6;

/// Returns the rule in all other orders, or nothing when it does not ask for at least two pairs.
pub fn other_orders(rule: &str) -> Vec<String> {
    let mut words = split(rule);
    let Some(at) = words.iter().position(|word| word == "OpPhi") else {
        return Vec::new();
    };
    // The first word behind the instruction is the type.
    let first = at + 2;
    // What follows the last name without a space does not belong to it.
    let Some(tail) = words
        .last_mut()
        .and_then(|word| {
            let cut = word.find("{{$}}").or_else(|| word.find("{{( |$)}}"));
            cut.map(|cut| word.split_off(cut))
        })
        .or(Some(String::new()))
    else {
        return Vec::new();
    };
    let pairs: Vec<&[String]> = words.get(first..).unwrap_or_default().chunks(2).collect();
    let is_whole = pairs.iter().all(|pair| pair.len() == 2);
    if !is_whole || !(2..=MOST_PAIRS).contains(&pairs.len()) {
        return Vec::new();
    }
    let mut orders = Vec::new();
    let mut order: Vec<usize> = (0..pairs.len()).collect();
    while next_order(&mut order) {
        let moved = order.iter().flat_map(|&index| pairs[index].iter());
        let all: Vec<&str> = words[..first]
            .iter()
            .chain(moved)
            .map(String::as_str)
            .collect();
        orders.push(all.join(" ") + &tail);
    }
    orders
}

/// Splits at the spaces outside of `{{...}}` and `[[...]]`.
fn split(rule: &str) -> Vec<String> {
    let mut words = vec![String::new()];
    let mut rest = rule;
    while let Some(first) = rest.chars().next() {
        let block = [("{{", "}}"), ("[[", "]]")]
            .into_iter()
            .find_map(|(open, close)| {
                let inside = rest.strip_prefix(open)?;
                let mut end = inside.find(close)? + open.len() + close.len();
                // A class such as `[^ ]` can end right before the block does.
                while rest[end..].starts_with(&close[..1]) {
                    end += 1;
                }
                Some(end)
            });
        let length = block.unwrap_or(first.len_utf8());
        match (first, block) {
            (' ', None) => words.push(String::new()),
            _ => words
                .last_mut()
                .expect("there is a word")
                .push_str(&rest[..length]),
        }
        rest = &rest[length..];
    }
    words
}

/// Moves on to the next order of the numbers, and returns false after the last one.
fn next_order(order: &mut [usize]) -> bool {
    let Some(at) = (1..order.len()).rev().find(|&at| order[at - 1] < order[at]) else {
        return false;
    };
    let larger = (at..order.len())
        .rev()
        .find(|&other| order[other] > order[at - 1]);
    order.swap(at - 1, larger.unwrap_or(at));
    order[at..].reverse();
    true
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pairs_stay_together() {
        assert_eq!(
            other_orders("= OpPhi %int %a %1 %b %2"),
            ["= OpPhi %int %b %2 %a %1"]
        );
        let rule = "%[[X:[^ ]+]] = OpPhi %uint %[[A:[^ ]+]] %[[B]] %uint_0 %[[C]]{{( |$)}}";
        let other = "%[[X:[^ ]+]] = OpPhi %uint %uint_0 %[[C]] %[[A:[^ ]+]] %[[B]]{{( |$)}}";
        assert_eq!(other_orders(rule), [other]);
        assert_eq!(other_orders("OpPhi %t %a %1 %b %2 %c %3").len(), 5);
    }

    #[test]
    fn open_rules_have_one_order() {
        for rule in [
            "OpPhi %uint",
            "OpPhi %uint %a %1",
            "OpPhi %t {{.*}} %a",
            "OpSelect %a %b %c %d",
        ] {
            assert!(other_orders(rule).is_empty(), "{rule}");
        }
    }
}
