//! Gives lists in the memory of a thread a struct of their own.
//!
//! **Apple's compiler does not keep every plain list right.**
//! It moves a small list into registers, and what a branch or a loop stores there gets lost: the program goes on with the numbers from before.
//! It also reads zeros out of the copy of a list, most of all when the elements are structs with room between their fields.
//! A list that is a field of a struct has neither fault, and the program is as fast.
//! So a variable, a parameter or a value that is such a list becomes a struct that holds it.
//! Lists inside of something else stay as they are.
//!
//! Metal is not the only target that needs this, because the other ones reach Apple's devices through compilers that keep the types.

use crate::facts::{Facts, Tables, split};
use crate::values::is_memory;
use slag_base::{List, Map, Names, Range, Set, Span, Table};
use slag_ir::*;

/// What a program does with the lists of each type, wherever they lie.
///
/// Functions hand lists and their addresses to each other, so all lists of one type have to stay alike.
#[derive(Default)]
struct Uses {
    /// The first content of a variable is a change already, because naga stores zeros in every variable of WGSL before.
    starts_with_zeros: bool,
    /// Only the running shader knows which element is meant. Without that no list is left, because other passes have made values of the elements.
    searched: Set<TypeId>,
    /// Something gets a content after its first one, or a part of it.
    changed: Set<TypeId>,
    /// The program takes the whole list out of something else.
    copied: Set<TypeId>,
}

impl Uses {
    fn note(&mut self, t: &mut Tables, b: &Body<Mono>) {
        let defs = b.definitions();
        for (id, r) in b.regions.iter() {
            if id != b.root {
                // Every round of a loop gives these another content.
                for v in r.params.iter() {
                    self.changed.insert(b.values[v]);
                }
            }
            // The variables that this region has made, and whether they have got something here.
            let mut made: Map<InstId, bool> = Map::new();
            for &id in b.insts_of(id) {
                let args = b.args(id);
                let i = &b.insts[id];
                match i.op {
                    Op::Var => {
                        made.insert(id, self.starts_with_zeros);
                    }
                    Op::Elem | Op::ElemPtr if Facts::<Mono>::number(t, args[1]).is_none() => {
                        self.searched.insert(list_of(t, b, args[0]));
                    }
                    Op::Store => {
                        let mut at = args[0];
                        while let Some(d) = at.as_value().and_then(|v| defs[v])
                            && matches!(b.insts[d].op, Op::ElemPtr | Op::FieldPtr)
                        {
                            at = b.args(d)[0];
                            self.changed.insert(list_of(t, b, at));
                        }
                        let var = at.as_value().and_then(|v| defs[v]);
                        let is_filled = var.and_then(|var| made.get_mut(&var));
                        if is_filled.is_none_or(|is_filled| core::mem::replace(is_filled, true)) {
                            self.changed.insert(list_of(t, b, at));
                        }
                    }
                    _ => {}
                }
                for ty in i.results.iter().map(|v| b.values[v]) {
                    // The ways of a choice store it in the same place.
                    if i.op.has_regions() {
                        self.changed.insert(ty);
                    }
                    // A list that is made of its elements is new.
                    if !matches!(i.op, Op::Make | Op::Shown) {
                        self.copied.insert(ty);
                    }
                }
            }
        }
    }
    /// Whether this is a plain list that may lose something.
    ///
    /// Numbers alone and structs of a few small ones are known to lose what is stored later, but nobody has written down where the fault ends.
    fn is_unsafe(&self, t: &Tables, list: TypeId) -> bool {
        let is_list = matches!(
            t.types.get(list),
            Type::Array { stride: 0, .. } | Type::LateArray { stride: 0, .. }
        );
        is_list && (self.changed.contains(&list) || self.copied.contains(&list))
    }
}

/// The type of a value, or of what an address leads to.
fn list_of(t: &mut Tables, b: &Body<Mono>, v: Val) -> TypeId {
    let ty = match v.as_value() {
        Some(v) => b.values[v],
        None => Facts::<Mono>::const_ty(t, v),
    };
    match t.types.get(ty) {
        Type::Ptr { to, .. } => to,
        _ => ty,
    }
}

/// Whether a function gets the address of a variable with a list.
///
/// GLSL has no such addresses: glslang copies the whole variable for an `inout` parameter, once before the call and once behind it.
/// No type of the variable keeps Apple's compiler from losing constants in such copies.
/// So in GLSL these functions stand in the place of their calls.
/// A list whose elements have no data is no reason, because nothing is left of it later.
pub fn is_changed_by(m: &Module<Mono>, f: FuncId) -> bool {
    let is_data = |t: Type| {
        !matches!(
            t,
            Type::Void | Type::Struct(_) | Type::Array { .. } | Type::LateArray { .. }
        )
    };
    let is_list = |t: Type| match t {
        Type::Array { elem, .. } | Type::LateArray { elem, .. } => {
            contains(&m.types, &m.structs, elem, is_data)
        }
        _ => false,
    };
    let b = &m.funcs[f].body;
    b.params().iter().any(|p| match m.types.get(b.values[p]) {
        Type::Ptr { to, space } if !is_memory(space) && !space.is_device() => {
            contains(&m.types, &m.structs, to, is_list)
        }
        _ => false,
    })
}

/// Puts such lists into structs.
///
/// Passes that make variables have to run before, and so have those that simplify code.
/// They would take a list out of its struct again where the struct is a value, and a compiler would make a plain variable of it.
pub fn wrap(m: &mut Module<Mono>, platform: &Platform, names: &mut Names) {
    // No other compiler for Direct3D stands between DXC and the device.
    if platform.lang.is_d3d() {
        return;
    }
    let mut uses = Uses {
        starts_with_zeros: platform.lang == Lang::Wgsl,
        ..Uses::default()
    };
    let (mut t, funcs) = split(m);
    for (_, f) in funcs.iter() {
        uses.note(&mut t, &f.body);
    }
    let found: List<TypeId> = (uses.searched.iter().copied())
        .filter(|&list| uses.is_unsafe(&t, list))
        .collect();
    if found.is_empty() {
        return;
    }
    let mut structs: Map<TypeId, TypeId> = Map::new();
    for list in found {
        let s = m.structs.push(StructDef {
            name: names.add("List"),
            fields: List::from([Field::new(names.add("data"), list)]),
            memory: None,
            outside: None,
            keeps: false,
            declared: None,
            note: None,
            span: Span::NONE,
        });
        structs.insert(list, m.types.add(Type::Struct(s)));
    }
    let mut statics: Map<GlobalId, TypeId> = Map::new();
    for (id, g) in m.globals.iter_mut() {
        // What other stages give or take is no variable of the program alone.
        let is_own = g.space == Space::Private && g.io.is_none() && g.exchange.is_none();
        if g.kind == GlobalKind::Static
            && is_own
            && let Some(&s) = structs.get(&g.ty)
        {
            statics.insert(id, g.ty);
            g.ty = s;
            g.init = (g.init).map(|k| m.consts.add(Const::Composite(s, List::from([k]))));
        }
    }
    // Code outside of the program gives plain lists to these, and wants such ones back.
    let fixed: Set<FuncId> = m.roots().into_iter().collect();
    let params: Table<FuncId, List<TypeId>> = (m.funcs.iter())
        .map(|(_, f)| f.body.params().iter().map(|v| f.body.values[v]).collect())
        .collect();
    let (mut t, funcs) = split(m);
    for (id, f) in funcs.iter_mut() {
        let b = &f.body;
        let mut e = Wrapper {
            t: &mut t,
            lang: platform.lang,
            structs: &structs,
            statics: &statics,
            fixed: &fixed,
            params: &params,
            is_fixed: fixed.contains(&id),
            defs: b.definitions(),
            homes: Map::new(),
            wrapped: Set::new(),
            needed: Set::new(),
            told: List::new(),
        };
        e.needed = e.find_needed(b);
        if !e.is_fixed {
            f.result = e.ty(f.result);
        }
        let new: List<TypeId> = (params[id].iter())
            .map(|&ty| if e.is_fixed { ty } else { e.outer(ty) })
            .collect();
        let mut c = Copier::new(b, Builder::new(&new));
        for (k, v) in b.params().iter().enumerate() {
            let mut new = c.out.param(k);
            if e.is_fixed {
                new = e.wrap(&mut c, v, new);
            }
            c.map(v, new);
            match params[id][k] {
                _ if e.is_fixed => {}
                ty if e.is_list(ty) => {
                    e.wrapped.insert(v);
                }
                ty if e.outer(ty) != ty => {
                    e.homes.insert(v, new);
                }
                _ => {}
            }
        }
        c.region_insts(b.root, &mut e);
        f.body = c.out.finish();
    }
}

type C<'a, 'b> = &'a mut Copier<'b, Mono, Mono>;

struct Wrapper<'a, 'b> {
    t: &'a mut Tables<'b>,
    lang: Lang,
    /// The struct for each type of lists.
    structs: &'a Map<TypeId, TypeId>,
    /// The global variables that have become structs, and what they were.
    statics: &'a Map<GlobalId, TypeId>,
    /// The functions that take and give plain lists as before.
    fixed: &'a Set<FuncId>,
    /// The types that the parameters of all functions had.
    params: &'a Table<FuncId, List<TypeId>>,
    /// Whether this function is a fixed one.
    is_fixed: bool,
    /// The instruction that makes each value of the old body.
    defs: Table<ValueId, Option<InstId>>,
    /// The variable or parameter with the struct for each address of a list.
    homes: Map<ValueId, Val>,
    /// The values that are structs now.
    wrapped: Set<ValueId>,
    /// The values of the old body that have to be structs. The others need no variable, so nothing can get lost.
    needed: Set<ValueId>,
    /// What a debugger shows of the lists that have become structs.
    told: List<Told>,
}

/// A variable of the source that is a list with a struct around it now, or of which such a list is a part.
#[derive(Clone)]
struct Told {
    /// The address of the list in the old body.
    list: ValueId,
    shown: Val,
    /// The way from the variable to the list.
    way: List<Val>,
    /// Where it was told. What was made in a region is gone behind it.
    region: RegionId,
}

impl Wrapper<'_, '_> {
    fn is_list(&self, ty: TypeId) -> bool {
        self.structs.contains_key(&ty)
    }
    /// The type of a parameter with the struct in the place of the list.
    fn outer(&mut self, ty: TypeId) -> TypeId {
        match self.t.types.get(ty) {
            Type::Ptr {
                to,
                space: Space::Local,
            } => {
                let to = self.ty(to);
                Facts::<Mono>::local(self.t, to)
            }
            _ => self.ty(ty),
        }
    }
    /// The list that a global variable held before.
    fn of_static(&self, at: Val) -> Option<TypeId> {
        match self.t.consts.get(at.as_const()?) {
            Const::Global(g) => self.statics.get(g).copied(),
            _ => None,
        }
    }
    /// The address of the struct, if this was that of a whole list.
    fn home(&self, at: Val) -> Option<Val> {
        match at.as_value() {
            Some(v) => self.homes.get(&v).copied(),
            None => self.of_static(at).map(|_| at),
        }
    }
    /// Finds what [`Wrapper::needed`] says.
    fn find_needed(&self, b: &Body<Mono>) -> Set<ValueId> {
        let uses = b.use_counts();
        // Parameters are the only addresses that no instruction makes.
        let is_home = |at: Val| match at.as_value() {
            Some(v) => self.defs[v].map_or(!self.is_fixed, |d| b.insts[d].op == Op::Var),
            None => self.of_static(at).is_some(),
        };
        let mut found = Set::new();
        for (region, _) in b.regions.iter() {
            // What has been read since something changed. GLSL can still name it as the part that it is.
            let mut read: Set<ValueId> = Set::new();
            for &id in b.insts_of(region) {
                let (i, args) = (&b.insts[id], b.args(id));
                let takes_struct = match i.op {
                    Op::Store => is_home(args[0]),
                    Op::Call => !self.fixed.contains(&FuncId(i.data)),
                    Op::Return => !self.is_fixed,
                    op => passes_on(op),
                };
                // A value that something else needs too gets a variable.
                // glslang also makes one to search in a value, unless that is a part of something.
                let is_searched = |v: ValueId| {
                    let is_part = read.contains(&v)
                        || self.defs[v].is_some_and(|d| b.insts[d].op == Op::Field);
                    i.op == Op::Elem
                        && Facts::<Mono>::number(self.t, args[1]).is_none()
                        && (uses[v] > 1 || (self.lang == Lang::Glsl && !is_part))
                };
                for v in args.iter().filter_map(|a| a.as_value()) {
                    if self.is_list(b.values[v]) && (takes_struct || is_searched(v)) {
                        found.insert(v);
                    }
                }
                match i.op {
                    Op::Elem | Op::Load => _ = read.insert(i.results.at(0)),
                    Op::Var => {}
                    op if matches!(op.effect(), Effect::Writes | Effect::Control) => read.clear(),
                    _ => {}
                }
            }
        }
        found
    }
    /// An operand for an instruction that takes a plain list, or the address of one.
    ///
    /// The way into a variable begins anew for each of them, so that a variable is still followed by its first content.
    fn list(&mut self, c: C, old: Val) -> Val {
        if let Some(home) = self.home(old) {
            let to = match old.as_value() {
                Some(v) => c.src.values[v],
                None => {
                    let list = self.of_static(old).expect("only these have a home");
                    self.t.types.ptr(list, Space::Private)
                }
            };
            return c.out.val(Op::FieldPtr, 0, &[home], to);
        }
        let Some(v) = old.as_value() else {
            return old;
        };
        let new = c.val(old, self);
        match self.wrapped.contains(&v) {
            true => c.out.val(Op::Field, 0, &[new], c.src.values[v]),
            false => new,
        }
    }
    /// Writes an instruction with new operands, whose results are what they were.
    fn emit(&mut self, c: C, id: InstId, args: &[Val]) {
        let (b, i) = (c.src, c.src.insts[id]);
        let results: List<TypeId> = i.results.iter().map(|v| b.values[v]).collect();
        let new = c.out.emit(i.op, i.data, args, &results);
        c.out.set_flags(new, i.flags);
        for (k, v) in i.results.iter().enumerate() {
            let new = c.out.result(new, k);
            let new = self.wrap(c, v, new);
            c.map(v, new);
        }
    }
    /// Puts a plain list into a struct if something wants it in one. `new` is what `old` has become.
    fn wrap(&mut self, c: C, old: ValueId, new: Val) -> Val {
        if self.needed.contains(&old)
            && let Some(&s) = self.structs.get(&c.src.values[old])
        {
            self.wrapped.insert(old);
            return c.out.val(Op::Make, 0, &[new], s);
        }
        new
    }
    /// The same for one that gives a struct.
    fn emit_struct(&mut self, c: C, id: InstId, args: &[Val]) {
        let i = c.src.insts[id];
        let results: List<TypeId> = (i.results.iter())
            .map(|v| self.ty(c.src.values[v]))
            .collect();
        let new = c.out.emit(i.op, i.data, args, &results);
        c.out.set_flags(new, i.flags);
        for (k, v) in i.results.iter().enumerate() {
            let new = c.out.result(new, k);
            c.map(v, new);
        }
        self.made(c, i.results);
    }
    fn call(&mut self, c: C, id: InstId) {
        let old = c.src.args(id);
        let callee = FuncId(c.src.insts[id].data);
        let is_fixed = self.fixed.contains(&callee);
        let mut args: List<Val> = List::new();
        // The list that the caller has, and the one that the function gets.
        let mut back: List<(Val, Val, TypeId)> = List::new();
        for (k, &a) in old.iter().enumerate() {
            let ty = self.params[callee][k];
            let outer = self.outer(ty);
            if outer == ty || self.is_list(ty) {
                args.push(match is_fixed {
                    true => self.list(c, a),
                    false => c.val(a, self),
                });
                continue;
            }
            match (self.home(a), is_fixed) {
                (Some(home), false) => args.push(home),
                (None, true) => args.push(c.val(a, self)),
                // One of both belongs to code outside of the program. A copy there and back is what the language says anyway.
                _ => {
                    let from = self.list(c, a);
                    let content = Facts::<Mono>::pointee(self.t, ty);
                    let var = c
                        .out
                        .val(Op::Var, 0, &[], if is_fixed { ty } else { outer });
                    let list = match is_fixed {
                        true => var,
                        false => c.out.val(Op::FieldPtr, 0, &[var], ty),
                    };
                    let v = c.out.val(Op::Load, 0, &[from], content);
                    c.out.emit(Op::Store, 0, &[list, v], &[]);
                    back.push((from, list, content));
                    args.push(var);
                }
            }
        }
        match is_fixed {
            true => self.emit(c, id, &args),
            false => self.emit_struct(c, id, &args),
        }
        for (to, list, ty) in back {
            let v = c.out.val(Op::Load, 0, &[list], ty);
            c.out.emit(Op::Store, 0, &[to, v], &[]);
        }
    }
}

/// Whether an instruction only hands its operands on, so that it takes and gives structs like lists.
pub(crate) fn passes_on(op: Op) -> bool {
    op == Op::Select || op.effect() == Effect::Control
}

impl Edit<Mono, Mono> for Wrapper<'_, '_> {
    fn ty(&mut self, ty: TypeId) -> TypeId {
        self.structs.get(&ty).copied().unwrap_or(ty)
    }
    fn constant(&mut self, k: ConstId) -> Val {
        let old = Val::constant(k);
        let ty = Facts::<Mono>::const_ty(self.t, old);
        match self.structs.get(&ty) {
            Some(&s) => Val::constant(self.t.consts.add(Const::Composite(s, List::from([k])))),
            None => old,
        }
    }
    fn callee(&mut self, f: FuncId) -> FuncId {
        f
    }
    fn made(&mut self, c: &mut Copier<'_, Mono, Mono>, old: Range<ValueId>) {
        for v in old.iter() {
            if self.is_list(c.src.values[v]) {
                self.wrapped.insert(v);
            }
        }
    }
    fn inst(&mut self, c: &mut Copier<'_, Mono, Mono>, id: InstId) -> bool {
        let is_done = self.change(c, id);
        let op = c.src.insts[id].op;
        if self.told.is_empty() || op.has_regions() || op.effect() != Effect::Writes {
            return is_done;
        }
        if !is_done {
            c.copy(id, self);
        }
        for &a in c.src.args(id) {
            self.tell(c, a);
        }
        true
    }
}

impl Wrapper<'_, '_> {
    /// Tells a debugger what a list holds, if this address leads into it.
    ///
    /// The source has no struct there, so a debugger could not find the elements in memory.
    fn tell(&mut self, c: C, at: Val) {
        let mut list = at.as_value();
        while let Some(d) = list.and_then(|v| self.defs[v])
            && matches!(c.src.insts[d].op, Op::ElemPtr | Op::FieldPtr)
        {
            list = c.src.args(d)[0].as_value();
        }
        let is_here = |t: &&Told| Some(t.list) == list && c.out.is_open(t.region);
        let told: List<Told> = self.told.iter().filter(is_here).cloned().collect();
        let Some(first) = told.first() else {
            return;
        };
        let ty = Facts::<Mono>::pointee(self.t, c.src.values[first.list]);
        let from = self.list(c, Val::value(first.list));
        let v = c.out.val(Op::Load, 0, &[from], ty);
        for t in told {
            let mut args = List::from([t.shown, v]);
            args.extend_from_slice(&t.way);
            c.out.emit(Op::Tell, 0, &args, &[]);
        }
    }
    /// Changes one instruction. Gives `false` if a copy will do.
    fn change(&mut self, c: C, id: InstId) -> bool {
        let (b, i, old) = (c.src, c.src.insts[id], c.src.args(id));
        match i.op {
            Op::Var => {
                let v = i.results.first().expect("a variable has an address");
                let ty = self.outer(b.values[v]);
                if ty == b.values[v] {
                    return false;
                }
                let new = c.out.emit(Op::Var, i.data, &[], &[ty]);
                c.out.set_flags(new, i.flags & !flags::SHOWN);
                let new = c.out.result(new, 0);
                c.map(v, new);
                self.homes.insert(v, new);
                if i.flags & flags::SHOWN != 0 {
                    let list = Facts::<Mono>::pointee(self.t, b.values[v]);
                    let shown = c.out.val(Op::Shown, i.data, &[], list);
                    self.told.push(Told {
                        list: v,
                        shown,
                        way: List::new(),
                        region: c.out.region(),
                    });
                }
            }
            Op::Tell if self.home(old[1]).is_some() => {
                let list = old[1].as_value().expect("only a local variable is told");
                let shown = c.val(old[0], self);
                let way = c.vals(&old[2..], self);
                self.told.push(Told {
                    list,
                    shown,
                    way,
                    region: c.out.region(),
                });
            }
            Op::Call => self.call(c, id),
            Op::Load
                if let Some(home) = self.home(old[0])
                    && i.results.iter().all(|v| self.needed.contains(&v)) =>
            {
                self.emit_struct(c, id, &[home]);
            }
            Op::Store if let Some(home) = self.home(old[0]) => {
                let v = c.val(old[1], self);
                self.emit(c, id, &[home, v]);
            }
            Op::Return if !self.is_fixed => return false,
            op if op != Op::Return && passes_on(op) => return false,
            _ => {
                let args: List<Val> = old.iter().map(|&a| self.list(c, a)).collect();
                self.emit(c, id, &args);
            }
        }
        true
    }
}
