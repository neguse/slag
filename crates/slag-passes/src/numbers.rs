//! Tells values with the same semantic apart by their numbers.
//!
//! Where a target or its host finds a value by its semantic, no other value that goes the same way may have it.
//! The source can still ask for that by accident, because a struct with a semantic numbers all values in it.

use slag_base::{List, Loc, Map, Name, Names, Set, Span, Text, text};
use slag_ir::*;

/// A value that goes from one stage to another, as messages show it.
#[derive(Clone)]
pub struct Passed {
    pub name: Text,
    /// Where it is declared. `NONE` for a result, and for a part of what is declared.
    pub at: Span,
}

impl Passed {
    pub fn new(name: &str, at: Span) -> Passed {
        let name = name.into();
        Passed { name, at }
    }
}

/// The semantics of the values that go the same way, such as those of one vertex.
#[derive(Default)]
pub struct Numbers {
    /// The numbers that the source writes, each with the first value that has it.
    written: Map<(Name, u32), Passed>,
    owners: List<Owner>,
    /// Which owner has a number.
    taken: Map<(Name, u32), usize>,
    reported: Set<Name>,
}

struct Owner {
    value: Passed,
    from: u32,
    count: u32,
}

/// Another value has the number that a value asks for.
pub struct Clash {
    pub number: u32,
    pub other: Passed,
    /// The first number of the other value and how many it has. A value that comes later is only known by its first number.
    pub range: (u32, u32),
}

/// The place of a declaration that may have none.
pub fn declared(loc: Loc) -> Span {
    match loc {
        Loc::NONE => Span::NONE,
        loc => Span::at(loc, 1),
    }
}

/// Semantics are the same whether their letters are large or small.
///
/// Metal does tell letters apart, so all stages have to spell a name in one way. This is the way of upstream.
pub fn common(names: &mut Names, semantic: Name) -> Name {
    let text = names.get(semantic);
    if !text.contains(|c: char| c.is_ascii_lowercase()) {
        return semantic;
    }
    let mut upper = Text::new();
    for c in text.chars() {
        upper.push(c.to_ascii_uppercase());
    }
    names.add(&upper)
}

impl Numbers {
    /// Notes what the source writes below a parameter or a result. This comes before any value takes its number.
    pub fn note_written(
        &mut self,
        m: &Module<Mono>,
        names: &mut Names,
        value: Passed,
        ty: TypeId,
        io: Option<Io>,
    ) {
        // A struct writes the same numbers wherever it stands, and structs that contain another one twice would double the work.
        let mut seen: Set<TypeId> = Set::new();
        let mut open: List<(Passed, TypeId, Option<Io>)> = List::from([(value, ty, io)]);
        while let Some((value, ty, io)) = open.pop() {
            if let Some(io) = io.filter(|io| !names.get(io.semantic).is_empty()) {
                // The numbers of what is below follow from this one.
                let key = (common(names, io.semantic), io.index);
                self.written.get_or_insert_with(key, || value);
                continue;
            }
            match m.types.get(ty) {
                Type::Struct(d) if seen.insert(ty) => {
                    let fields = m.structs[d].fields.iter().rev();
                    let part = |f: &Field| {
                        let name = text!("{}.{}", value.name, names.get(f.name));
                        Passed::new(&name, declared(f.loc))
                    };
                    open.extend(fields.map(|f| (part(f), f.ty, f.io)));
                }
                Type::Array { elem, .. } => open.push((value, elem, None)),
                _ => {}
            }
        }
    }
    /// Gives a value `count` numbers in a row, from `from` on or from the next one with enough free numbers behind it.
    ///
    /// What the source writes goes before what only follows from it, wherever it stands.
    /// Of several clashes for one semantic only the first is told, because one change of the source settles them.
    pub fn take(
        &mut self,
        semantic: Name,
        from: u32,
        count: u32,
        is_written: bool,
        value: Passed,
    ) -> (u32, Option<Clash>) {
        let mut at = from;
        let mut clash = None;
        while let Some(c) = self.last_clash(semantic, at, count, is_written && at == from) {
            let next = c.number.checked_add(1);
            clash.get_or_insert(c);
            match next {
                Some(next) => at = next,
                None => break,
            }
        }
        for n in row(at, count) {
            self.taken.insert((semantic, n), self.owners.len());
        }
        self.owners.push(Owner {
            value,
            from: at,
            count,
        });
        let is_told = clash.is_some() && !self.reported.insert(semantic);
        (at, clash.filter(|_| !is_told))
    }
    /// The last of these numbers that is not free, so that the search can go on behind it.
    fn last_clash(&self, semantic: Name, from: u32, count: u32, is_written: bool) -> Option<Clash> {
        row(from, count).rev().find_map(|n| {
            if let Some(&k) = self.taken.get(&(semantic, n)) {
                let o = &self.owners[k];
                return Some(Clash {
                    number: n,
                    other: o.value.clone(),
                    range: (o.from, o.count),
                });
            }
            let other = self.written.get(&(semantic, n))?;
            (!is_written || n != from).then(|| Clash {
                number: n,
                other: other.clone(),
                range: (n, 1),
            })
        })
    }
}

/// The numbers of a value. No target has room for a value with more than these, so the rest does not have to be compared.
fn row(from: u32, count: u32) -> core::ops::Range<u32> {
    const MOST: u32 = 64;
    from..from.saturating_add(count.min(MOST))
}
