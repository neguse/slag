//! Types whose parts never end, because a struct contains itself.
//!
//! Whatever walks over the parts of a type asks here first. Otherwise it would never come to an end.

use crate::world::*;
use slag_base::{Diag, List, Map, list, text};
use slag_ir::{ListId, Sym, Term, TermId};

/// How many types may lie in each other. Upstream has the same limit.
///
/// A generic struct can contain itself with other arguments each time, so that no type ever comes twice.
const MAX_NESTED: usize = 128;

/// A type on the way from the outermost one to the one that is being looked at.
struct Level {
    ty: TermId,
    /// The field or base that led here.
    by: Sym,
    /// The parts, each with the declaration in a struct that has it.
    parts: List<(Sym, TermId)>,
    next: usize,
    /// How many types lie in each other in the parts so far.
    height: usize,
    /// The field whose type has grown too large to be written down.
    too_large: Option<Sym>,
}

/// How a walk over the parts of a type failed to end.
enum Endless {
    /// This field or base leads back to a type that contains it, which has this place on the way.
    Back(Sym, usize),
    /// The types are different down to this field, where the limit is reached.
    Down(Sym),
    /// It has come to a type that has been reported.
    Known,
}

impl World {
    /// Whether the parts of a type never end or lie in each other too deeply. Then an error has been reported.
    pub fn is_endless(&mut self, t: TermId) -> Res<bool> {
        if let Some(known) = self.nesting.get(&t) {
            return Ok(known.is_none());
        }
        let Some((path, found)) = self.walk_parts(t, false)? else {
            return Ok(false);
        };
        self.report_endless(&path, found)?;
        Ok(true)
    }
    /// Reports a struct that contains itself, also when nothing uses it.
    ///
    /// Upstream looks into a generic struct only when something uses it, and accepts programs that never do.
    pub(crate) fn check_cycle(&mut self, s: Sym) -> Res<()> {
        let t = self.self_ref(s)?;
        if self.nesting.contains_key(&t) {
            return Ok(());
        }
        if let Some((path, found)) = self.walk_parts(t, false)?
            && path.iter().all(|l| self.declares_plainly(l.ty))
            && !path
                .iter()
                .any(|l| self.head(l.ty).is_some_and(|h| self.is_in_circle(h.0)))
        {
            self.report_endless(&path, found)?;
        }
        Ok(())
    }
    /// Whether a type is no struct with generic arguments.
    fn declares_plainly(&self, t: TermId) -> bool {
        let Term::Ref { sym, args } = self.terms.get(t) else {
            return true;
        };
        args == ListId::EMPTY || self.kind(sym) != Kind::Struct || self.magic.contains_key(&sym)
    }
    /// Reports a structured buffer whose elements contain structured buffers of the same elements.
    pub(crate) fn check_elements(&mut self, s: Sym, t: TermId) -> Res<()> {
        let buffer = self.innermost(t);
        let Term::Ref { sym, args } = self.terms.get(buffer) else {
            return Ok(());
        };
        let word = self.magic.get(&sym).map_or("", |&m| self.name(m));
        if !word.starts_with("structured") {
            return Ok(());
        }
        let elem = self.terms.list(args)[0];
        if self.is_endless(elem)? || self.walk_parts(elem, true)?.is_none() {
            return Ok(());
        }
        let elem = self.show(elem);
        let (name, span) = (self.sym_name(s), self.syms[s].span);
        self.diags.push(
            Diag::error(
                38205,
                span,
                text!("the elements of '{name}' contain structured buffers of '{elem}' again"),
            )
            .help("store the number of the first element in a buffer instead of the buffer"),
        );
        Ok(())
    }
    /// Goes through all parts of a type. When they do not end, gives the way to where that was found.
    fn walk_parts(&mut self, t: TermId, into_buffers: bool) -> Res<Option<(List<Level>, Endless)>> {
        let reads = self.partial_reads;
        let mut path = list![self.level_at(Sym::NONE, t, into_buffers)?];
        let mut heights: Map<TermId, usize> = Map::new();
        while let Some(top) = path.last_mut() {
            let Some(&(field, part)) = top.parts.get(top.next) else {
                // Only what has parts is a level, whoever asks first.
                let height = match top.parts.is_empty() {
                    true => 0,
                    false => top.height + 1,
                };
                heights.insert(top.ty, height);
                path.pop();
                if let Some(outer) = path.last_mut() {
                    outer.height = outer.height.max(height);
                }
                continue;
            };
            top.next += 1;
            self.meter.work(1);
            let known = match heights.get(&part) {
                Some(&h) => Some(Some(h)),
                None if into_buffers => None,
                None => self.nesting.get(&part).copied(),
            };
            if let Some(known) = known {
                let Some(height) = known else {
                    return Ok(Some((path, Endless::Known)));
                };
                if path.len() + height > MAX_NESTED {
                    return Ok(Some((path, Endless::Down(field))));
                }
                if let Some(top) = path.last_mut() {
                    top.height = top.height.max(height);
                }
                continue;
            }
            if let Some(start) = path.iter().position(|l| l.ty == part) {
                return Ok(Some((path, Endless::Back(field, start))));
            }
            let level = self.level_at(field, part, into_buffers)?;
            if level.parts.is_empty() {
                continue;
            }
            let end = match path.len() {
                MAX_NESTED => Some(field),
                _ => level.too_large,
            };
            path.push(level);
            if let Some(field) = end {
                return Ok(Some((path, Endless::Down(field))));
            }
        }
        if !into_buffers && (self.partial_reads == reads || self.is_at_rest()) {
            for (&t, &height) in heights.iter() {
                self.nesting.insert(t, Some(height));
            }
        }
        Ok(None)
    }
    /// The types of which a value of this type consists. `by` stands for the parts of a type that is no struct.
    fn level_at(&mut self, by: Sym, ty: TermId, into_buffers: bool) -> Res<Level> {
        let mut parts: List<(Sym, TermId)> = List::new();
        let mut too_large = None;
        if let Some((elem, _)) = self.as_array(ty) {
            parts.push((by, elem));
        } else if let Some(inner) = self.optional_content(ty) {
            parts.push((by, inner));
        } else if let Term::Pack(items) = self.terms.get(ty) {
            parts.extend(self.terms.list(items).iter().map(|&t| (by, t)));
        } else if let Term::Ref { sym, args } = self.terms.get(ty) {
            let word = self.magic.get(&sym).map_or("", |&m| self.name(m));
            let args_of = List::from(self.terms.list(args));
            match word.split(' ').next().unwrap_or("") {
                "" | "pair" if self.kind(sym) == Kind::Struct => {
                    let base = self.struct_base(sym)?;
                    for f in base.into_iter().chain(self.fields_of(sym)?) {
                        let t = self.type_of(f)?;
                        parts.push((f, self.fill(t, args)?));
                        if self.terms.take_too_high() {
                            too_large = too_large.or(Some(f));
                        }
                    }
                }
                "tuple" => parts.push((by, args_of[0])),
                // Only numbers can be in them, which is checked where such a value is used. Until then everything goes through its parts.
                "vector" | "matrix" if args_of[0].as_scalar().is_none() => {
                    parts.push((by, args_of[0]));
                }
                "structured" if into_buffers => parts.push((by, args_of[0])),
                // Whether there is a value may depend on the arguments, and then this is asked again for them.
                "conditional" if self.terms.as_int(args_of[1]) == Some(1) => {
                    parts.push((by, args_of[0]));
                }
                _ => {}
            }
        }
        Ok(Level {
            ty,
            by,
            parts,
            next: 0,
            height: 0,
            too_large,
        })
    }
    /// Reports what was found once for all types on the way there.
    fn report_endless(&mut self, path: &[Level], found: Endless) -> Res<()> {
        for l in path {
            self.nesting.insert(l.ty, None);
        }
        let is_down = matches!(found, Endless::Down(_));
        for l in path.iter().filter(|_| is_down) {
            if let Some((s, _)) = self.head_read(l.ty)
                && self.has_too_many_above(s)?
            {
                return Ok(());
            }
        }
        let last = match found {
            Endless::Known => return Ok(()),
            Endless::Down(field) => field,
            Endless::Back(field, start) => {
                // Upstream finds a cycle with generic structs later than others, and then it names the struct before the last one.
                let circle = &path[start..];
                let owner = self.syms[field].parent;
                let last = circle
                    .iter()
                    .rposition(|l| self.head_read(l.ty).is_some_and(|(s, _)| s == owner));
                match last {
                    Some(i) if i > 0 && !circle.iter().all(|l| self.declares_plainly(l.ty)) => {
                        circle[i].by
                    }
                    _ => field,
                }
            }
        };
        // A struct of the library may lie in between, where nobody could change anything.
        let fields = path.iter().map(|l| l.by).chain([last]).rev();
        let written = fields.filter(|&f| !f.is_none() && !self.has(f, flag::LIBRARY));
        // It is easier to move a field than to give up a base.
        let is_base = |f: Sym| is_down && self.kind(f) == Kind::Base;
        let field = written.min_by_key(|&f| is_base(f)).unwrap_or(last);
        let is_base = is_base(field);
        let owner = self.syms[field].parent;
        if self.circles.contains(&owner) {
            return Ok(());
        }
        if self.has(owner, flag::MADE) {
            // The differential type of such a struct has the same parts, and only the struct is written in the program.
            let written = self.self_ref(self.syms[owner].parent)?;
            if self.nesting.get(&written) == Some(&None) {
                return Ok(());
            }
        }
        if is_base {
            let what = text!(
                "what '{}' inherits is nested too deeply",
                self.name(self.syms[owner].name)
            );
            let d = Diag::error(39997, self.syms[field].span, what);
            self.settled.push(d.help(text!(
                "types may lie in each other {MAX_NESTED} levels deep"
            )));
            return Ok(());
        }
        let place = &self.syms[field];
        let owner = &self.syms[place.parent];
        let (name, inside) = (self.name(place.name), self.name(owner.name));
        let at = self.sources.first_word(self.type_place(field));
        let is_owner = |l: &&Level| matches!(self.terms.get(l.ty), Term::Ref { sym, .. } if sym == place.parent);
        let d = match found {
            Endless::Down(_) if path.iter().filter(is_owner).count() < 2 => {
                Diag::error(39997, place.span, text!("the type of '{name}' is nested too deeply"))
            }
            Endless::Down(_) => Diag::error(
                39997,
                place.span,
                text!("the type of '{name}' contains '{inside}' with other arguments, and so on without an end"),
            ),
            _ => Diag::error(
                41001,
                owner.span,
                text!("a value of '{inside}' would contain another one of the same type, and so on without an end"),
            )
            .label(place.span, "this leads back to the type that contains it"),
        };
        let d = match found {
            Endless::Down(_) => d.label(at, "this is the type").help(text!(
                "types may lie in each other {MAX_NESTED} levels deep"
            )),
            _ => d.help(
                "store the number of an element in a buffer or an array instead of the value",
            ),
        };
        // A calculation that starts again forgets its messages, but this one is never made a second time.
        self.settled.push(d);
        Ok(())
    }
}
