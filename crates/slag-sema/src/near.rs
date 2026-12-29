//! What a name probably means that nothing declares.
//!
//! Somebody mistyped it, left out the variable that has a member with this name, or knows it from another language.

use crate::check::{Entry, Fx};
use crate::foreign;
use crate::meaning::{Use, Wanted};
use crate::tree::{Cand, NodeId, NodeKind};
use crate::world::*;
use slag_base::{Diag, List, Name, Span, Text, text};
use slag_ir::{Sym, TermId};

/// For how many wrong names of one body the right ones are searched.
///
/// A program can have thousands of wrong names among thousands of right ones, and to compare each with each would take too long.
const MOST_SEARCHES: u32 = 100;

/// How many variables are searched for a member.
const MOST_HOLDERS: usize = 256;

/// How many names that are spelled almost alike are looked up to see whether they fit.
const MOST_TRIES: usize = 16;

/// The namespaces of the library.
const OF_LIBRARY: [&str; 2] = ["linalg", "vk"];

impl Fx<'_> {
    /// Reports a name that nothing declares.
    pub(crate) fn undefined(&mut self, name: Name, span: Span, wanted: Wanted) -> Res<NodeId> {
        let n = self.error_node(span);
        if self.quiet || self.needs_values && self.is_in_unknown_type()? {
            return Ok(n);
        }
        let what = text!("the name '{}' is not declared", self.w.name(name));
        // An argument that a macro uses twice can have the extent of the expression around it.
        let d = Diag::error(30015, span, what).token(span);
        let d = self.say_what_is_meant(name, span, wanted, d)?;
        if d.help.is_empty() {
            self.undeclared.push((n, name, self.w.diags.len()));
        }
        self.report(d);
        Ok(n)
    }
    /// Says how to declare an argument that nothing declares, by the types that functions take there.
    pub(crate) fn say_how_to_declare(
        &mut self,
        n: NodeId,
        mut types: impl Iterator<Item = TermId>,
    ) {
        let Some((name, message)) = self.undeclared_name(n) else {
            return;
        };
        let Some(ty) = types.next().filter(|t| types.all(|other| other == *t)) else {
            return;
        };
        if ty.is_error() || self.w.terms.has_params(ty) {
            return;
        }
        let (name, shown) = (text!("{}", self.w.name(name)), self.show(ty));
        let help = match self.w.is_resource(ty) {
            true => text!("declare it outside of the functions, as in '{shown} {name};'"),
            false => text!("declare it with the type '{shown}', which this call takes here"),
        };
        let span = self.span(n);
        self.w.diags.help_at(message, span, help);
        self.undeclared.retain(|u| u.0 != n);
    }
    /// The name if nothing declares it, and the number of the message about it, which does not say yet what to do.
    pub(crate) fn undeclared_name(&self, n: NodeId) -> Option<(Name, usize)> {
        // The arguments of a call are the last expressions before it.
        let mut last = self.undeclared.iter().rev().take(MOST_TRIES);
        last.find(|u| u.0 == n)
            .map(|&(_, name, message)| (name, message))
    }
    /// Whether the name could be a member of a type around the code of which something could not be found, which has been reported there.
    ///
    /// Only code that runs may ask this. For what a declaration consists of, the types around it may still be open.
    fn is_in_unknown_type(&mut self) -> Res<bool> {
        let mut scope = self.scope;
        while !scope.is_none() {
            let kind = self.w.kind(scope);
            if kind.has_members() && kind != Kind::Block {
                let ty = self.w.this_type(scope)?;
                if ty.is_error() || self.w.has_unknown_bases(self.cx, ty)? {
                    return Ok(true);
                }
            }
            scope = self.w.syms[scope].parent;
        }
        Ok(false)
    }
    fn say_what_is_meant(&mut self, name: Name, span: Span, wanted: Wanted, d: Diag) -> Res<Diag> {
        let word = text!("{}", self.w.name(name));
        if let Some(block) = self.open_block(name) {
            let at = self.w.syms[block].span;
            return Ok(d
                .note(at, text!("'{word}' is only the name that the host sees"))
                .help(text!("write the members without it, or give the buffer a variable, as in 'cbuffer {word} {{ ... }} {word};'")));
        }
        if let Some((help, meant)) = foreign::explain(&word, wanted) {
            let d = d.help(help);
            return Ok(match meant {
                Some(meant) => d.fix(span, meant),
                None => d,
            });
        }
        if let Some(at) = self.ended(name, span) {
            let what =
                text!("this '{word}' is only known until the end of the block or loop around it");
            return Ok(d
                .note(at, what)
                .help(text!("declare '{word}' before that block")));
        }
        self.searches += 1;
        if self.searches > MOST_SEARCHES {
            return Ok(d);
        }
        if let Some(space) = self.namespace_with(name)? {
            let whole = text!("{space}.{word}");
            return Ok(d
                .help(text!(
                    "the namespace '{space}' has this name, so write '{whole}'"
                ))
                .fix(span, whole));
        }
        let meant = match &self.holders(name, wanted)?[..] {
            [] => self.similar(name, span, wanted)?,
            [one] => Some(text!("{one}.{word}")),
            [first, .., last] => {
                let what = text!("'{word}' is a member of '{first}' and also of '{last}'");
                return Ok(d.help(what));
            }
        };
        Ok(match meant {
            Some(meant) => d.help(text!("did you mean '{meant}'?")).fix(span, meant),
            None => d,
        })
    }
    /// A namespace that declares the name, although nothing here has opened it.
    fn namespace_with(&mut self, name: Name) -> Res<Option<Text>> {
        let from = self.w.units[self.unit].module;
        let mut spaces: List<Sym> = List::new();
        for m in [from].into_iter().chain(self.w.imported(from)) {
            let root = self.w.modules[m].root;
            spaces.extend_from_slice(self.w.children_of(root));
        }
        for m in self.w.libraries(from) {
            let root = self.w.modules[m].root;
            // Nobody has read the others, and a message is no reason to do so.
            for word in OF_LIBRARY {
                let space = self.w.names.add(word);
                spaces.extend_from_slice(self.w.declared(root, space));
            }
        }
        for s in spaces {
            if self.w.kind(s) != Kind::Namespace {
                continue;
            }
            for c in List::from(self.w.named_in(s, name)) {
                if self.w.is_visible(c, self.scope, self.unit)? {
                    return Ok(Some(text!("{}", self.w.sym_name(s))));
                }
            }
        }
        Ok(None)
    }
    /// A visible `cbuffer` or `tbuffer` that has a name and no variable.
    fn open_block(&self, name: Name) -> Option<Sym> {
        let mut scope = self.scope;
        while !scope.is_none() {
            let inside = self.w.children_of(scope).iter().copied();
            let is_it = |s: &Sym| self.w.syms[*s].name == name && self.w.is_open_block(*s);
            if let Some(s) = { inside }.find(is_it) {
                return Some(s);
            }
            scope = self.w.syms[scope].parent;
        }
        None
    }

    /// The visible variables with a member that has this name and could stand here, the nearest first.
    fn holders(&mut self, name: Name, wanted: Wanted) -> Res<List<Text>> {
        if matches!(wanted, Wanted::Type | Wanted::Generic) {
            return Ok(List::new());
        }
        let own = (0..self.names.len()).rev();
        let own = own
            .filter_map(|at| self.local_at(at))
            .map(|v| (v.name, v.ty));
        let mut near: List<(Name, TermId)> = own.take(MOST_HOLDERS).collect();
        let mut scope = self.scope;
        while !scope.is_none() {
            for s in List::from(self.w.children_of(scope)) {
                if near.len() == MOST_HOLDERS {
                    break;
                }
                let is_variable = match self.w.kind(s) {
                    Kind::Global => true,
                    Kind::Field | Kind::Bits => self.this.is_some(),
                    Kind::Block => !self.w.is_open_block(s),
                    _ => false,
                };
                if is_variable {
                    near.push((self.w.syms[s].name, self.w.type_of(s)?));
                }
            }
            scope = self.w.syms[scope].parent;
        }
        let mut found = List::new();
        for (i, &(n, ty)) in near.iter().enumerate() {
            let is_hidden = near[..i].iter().any(|b| b.0 == n);
            if !is_hidden && self.has_member(ty, name, wanted)? {
                found.push(text!("{}", self.w.name(n)));
            }
        }
        Ok(found)
    }
    fn has_member(&mut self, ty: TermId, name: Name, wanted: Wanted) -> Res<bool> {
        let ty = self.w.buffer_content(ty).unwrap_or(ty);
        let found = self.members(ty, None, name)?;
        // Every texture has the same methods, so a call without one says nothing about which is meant.
        let is_own = |c: &Cand| !self.w.comes_with_compiler(c.sym);
        let fits = |c: &Cand| match Use::of(self.w.kind(c.sym)) {
            Use::Function => wanted == Wanted::Called && is_own(c),
            Use::Value => wanted != Wanted::Called,
            Use::Type | Use::Scope => false,
        };
        Ok(found.iter().any(fits))
    }

    /// The visible name that differs least from this one by typing mistakes, and that can stand in its place.
    fn similar(&mut self, name: Name, span: Span, wanted: Wanted) -> Res<Option<Text>> {
        let mut near = self.near(name);
        // The sort keeps the order of those that differ equally, so the one further inside wins.
        near.sort_by_key(|n| n.0);
        for (_, n) in near.into_iter().take(MOST_TRIES) {
            if self.can_stand(n, span, wanted)? {
                return Ok(Some(text!("{}", self.w.name(n))));
            }
        }
        Ok(None)
    }
    /// All visible names that differ only a little, and by how much. Those from further inside come first.
    fn near(&self, name: Name) -> List<(usize, Name)> {
        let wanted = self.w.name(name);
        let mut found = List::new();
        let mut look = |n: Name| {
            if n.is_none() {
                return;
            }
            let t = self.w.name(n);
            // One mistake in a short name, two in a longer one.
            let limit = if wanted.len().min(t.len()) < 6 { 1 } else { 2 };
            found.extend(distance(wanted, t, limit).map(|d| (d, n)));
        };
        self.names.iter().rev().for_each(|&(n, _)| look(n));
        let mut s = self.scope;
        while !s.is_none() {
            for n in self.w.names_in(s) {
                look(n);
            }
            s = self.w.syms[s].parent;
        }
        let from = self.w.units[self.unit].module;
        for m in self
            .w
            .imported(from)
            .into_iter()
            .chain(self.w.libraries(from))
        {
            // The library has names for its own use, and nobody should learn those from a message.
            let is_own = self.w.modules[m].library && !wanted.starts_with('_');
            for n in self.w.names_in(self.w.modules[m].root) {
                if !is_own || !self.w.name(n).starts_with('_') {
                    look(n);
                }
            }
        }
        found
    }
    /// Whether a name that is visible at a place means something that fits there.
    fn can_stand(&mut self, name: Name, span: Span, wanted: Wanted) -> Res<bool> {
        let local = self.names.iter().rposition(|n| n.0 == name);
        let found = match local.map(|at| self.names[at].1) {
            Some(Entry::Local(_)) => {
                let v = local.and_then(|at| self.local_at(at));
                return Ok(v.is_some_and(|v| self.is_value_for(v.ty, wanted)));
            }
            Some(Entry::Twice(_)) => return Ok(false),
            Some(Entry::Type(..)) => Ok(Use::Type),
            Some(Entry::Sym(s)) => Ok(Use::of(self.w.kind(s))),
            None => match self.lookup(name, span)? {
                Ok(n) => match self.t.nodes[n].kind {
                    NodeKind::Type(_) => Ok(Use::Type),
                    _ => return Ok(self.is_value_for(self.ty(n), wanted)),
                },
                Err(cands) => Err(cands),
            },
        };
        let fits = |what: Use, is_own: bool| match wanted {
            Wanted::Type => what == Use::Type,
            // A function can be a value, but nobody means one of the library when a variable is missing.
            Wanted::Value | Wanted::Like(_) => {
                what == Use::Value || what == Use::Function && is_own
            }
            Wanted::Called | Wanted::Generic => matches!(what, Use::Function | Use::Type),
            Wanted::Any => true,
        };
        let cands = match found {
            Ok(what) => return Ok(fits(what, true)),
            Err(cands) => cands,
        };
        for c in cands {
            let is_own = !self.w.comes_with_compiler(c.sym);
            if fits(Use::of(self.w.kind(c.sym)), is_own)
                && self.w.is_visible(c.sym, self.scope, self.unit)?
            {
                return Ok(true);
            }
        }
        Ok(false)
    }
    /// Whether a variable of a type fits a place. Nobody can call a number.
    fn is_value_for(&self, ty: TermId, wanted: Wanted) -> bool {
        match wanted {
            Wanted::Type | Wanted::Generic => false,
            Wanted::Called => self.w.shape(ty).is_none(),
            Wanted::Value | Wanted::Like(_) | Wanted::Any => true,
        }
    }
}

/// The number of letters to change, add, drop or swap to turn one name into the other, if it is at most `limit`.
/// Capital letters in the wrong places are one mistake, however many there are.
///
/// The limit has to be small, because each mistake can be one of four kinds, and all of them are tried.
pub(crate) fn distance(a: &str, b: &str, limit: usize) -> Option<usize> {
    if a == b || a.is_empty() || b.is_empty() {
        return None;
    }
    // When every letter is another one, the names have nothing in common.
    let count =
        |limit, is_same| steps(a.as_bytes(), b.as_bytes(), limit, is_same).filter(|&n| n < a.len());
    count(limit, |x, y| x == y).or_else(|| {
        let letters = count(limit.checked_sub(1)?, u8::eq_ignore_ascii_case)?;
        Some(letters + 1)
    })
}

fn steps(a: &[u8], b: &[u8], limit: usize, is_same: fn(&u8, &u8) -> bool) -> Option<usize> {
    if a.len().abs_diff(b.len()) > limit {
        return None;
    }
    // Nothing is gained by a mistake at a letter that is right.
    let same = a.iter().zip(b).take_while(|(x, y)| is_same(x, y)).count();
    let (a, b) = (&a[same..], &b[same..]);
    if a.is_empty() && b.is_empty() {
        return Some(0);
    }
    let limit = limit.checked_sub(1)?;
    let behind = |i: usize, k: usize| steps(a.get(i..)?, b.get(k..)?, limit, is_same);
    let is_swap = matches!((a, b), ([p, q, ..], [r, s, ..]) if is_same(p, s) && is_same(q, r));
    let swap = if is_swap { behind(2, 2) } else { None };
    let ways = [behind(1, 1), behind(1, 0), behind(0, 1), swap];
    ways.into_iter().flatten().min().map(|n| n + 1)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn names_with_one_mistake_are_near() {
        assert_eq!(distance("lenght", "length", 2), Some(1));
        assert_eq!(distance("colour", "color", 2), Some(1));
        assert_eq!(distance("a", "b", 2), None);
        assert_eq!(distance("position", "normal", 2), None);
        assert_eq!(distance("position", "psoitin", 2), Some(2));
        assert_eq!(distance("position", "psoitin", 1), None);
        assert_eq!(distance("abc", "bca", 2), Some(2));
        assert_eq!(distance("abc", "abcde", 2), Some(2));
        assert_eq!(distance("ab", "", 2), None);
    }

    #[test]
    fn wrong_capitals_are_one_mistake() {
        assert_eq!(distance("T", "t", 1), Some(1));
        assert_eq!(distance("NumThreads", "numthreads", 1), Some(1));
        assert_eq!(distance("NumThread", "numthreads", 2), Some(2));
        assert_eq!(distance("NumThread", "numthreads", 1), None);
    }
}
