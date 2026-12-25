//! Finds references to objects that code uses before it has set them.
//!
//! A reference always leads to an object, so a variable, an `out` parameter or a value under construction
//! needs one on every way through the function before something reads it.
//! The question is which ways there are, not which values: a condition counts only when it is a constant.

use crate::body::{BORROWED, GenericFunc, callee_of, passes};
use crate::demand::Demand;
use crate::lost::Write;
use slag_base::{Diag, Id, List, Loc, Map, Set, Span, Table, Text, id, list, text};
use slag_ir::*;
use slag_sema::{Kind, Res, World};

/// More parts than this are not followed in one function, because structs can contain each other very often.
const MOST_PARTS: usize = 1 << 12;

/// What the check needs to know about a function besides its code.
#[derive(Clone, Default, Debug)]
pub struct Outline {
    /// The address of the struct that a constructor makes, or the reference to the object.
    pub this: Option<ValueId>,
    /// The instructions that leave the function. A constructor uses `this` there without reading it.
    pub exits: List<Exit>,
    /// Where the function ends without a `return`.
    pub end: Loc,
    /// The function is a constructor of a struct, and it is known which struct that is.
    pub makes_struct: bool,
    pub told: Told,
}

/// Places in the source that say more than those of the instructions, which are often those of whole statements.
#[derive(Clone, Default, Debug)]
pub struct Told {
    /// Where the code uses a value that it has read.
    pub uses: Map<ValueId, Loc>,
    /// Where the code names the variable of which it has read a part.
    pub names: Map<ValueId, Loc>,
    /// The variables that can be reached before they have a value.
    pub unset: List<Unset>,
    /// Some parameters have no value at the start.
    pub has_outs: bool,
    /// The variables outside of the function that have no value until some function sets them.
    pub globals: Set<Sym>,
    /// Values that are only read because a part of them is about to be written.
    pub kept: Set<ValueId>,
    /// Handles that lead to nothing yet, as a `HitObject` that has only been declared.
    pub empty: Set<ValueId>,
    /// The branches whose condition depends on a constant that is declared outside of functions.
    /// Such a declaration is there to be changed, so both sides count.
    pub named: Set<InstId>,
    /// The arguments that have to be constants.
    pub demands: List<Demand>,
    pub writes: List<Write>,
}

/// A variable without a value.
#[derive(Clone, Copy, Debug)]
pub struct Unset {
    /// The address of the variable, or the empty handle that it stands for.
    pub variable: ValueId,
    pub declared: Span,
    /// The code can use the variable without running its declaration, as in another `case`.
    pub is_passed: bool,
}

impl Told {
    pub fn use_at(&mut self, v: Val, at: Loc) {
        if let Some(v) = v.as_value() {
            self.uses.get_or_insert_with(v, || at);
        }
    }
    pub fn has_unset(&self) -> bool {
        self.has_outs || !self.unset.is_empty() || !self.globals.is_empty()
    }
    /// A variable has no value yet.
    pub fn begin(&mut self, variable: Val, declared: Span, is_passed: bool) {
        if let Some(variable) = variable.as_value() {
            self.unset.push(Unset {
                variable,
                declared,
                is_passed,
            });
        }
    }
    /// The instructions from `first` on read a place only to lend it or to write a part of it.
    pub fn keep(&mut self, body: &Body<Generic>, first: usize) {
        for k in first..body.insts.len() {
            let id = InstId::new(k);
            if let (Op::Load, Some(v)) = (body.insts[id].op, body.result(id)) {
                self.kept.insert(v);
            }
        }
    }
}

#[derive(Clone, Debug)]
pub struct Exit {
    pub insts: core::ops::Range<usize>,
    /// No `return` stands there.
    pub is_end: bool,
}

id! {
    /// A variable, or a part of one, that holds references.
    PartId
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Owner {
    Variable,
    Out,
    This,
}

struct Part {
    owner: Owner,
    /// The name with those of everything around it. The parts of `this` have no name for `this` itself.
    name: Text,
    /// The struct fields that hold references, by their positions. Empty for a part that is set as a whole.
    fields: List<(u32, PartId)>,
    /// The numbers of the parts inside that are set as a whole.
    first: u32,
    end: u32,
}

/// Where a pointer leads to.
#[derive(Clone, Copy)]
enum At {
    Part(PartId),
    /// Into something that is only set as a whole, such as an element of an array. The code says so at the place.
    Inside(PartId, Loc),
}

/// Which parts are set on every way to this point. `None` where no way leads to.
type Known = Option<List<u64>>;

fn meet(a: Known, b: Known) -> Known {
    match (a, b) {
        (Some(a), Some(b)) => Some(a.iter().zip(b.iter()).map(|(a, b)| a & b).collect()),
        (a, b) => a.or(b),
    }
}

/// A region that is being read, and what is known about the instruction that it belongs to.
struct Open {
    /// `None` for the body of the function.
    inst: Option<InstId>,
    region: RegionId,
    index: usize,
    /// The next instruction of the region.
    at: usize,
    entry: Known,
    left: Known,
    continued: Known,
    fell: Known,
}

struct Check<'a> {
    w: &'a mut World,
    f: &'a GenericFunc,
    outline: &'a Outline,
    parts: Table<PartId, Part>,
    /// How many parts are set as a whole.
    count: u32,
    places: Map<ValueId, At>,
    /// The parameters that have to be set before the function returns.
    outs: List<PartId>,
    this: Option<PartId>,
    /// `this` is a reference, not the address of a struct.
    is_object: bool,
    known: Known,
    /// The first instruction that uses each value.
    users: Map<ValueId, InstId>,
    /// Deferred statements are there several times.
    reported: Set<(u32, Loc, u32)>,
}

/// Reports every use of a reference that nothing has set.
pub fn check_references(w: &mut World, f: &GenericFunc, outline: &Outline) -> Res<()> {
    if !w.has_classes {
        return Ok(());
    }
    let mut c = Check {
        w,
        f,
        outline,
        parts: Table::new(),
        count: 0,
        places: Map::new(),
        outs: List::new(),
        this: None,
        is_object: false,
        known: Some(List::new()),
        users: Map::new(),
        reported: Set::new(),
    };
    c.add_params()?;
    c.add_variables()?;
    if c.count > 0 {
        let words = c.count.div_ceil(64);
        c.known = Some((0..words).map(|_| 0).collect());
        c.run()?;
    }
    Ok(())
}

impl Check<'_> {
    fn add_params(&mut self) -> Res<()> {
        let values = self.f.body.regions[self.f.body.root].params;
        for (v, p) in values.iter().zip(self.f.params.iter()) {
            if p.pass != Pass::Out {
                continue;
            }
            let name = text!("{}", self.w.name(p.name));
            if let Some(part) = self.add(Owner::Out, name, p.ty)? {
                self.outs.push(part);
                self.places.insert(v, At::Part(part));
            }
        }
        Ok(())
    }
    fn add_variables(&mut self) -> Res<()> {
        let body = &self.f.body;
        for (id, i) in body.insts.iter() {
            for v in body.args(id).iter().filter_map(|a| a.as_value()) {
                if !self.users.contains_key(&v) {
                    self.users.insert(v, id);
                }
            }
            let Some(v) = i.results.first() else { continue };
            let is_this = self.outline.this == Some(v);
            let ty = match (i.op, self.w.terms.get(body.values[v])) {
                (Op::Var, Term::Mode { ty, .. }) => ty,
                (Op::Alloc, _) if is_this => body.values[v],
                _ => continue,
            };
            let owner = match is_this {
                true => Owner::This,
                false => Owner::Variable,
            };
            let name = match (is_this, body.names.get(&v)) {
                (false, Some(&n)) => text!("{}", self.w.name(n)),
                _ => Text::new(),
            };
            let Some(part) = self.add(owner, name, ty)? else {
                continue;
            };
            self.places.insert(v, At::Part(part));
            if is_this {
                self.this = Some(part);
                self.is_object = i.op == Op::Alloc;
            }
        }
        Ok(())
    }
    /// Follows a variable of a type. `None` when it holds no reference, or too many of them.
    fn add(&mut self, owner: Owner, name: Text, ty: TermId) -> Res<Option<PartId>> {
        // The fields of the object under construction count, although the variable is only a reference to it.
        let is_object = owner == Owner::This && self.w.is_class(ty);
        if !is_object && !self.w.holds_reference(ty)? {
            return Ok(None);
        }
        let (count, parts) = (self.count, self.parts.len());
        let root = self.part(owner, name);
        // A part is there twice: before those inside of it, and behind them.
        let mut open = list![(root, ty, true)];
        while let Some((id, ty, is_new)) = open.pop() {
            if !is_new {
                self.parts[id].end = self.count;
                continue;
            }
            self.parts[id].first = self.count;
            let is_whole = self.w.is_class(ty) && !(is_object && id == root);
            let fields = match is_whole {
                true => None,
                false => self.fields(ty)?,
            };
            let Some(fields) = fields else {
                self.count += 1;
                self.parts[id].end = self.count;
                continue;
            };
            open.push((id, ty, false));
            let mut inside = List::new();
            for (index, field, ty) in fields {
                if !self.w.holds_reference(ty)? {
                    continue;
                }
                let around = &self.parts[id].name;
                let name = match around.is_empty() {
                    true => field,
                    false => text!("{around}.{field}"),
                };
                let part = self.part(owner, name);
                self.parts[id].fields.push((index, part));
                inside.push((part, ty, true));
            }
            open.extend(inside.into_iter().rev());
            if self.parts.len() > MOST_PARTS {
                self.parts.truncate(parts);
                self.count = count;
                return Ok(None);
            }
        }
        Ok(Some(root))
    }
    fn part(&mut self, owner: Owner, name: Text) -> PartId {
        self.parts.push(Part {
            owner,
            name,
            fields: List::new(),
            first: 0,
            end: 0,
        })
    }
    /// The fields of a struct or class with their positions, names and types. `None` for a type that is set as a whole.
    fn fields(&mut self, ty: TermId) -> Res<Option<List<(u32, Text, TermId)>>> {
        let Some((sym, args)) = self.w.head(ty) else {
            return Ok(None);
        };
        let has_fields = matches!(self.w.kind(sym), Kind::Struct | Kind::Class);
        if !has_fields || sym == self.w.known.tuple || self.w.magic.contains_key(&sym) {
            return Ok(None);
        }
        let mut out = List::new();
        if let Some(b) = self.w.struct_base(sym)? {
            let t = self.w.type_of(b)?;
            out.push((0, Text::from("base"), self.w.fill(t, args)?));
        }
        for f in self.w.fields_of(sym)? {
            let t = self.w.type_of(f)?;
            let name = text!("{}", self.w.sym_name(f));
            out.push((self.w.field_position(f)?, name, self.w.fill(t, args)?));
        }
        Ok(Some(out))
    }

    // Ways through the function.

    fn run(&mut self) -> Res<()> {
        let body = &self.f.body;
        let mut open = list![Open {
            inst: None,
            region: body.root,
            index: 0,
            at: 0,
            entry: None,
            left: None,
            continued: None,
            fell: None,
        }];
        while let Some(o) = open.last_mut() {
            if let Some(&id) = body.insts_of(o.region).get(o.at) {
                o.at += 1;
                if self.known.is_none() {
                    continue;
                }
                self.w.meter.work(1);
                let i = &body.insts[id];
                if i.op.has_regions() {
                    let entry = self.known.clone();
                    self.known = self.enter(id, 0, &entry, None);
                    open.push(Open {
                        inst: Some(id),
                        region: i.regions.at(0),
                        index: 0,
                        at: 0,
                        entry,
                        left: None,
                        continued: None,
                        fell: None,
                    });
                } else if i.op.is_terminator() {
                    self.jump(id, &mut open);
                } else {
                    self.step(id)?;
                }
                continue;
            }
            let Some(id) = o.inst else { break };
            o.index += 1;
            let i = &body.insts[id];
            if o.index < i.regions.len() {
                o.region = i.regions.at(o.index);
                o.at = 0;
                let other = match i.op {
                    Op::Loop => o.continued.take(),
                    _ => o.fell.take(),
                };
                self.known = self.enter(id, o.index, &o.entry, other);
            } else {
                self.known = o.left.take();
                open.pop();
            }
        }
        Ok(())
    }
    /// What is known at the start of a region. `other` comes from the region before it.
    fn enter(&self, id: InstId, index: usize, entry: &Known, other: Known) -> Known {
        let body = &self.f.body;
        match body.insts[id].op {
            // A repetition knows at least as much as the first run, because nothing is ever unset.
            Op::Loop if index > 0 => other,
            Op::If => {
                let cond = body.args(id)[0].as_const::<TermId>();
                let cond = cond.and_then(|t| self.w.terms.as_int(t));
                match cond {
                    Some(c) if (c != 0) != (index == 0) => None,
                    _ => entry.clone(),
                }
            }
            _ => meet(entry.clone(), other),
        }
    }
    fn jump(&mut self, id: InstId, open: &mut [Open]) {
        let i = &self.f.body.insts[id];
        for &a in self.f.body.args(id) {
            self.use_object(a, id);
        }
        if i.op == Op::Return {
            self.leave(id);
        }
        let known = self.known.take();
        let target = open.iter_mut().rfind(|o| match i.op {
            Op::Fallthrough => o.inst.is_some(),
            _ => o.inst.is_some_and(|t| t.0 == i.data),
        });
        let Some(target) = target else { return };
        let into = match i.op {
            Op::Break => &mut target.left,
            Op::Continue => &mut target.continued,
            Op::Fallthrough => &mut target.fell,
            _ => return,
        };
        *into = meet(into.take(), known);
    }

    // Single instructions.

    fn step(&mut self, id: InstId) -> Res<()> {
        let body = &self.f.body;
        let i = &body.insts[id];
        let args = body.args(id);
        let place = |c: &Self, k: usize| {
            args.get(k)?
                .as_value()
                .and_then(|v| c.places.get(&v).copied())
        };
        match i.op {
            // A variable inside of a loop is a new one every time.
            Op::Var | Op::Alloc => {
                if let Some(At::Part(p)) =
                    i.results.first().and_then(|v| self.places.get(&v).copied())
                {
                    self.set(p, false);
                }
            }
            Op::FieldPtr | Op::ElemPtr => {
                let at = match place(self, 0) {
                    Some(At::Part(p))
                        if i.op == Op::FieldPtr && !self.parts[p].fields.is_empty() =>
                    {
                        let mut fields = self.parts[p].fields.iter();
                        fields.find(|f| f.0 == i.data).map(|f| At::Part(f.1))
                    }
                    Some(At::Part(p)) if self.parts[p].fields.is_empty() => {
                        Some(At::Inside(p, i.loc))
                    }
                    at => at,
                };
                if let (Some(at), Some(v)) = (at, i.results.first()) {
                    self.places.insert(v, at);
                }
            }
            Op::Load => {
                let is_this = self
                    .this
                    .is_some_and(|t| matches!(place(self, 0), Some(At::Part(p)) if p == t));
                if let Some(at) = place(self, 0)
                    && !(is_this && self.exit(id).is_some())
                {
                    let v = i.results.first();
                    let user = v.and_then(|v| self.users.get(&v)).copied();
                    if let (Some(v), Some(user)) = (v, user) {
                        let told = self.outline.told.uses.get(&v).copied();
                        self.read(at, told.unwrap_or_else(|| self.loc(user)));
                    }
                }
            }
            Op::Store => {
                self.use_object(args[1], id);
                if let Some(at) = place(self, 0) {
                    self.write(at);
                }
            }
            Op::Call => {
                let callee = callee_of(self.w, TermId(i.data));
                let passes = passes(self.w, callee, args.len())?;
                for (k, &pass) in passes.iter().enumerate().take(args.len()) {
                    match place(self, k) {
                        _ if pass == Pass::In => self.use_object(args[k], id),
                        Some(at) if pass == Pass::Out => self.write(at),
                        Some(at) => self.read(at, i.loc),
                        None => {}
                    }
                }
            }
            // The place that is written back afterwards is another one.
            Op::PtrCast if i.data == BORROWED => {}
            Op::PtrCast => {
                // Whoever has the address can set the reference, which nobody can follow.
                if let Some(At::Part(p) | At::Inside(p, _)) = place(self, 0) {
                    self.set(p, true);
                }
            }
            _ => {
                for &a in args {
                    self.use_object(a, id);
                }
            }
        }
        Ok(())
    }
    fn exit(&self, id: InstId) -> Option<&Exit> {
        let mut exits = self.outline.exits.iter();
        exits.find(|e| e.insts.contains(&(id.0 as usize)))
    }
    /// The object under construction itself is used, so whoever gets it could read a field.
    fn use_object(&mut self, v: Val, id: InstId) {
        let is_it = self.is_object && v.as_value().is_some() && v.as_value() == self.outline.this;
        if is_it
            && self.exit(id).is_none()
            && let Some(this) = self.this
        {
            self.read(At::Part(this), self.loc(id));
        }
    }
    fn loc(&self, id: InstId) -> Loc {
        self.f.body.insts[id].loc
    }
    fn is_set(&self, part: u32) -> bool {
        let word = self.known.as_ref().and_then(|k| k.get(part as usize / 64));
        word.is_none_or(|w| w >> (part % 64) & 1 != 0)
    }
    fn set(&mut self, p: PartId, value: bool) {
        let (first, end) = (self.parts[p].first, self.parts[p].end);
        let Some(known) = &mut self.known else { return };
        for part in first..end {
            let word = &mut known[part as usize / 64];
            match value {
                true => *word |= 1 << (part % 64),
                false => *word &= !(1 << (part % 64)),
            }
        }
    }
    fn write(&mut self, at: At) {
        let (p, loc) = match at {
            At::Part(p) => return self.set(p, true),
            At::Inside(p, loc) => (p, loc),
        };
        let part = self.parts[p].first;
        if self.is_set(part) || !self.reported.insert((41044, loc, part)) {
            return;
        }
        let name = &self.parts[p].name;
        let d = Diag::error(
            41044,
            self.w.sources.word_at(loc),
            text!("'{name}' has no value yet, and a part of it cannot be set before the whole"),
        );
        self.w.diags.push(d.help(text!(
            "write '{name} = {{ ... }}' with a value for every element"
        )));
    }
    fn read(&mut self, at: At, user: Loc) {
        let (p, loc) = match at {
            At::Part(p) => (p, user),
            At::Inside(p, loc) => (p, loc),
        };
        let is_this = self.this == Some(p);
        for part in self.missing(p) {
            let owner = self.parts[part].owner;
            let code = match owner {
                Owner::Variable => 41046,
                Owner::Out => 41043,
                Owner::This if is_this => 41041,
                Owner::This => 41040,
            };
            if !self.reported.insert((code, loc, self.parts[part].first)) {
                continue;
            }
            let name = &self.parts[part].name;
            let what = match code {
                41046 => text!("'{name}' may refer to no object yet when it is used here"),
                41043 => text!(
                    "the 'out' parameter '{name}' may refer to no object yet when it is used here"
                ),
                41041 => text!(
                    "'this' is used here, although its field '{name}' may refer to no object yet"
                ),
                _ => text!("the field '{name}' may refer to no object yet when it is used here"),
            };
            let d = Diag::error(code, self.w.sources.word_at(loc), what);
            self.w
                .diags
                .push(d.help(text!("set '{name}' before, on every way that leads here")));
            // The first one says enough about a value that is read as a whole.
            if !is_this {
                break;
            }
        }
    }
    /// The parts inside of a part, or the part itself, that are not set on every way.
    fn missing(&self, p: PartId) -> List<PartId> {
        let mut out = List::new();
        let mut open = list![p];
        while let Some(p) = open.pop() {
            let part = &self.parts[p];
            if part.fields.is_empty() {
                if part.first < part.end && !self.is_set(part.first) {
                    out.push(p);
                }
                continue;
            }
            open.extend(part.fields.iter().rev().map(|f| f.1));
        }
        out
    }
    fn leave(&mut self, id: InstId) {
        let exit = self.exit(id);
        let is_end = exit.is_some_and(|e| e.is_end);
        let loc = match is_end {
            true => self.outline.end,
            false => self.f.body.insts[id].loc,
        };
        let at = self.w.sources.word_at(loc);
        if let Some(this) = self.this {
            for part in self.missing(this) {
                let name = &self.parts[part].name;
                let d = Diag::error(
                    41038,
                    at,
                    text!(
                        "the constructor ends here, but the field '{name}' may refer to no object yet"
                    ),
                );
                self.w
                    .diags
                    .push(d.help(text!("set '{name}' on every way through the constructor")));
            }
        }
        for p in self.outs.clone() {
            let Some(&part) = self.missing(p).first() else {
                continue;
            };
            let name = &self.parts[part].name;
            let d = Diag::error(
                41042,
                at,
                text!(
                    "the function ends here, but the 'out' parameter '{name}' may refer to no object yet"
                ),
            );
            self.w
                .diags
                .push(d.help(text!("set '{name}' on every way through the function")));
        }
    }
}
