//! Replaces the types of values that a target lacks.
//!
//! - A struct without data vanishes, with every variable, parameter and result that had its type.
//! - A matrix that the target does not have becomes an array of its rows.
//! - A cooperative vector that the target does not have becomes an array of its elements.
//! - Instructions that work element by element get vectors: apart from D3D no target defines all of them for matrices.
//! - Where threads share the numbers of a cooperative vector, the target may have an instruction to move them. For the others each is moved by itself.
//! - The texels of a texture get the type that the target has for them, and what the program sees is converted.
//! - A choice between structs, arrays or matrices becomes an `if`.
//! - [`index_memory`]: an index into an array of constants reads a table, so that the constants are not written again for each use.
//!
//! Types that cannot be made from others are reported.

use crate::doubles;
use crate::facts::{Facts, Shape, Tables, split};
use crate::ops;
use crate::reduce;
use slag_base::{Diag, Diags, List, Map, Name, Names, Set, Span, Table, text};
use slag_ir::*;

/// Replaces types in all functions. Buffers already have the types that describe their memory, and those stay.
pub fn legalize_types(m: &mut Module<Mono>, platform: &Platform) {
    let mut c = Context {
        platform,
        types: Map::new(),
        globals: m.globals.iter().map(|(_, g)| g.ty).collect(),
    };
    let old: List<TypeId> = m.types.iter().map(|(id, _)| id).collect();
    for &t in &old {
        c.convert(m, t);
    }
    for (_, g) in m.globals.iter_mut() {
        if let Some(&Some(t)) = c.types.get(&g.ty) {
            g.ty = t;
        }
    }
    let void = m.types.add(Type::Void);
    let result = |c: &Context, t: TypeId| c.types.get(&t).copied().unwrap_or(Some(t));
    let kept: Table<FuncId, List<bool>> = m
        .funcs
        .iter()
        .map(|(_, f)| {
            let params = f.body.params().iter();
            params
                .map(|v| result(&c, f.body.values[v]).is_some())
                .collect()
        })
        .collect();
    let (mut t, funcs) = split(m);
    let mut constants = Map::new();
    for g in t.globals.ids() {
        // Tables of constants keep their values in the new types.
        if let Some(init) = t.globals[g].init {
            c.constant(&mut t, &mut constants, init);
        }
    }
    for (id, f) in funcs.iter_mut() {
        let mut k = 0;
        f.params.retain(|_| {
            k += 1;
            kept[id][k - 1]
        });
        f.result = result(&c, f.result).unwrap_or(void);
        let params: List<TypeId> = f
            .body
            .params()
            .iter()
            .filter_map(|v| result(&c, f.body.values[v]))
            .collect();
        let mut copier = Copier::new(&f.body, Builder::new(&params));
        let mut next = 0;
        for (v, &kept) in f.body.params().iter().zip(&kept[id]) {
            if kept {
                let new = copier.out.param(next);
                copier.map(v, new);
                next += 1;
            }
        }
        let mut e = Rewrite {
            c: &mut c,
            t: &mut t,
            constants: &mut constants,
        };
        copier.region_insts(f.body.root, &mut e);
        f.body = copier.out.finish();
    }
    for (_, g) in m.globals.iter_mut() {
        if let Some(init) = g.init
            && let Some(&new) = constants.get(&init)
        {
            g.init = Some(new);
        }
    }
}

struct Context<'a> {
    platform: &'a Platform,
    /// What each type becomes. `None` when nothing of it is left.
    types: Map<TypeId, Option<TypeId>>,
    /// The types that the globals had before. The instructions of the source count the fields of these.
    globals: Table<GlobalId, TypeId>,
}

impl Context<'_> {
    fn convert(&mut self, m: &mut Module<Mono>, ty: TypeId) -> Option<TypeId> {
        if let Some(&t) = self.types.get(&ty) {
            return t;
        }
        let new = match m.types.get(ty) {
            Type::Matrix {
                scalar, rows, cols, ..
            } if !self.platform.has_matrix(scalar, rows, cols) => {
                let row = m.types.vector(scalar, cols as u32);
                Some(m.types.array(row, rows as u32))
            }
            Type::CoopVec { scalar, len } if !self.platform.has_coop_vec() => {
                let scalar = m.types.scalar(scalar);
                Some(m.types.array(scalar, len))
            }
            // The order of a matrix says something only about memory, except for the registers that D3D gives to varyings.
            Type::Matrix {
                scalar, rows, cols, ..
            } if !self.platform.lang.is_d3d() => Some(m.types.add(Type::Matrix {
                scalar,
                rows,
                cols,
                major: Major::Row,
            })),
            Type::Array { elem, len, stride } if stride == 0 => self
                .convert(m, elem)
                .filter(|_| len > 0)
                .map(|elem| m.types.add(Type::Array { elem, len, stride })),
            Type::LateArray { elem, len, stride } if stride == 0 => self
                .convert(m, elem)
                .map(|elem| m.types.add(Type::LateArray { elem, len, stride })),
            // Direct3D knows fractions of the largest integer only as numbers with 32 bits.
            Type::Texture(t) if t.norm.is_some() && self.platform.lang.is_d3d() => {
                let elem = m.types.with_scalar(t.elem, Scalar::F32);
                Some(m.types.add(Type::Texture(Texture { elem, ..t })))
            }
            Type::Ptr {
                to,
                space: Space::Handle,
            } => {
                let to = self.convert(m, to).unwrap_or(to);
                Some(m.types.ptr(to, Space::Handle))
            }
            Type::Ptr { to, space } if !is_memory(space) => {
                self.convert(m, to).map(|to| m.types.ptr(to, space))
            }
            Type::Struct(s) if m.structs[s].memory.is_none() => self.convert_struct(m, ty, s),
            Type::Node { of, kind } if !kind.is_empty() => self
                .convert(m, of)
                .map(|of| m.types.add(Type::Node { of, kind })),
            _ => Some(ty),
        };
        self.types.insert(ty, new);
        new
    }
    fn convert_struct(&mut self, m: &mut Module<Mono>, ty: TypeId, s: StructId) -> Option<TypeId> {
        let mut def = m.structs[s].clone();
        let mut changed = false;
        let mut fields = List::new();
        for f in &def.fields {
            let new = self.convert(m, f.ty);
            changed |= new != Some(f.ty);
            if let Some(ty) = new {
                fields.push(Field { ty, ..f.clone() });
            }
        }
        // The target may know more about a type of its own than the program does.
        let is_outside = def.outside.as_ref().is_some_and(|o| o.name.is_some());
        if fields.is_empty() && !is_outside {
            return None;
        }
        if !changed {
            return Some(ty);
        }
        def.fields = fields;
        let s = m.structs.push(def);
        Some(m.types.add(Type::Struct(s)))
    }
    fn of(&self, ty: TypeId) -> Option<TypeId> {
        self.types.get(&ty).copied().unwrap_or(Some(ty))
    }
    /// A constant in the new types. It has to have data.
    fn constant(
        &mut self,
        t: &mut Tables,
        done: &mut Map<ConstId, ConstId>,
        c: ConstId,
    ) -> ConstId {
        if let Some(&c) = done.get(&c) {
            return c;
        }
        let old = t.consts.get(c).clone();
        let new = match &old {
            Const::Undef(ty) => Const::Undef(self.of(*ty).unwrap_or(*ty)),
            Const::Zero(ty) => Const::Zero(self.of(*ty).unwrap_or(*ty)),
            Const::Composite(ty, parts) => {
                let mut new = List::new();
                for &p in parts {
                    let of = Facts::<Mono>::const_ty(t, Val::constant(p));
                    if self.of(of).is_some() {
                        new.push(self.constant(t, done, p));
                    }
                }
                Const::Composite(self.of(*ty).unwrap_or(*ty), new)
            }
            c => c.clone(),
        };
        let new = t.consts.add(new);
        done.insert(c, new);
        new
    }
}

/// Whether what such a pointer points to already has the form that memory has.
fn is_memory(space: Space) -> bool {
    matches!(
        space,
        Space::Uniform | Space::Storage | Space::Push | Space::Device | Space::Handle
    )
}

struct Rewrite<'a, 'b, 'c> {
    c: &'a mut Context<'b>,
    t: &'a mut Tables<'c>,
    constants: &'a mut Map<ConstId, ConstId>,
}

type C<'a, 'b> = &'a mut Copier<'b, Mono, Mono>;

impl Rewrite<'_, '_, '_> {
    fn emit(&mut self, c: C, op: Op, data: u32, args: &[Val], ty: TypeId) -> Val {
        reduce::val(self.t, &mut c.out, op, data, args, ty)
    }
    fn uint(&mut self, n: u32) -> Val {
        Facts::<Mono>::uint(self.t, n)
    }
    fn elem(&mut self, c: C, v: Val, k: u32, ty: TypeId) -> Val {
        let k = self.uint(k);
        self.emit(c, Op::Elem, 0, &[v, k], ty)
    }
    fn type_of(&mut self, b: &Body<Mono>, v: Val) -> TypeId {
        match v.as_value() {
            Some(v) => b.values[v],
            None => Facts::<Mono>::const_ty(self.t, v),
        }
    }
    fn vanishes(&mut self, b: &Body<Mono>, v: Val) -> bool {
        let ty = self.type_of(b, v);
        self.c.of(ty).is_none()
    }
    /// The type of a row and the number of rows, if the type of the source is a matrix.
    /// The rows of a cooperative vector are its elements.
    fn matrix(&mut self, ty: TypeId) -> Option<(TypeId, u32)> {
        match Facts::<Mono>::shape(self.t, ty) {
            Shape::Matrix(row, n) | Shape::Coop(row, n) => Some((row, n)),
            _ => None,
        }
    }
    fn is_native(&self, ty: TypeId) -> bool {
        match self.t.types.get(ty) {
            Type::Matrix {
                scalar, rows, cols, ..
            } => self.c.platform.has_matrix(scalar, rows, cols),
            Type::CoopVec { .. } => self.c.platform.has_coop_vec(),
            _ => true,
        }
    }

    /// Runs an instruction once for each row.
    fn by_rows(&mut self, c: C, i: &Inst, args: &[Val], rows: u32) {
        let src = c.src;
        let mut results: List<List<Val>> = i.results.iter().map(|_| List::new()).collect();
        let types: List<TypeId> = i.results.iter().map(|v| src.values[v]).collect();
        let new = c.vals(args, self);
        for k in 0..rows {
            let mut parts = List::new();
            for (&old, &new) in args.iter().zip(&new) {
                let ty = self.type_of(src, old);
                parts.push(match self.matrix(ty) {
                    Some((row, _)) => self.elem(c, new, k, row),
                    None => new,
                });
            }
            let mut tys = List::new();
            for &t in &types {
                tys.push(self.matrix(t).map_or(t, |m| m.0));
            }
            if let [ty] = tys[..] {
                let v = match i.op.effect() {
                    Effect::Pure => self.emit(c, i.op, i.data, &parts, ty),
                    _ => c.out.val(i.op, i.data, &parts, ty),
                };
                results[0].push(v);
                continue;
            }
            let made = c.out.emit(i.op, i.data, &parts, &tys);
            for (n, list) in results.iter_mut().enumerate() {
                list.push(c.out.result(made, n));
            }
        }
        for ((v, &ty), rows) in i.results.iter().zip(&types).zip(&results) {
            let new = match self.matrix(ty) {
                Some(_) => {
                    let ty = self.c.of(ty).expect("a matrix has data");
                    self.emit(c, Op::Make, 0, rows, ty)
                }
                // One answer for the whole matrix: all rows have to agree, or one is enough.
                None => {
                    let op = if i.op == Op::Any { Op::Or } else { Op::And };
                    let mut all = rows[0];
                    for &r in &rows[1..] {
                        all = self.emit(c, op, 0, &[all, r], ty);
                    }
                    all
                }
            };
            c.map(v, new);
        }
    }
    /// `sum of weight[k] * line[k]`, with a number for each line.
    fn combine(&mut self, c: C, weights: Val, lines: &[Val], n: u32, ty: TypeId) -> Val {
        let mut sum = None;
        for (k, &line) in lines.iter().enumerate() {
            let scalar = self.scalar_of(ty);
            let w = match n {
                1 => weights,
                _ => self.elem(c, weights, k as u32, scalar),
            };
            let w = match ty == scalar {
                true => w,
                false => self.emit(c, Op::Splat, 0, &[w], ty),
            };
            let p = self.emit(c, Op::Mul, 0, &[w, line], ty);
            sum = Some(match sum {
                None => p,
                Some(s) => self.emit(c, Op::Add, 0, &[s, p], ty),
            });
        }
        sum.expect("a matrix has rows")
    }
    fn scalar_of(&mut self, ty: TypeId) -> TypeId {
        let s = self.t.types.get(ty).scalar().expect("a row has numbers");
        self.t.types.scalar(s)
    }
    fn rows(&mut self, c: C, v: Val, row: TypeId, n: u32) -> List<Val> {
        let mut out = List::new();
        for k in 0..n {
            out.push(self.elem(c, v, k, row));
        }
        out
    }
    fn product(&mut self, c: C, i: &Inst, args: &[Val]) {
        let src = c.src;
        let v = i.results.first().expect("a product is a result");
        let ty = src.values[v];
        let new = c.vals(args, self);
        let (at, bt) = (self.type_of(src, args[0]), self.type_of(src, args[1]));
        let result = match (self.matrix(at), self.matrix(bt)) {
            (Some((ar, an)), Some((br, bn))) => {
                let b = self.rows(c, new[1], br, bn);
                let mut rows = List::new();
                for k in 0..an {
                    let a = self.elem(c, new[0], k, ar);
                    rows.push(self.combine(c, a, &b, bn, br));
                }
                let ty = self.c.of(ty).expect("a matrix has data");
                self.emit(c, Op::Make, 0, &rows, ty)
            }
            (Some((row, n)), None) => {
                let scalar = self.scalar_of(row);
                let mut parts = List::new();
                for k in 0..n {
                    let a = self.elem(c, new[0], k, row);
                    let op = if row == scalar { Op::Mul } else { Op::Dot };
                    parts.push(self.emit(c, op, 0, &[a, new[1]], scalar));
                }
                match n {
                    1 => parts[0],
                    _ => self.emit(c, Op::Make, 0, &parts, ty),
                }
            }
            (None, Some((row, n))) => {
                let b = self.rows(c, new[1], row, n);
                self.combine(c, new[0], &b, n, row)
            }
            (None, None) => unreachable!("one factor is a matrix"),
        };
        c.map(v, result);
    }
    fn transposed(&mut self, c: C, i: &Inst, args: &[Val]) {
        let src = c.src;
        let v = i.results.first().expect("a matrix is a result");
        let new = c.val(args[0], self);
        let from = self.type_of(src, args[0]);
        let (row, n) = self.matrix(from).expect("the operand is a matrix");
        let (line, m) = self.matrix(src.values[v]).expect("the result is a matrix");
        let scalar = self.scalar_of(row);
        let rows = self.rows(c, new, row, n);
        let mut lines = List::new();
        for k in 0..m {
            let mut parts = List::new();
            for &r in &rows {
                parts.push(match m {
                    1 => r,
                    _ => self.elem(c, r, k, scalar),
                });
            }
            lines.push(match n {
                1 => parts[0],
                _ => self.emit(c, Op::Make, 0, &parts, line),
            });
        }
        let ty = self.c.of(src.values[v]).expect("a matrix has data");
        let new = self.emit(c, Op::Make, 0, &lines, ty);
        c.map(v, new);
    }
    /// Copies a construct without the results and parameters that have no data.
    fn construct(&mut self, c: C, id: InstId) {
        let src = c.src;
        let i = src.insts[id];
        let kept = |s: &Self, vs: slag_base::Range<ValueId>| -> List<TypeId> {
            vs.iter().filter_map(|v| s.c.of(src.values[v])).collect()
        };
        let results = kept(self, i.results);
        let new = if i.op == Op::Switch {
            let cases: List<(&[Val], bool)> = src
                .cases_of(id)
                .iter()
                .map(|c| (src.args.slice(c.values), c.default))
                .collect();
            let on = c.val(src.args(id)[0], self);
            c.out.begin_switch(on, &cases, &results)
        } else {
            let args = self.kept_args(c, src.args(id));
            c.out.begin(i.op, i.data, &args, i.regions.len(), &results)
        };
        c.out.set_flags(new, i.flags);
        c.map_target(id, new);
        for (k, r) in i.regions.iter().enumerate() {
            let params = src.regions[r].params;
            let tys = kept(self, params);
            let opened = c.out.open(new, k, &tys);
            self.assign(c, params, opened);
            c.region_insts(r, self);
            c.out.close();
        }
        let made = c.out.results(new);
        self.assign(c, i.results, made);
    }
    fn assign(&mut self, c: C, old: slag_base::Range<ValueId>, new: slag_base::Range<ValueId>) {
        let src = c.src;
        let old = old.iter().filter(|v| self.c.of(src.values[*v]).is_some());
        for (old, new) in old.zip(new.iter()) {
            c.map(old, Val::value(new));
        }
    }
    fn kept_args(&mut self, c: C, args: &[Val]) -> List<Val> {
        let src = c.src;
        let mut out = List::new();
        for &a in args {
            if !self.vanishes(src, a) {
                out.push(c.val(a, self));
            }
        }
        out
    }
    /// Moves a cooperative vector from or to an array that the threads of a group share, one element after the other.
    ///
    /// Every index into the vector is a constant, because DXC keeps a copy of a long vector in memory for each other one.
    fn move_each(&mut self, c: C, i: &Inst, args: &[Val]) -> bool {
        let src = c.src;
        let place = self.type_of(src, args[0]);
        let Type::Ptr { to, space } = self.t.types.get(place) else {
            return false;
        };
        let Type::Array { elem, .. } = self.t.types.get(to) else {
            return false;
        };
        let ty = match i.results.first() {
            Some(v) => src.values[v],
            None => self.type_of(src, args[2]),
        };
        let Shape::Coop(scalar, n) = Facts::<Mono>::shape(self.t, ty) else {
            return false;
        };
        if elem != scalar {
            return false;
        }
        let new = c.vals(args, self);
        let uint = Facts::<Mono>::uint_ty(self.t);
        let offset = self.emit(c, Op::Cast, 0, &[new[1]], uint);
        let size = self
            .t
            .types
            .get(scalar)
            .scalar()
            .map_or(1, |s| s.bits() / 8);
        let size = self.uint(size);
        let first = self.emit(c, Op::Div, 0, &[offset, size], uint);
        let to = self.t.types.ptr(scalar, space);
        let mut parts = List::new();
        for k in 0..n {
            let more = self.uint(k);
            let at = self.emit(c, Op::Add, 0, &[first, more], uint);
            let at = c.out.val(Op::ElemPtr, 0, &[new[0], at], to);
            if i.op == Op::CoopLoad {
                parts.push(c.out.val(Op::Load, 0, &[at], scalar));
            } else {
                let x = self.elem(c, new[2], k, scalar);
                c.out.emit(Op::Store, 0, &[at, x], &[]);
            }
        }
        if let Some(v) = i.results.first() {
            let ty = self.ty(ty);
            let whole = self.emit(c, Op::Make, 0, &parts, ty);
            c.map(v, whole);
        }
        true
    }
    /// Converts texels that the texture stores as other numbers than the program asks for.
    fn texel(&mut self, c: C, i: &Inst, args: &[Val]) -> bool {
        let Some(&texture) = args.first() else {
            return false;
        };
        let texture = self.type_of(c.src, texture);
        let new = self.ty(texture);
        let Type::Texture(t) = self.t.types.get(new) else {
            return false;
        };
        if new == texture {
            return false;
        }
        let mut args = c.vals(args, self);
        if i.op == Op::TexStore {
            let last = args.len() - 1;
            args[last] = self.emit(c, Op::Cast, 0, &[args[last]], t.elem);
            c.out.emit(i.op, i.data, &args, &[]);
            return true;
        }
        if !matches!(i.op, Op::TexLoad | Op::TexSample | Op::TexGather) {
            return false;
        }
        let olds = i.results.iter().map(|v| c.src.values[v]);
        let mut types: List<TypeId> = olds.collect();
        let asked = types[0];
        types[0] = self.t.types.with_scalar(asked, Scalar::F32);
        let made = c.out.emit(i.op, i.data, &args, &types);
        c.out.set_flags(made, i.flags);
        let results = c.out.results(made);
        for (old, new) in i.results.iter().zip(results.iter()) {
            c.map(old, Val::value(new));
        }
        if types[0] != asked {
            let texel = self.emit(c, Op::Cast, 0, &[Val::value(results.at(0))], asked);
            c.map(i.results.at(0), texel);
        }
        true
    }
    /// The number that a field has when those without data are gone.
    fn field_index(&self, ty: TypeId, k: u32) -> u32 {
        let Type::Struct(s) = self.t.types.get(ty) else {
            return k;
        };
        let before = &self.t.structs[s].fields[..k as usize];
        before.iter().filter(|f| self.c.of(f.ty).is_some()).count() as u32
    }
    /// The constants that lead to a part of a type, when the fields without data are gone.
    fn way(&mut self, mut ty: TypeId, way: &[Val]) -> List<Val> {
        let mut out = List::new();
        for &step in way {
            let k = Facts::<Mono>::number(self.t, step).unwrap_or(0) as u32;
            let new = self.field_index(ty, k);
            out.push(self.uint(new));
            ty = match self.t.types.get(ty) {
                Type::Struct(s) => self.t.structs[s].fields[k as usize].ty,
                Type::Array { elem, .. } | Type::LateArray { elem, .. } => elem,
                // Rows and components have no fields.
                _ => ty,
            };
        }
        out
    }
}

impl Edit<Mono, Mono> for Rewrite<'_, '_, '_> {
    fn ty(&mut self, ty: TypeId) -> TypeId {
        self.c.of(ty).unwrap_or(ty)
    }
    fn constant(&mut self, k: ConstId) -> Val {
        Val::constant(self.c.constant(self.t, self.constants, k))
    }
    fn callee(&mut self, f: FuncId) -> FuncId {
        f
    }
    fn inst(&mut self, c: &mut Copier<'_, Mono, Mono>, id: InstId) -> bool {
        let src = c.src;
        let i = src.insts[id];
        let args = src.args(id);
        if i.op.has_regions() {
            self.construct(c, id);
            return true;
        }
        let result = i.results.first();
        let ty = result.map(|v| src.values[v]);
        let gone = ty.is_some_and(|t| self.c.of(t).is_none());
        let some_gone = args.iter().any(|a| self.vanishes(src, *a));
        if i.op == Op::Tell {
            if !some_gone {
                let mut new = c.vals(&args[..2], self);
                let variable = self.type_of(src, args[0]);
                new.append(&mut self.way(variable, &args[2..]));
                c.out.emit(i.op, i.data, &new, &[]);
            }
            return true;
        }
        if i.op.is_foreign() {
            // The code counts the arguments, so none of them may go.
            let void = self.t.types.add(Type::Void);
            let mut all = List::new();
            for &a in args {
                all.push(match self.vanishes(src, a) {
                    true => Facts::<Mono>::undef(self.t, void),
                    false => c.val(a, self),
                });
            }
            let new = match ty.and_then(|t| self.c.of(t)) {
                Some(ty) => Some(c.out.val(i.op, i.data, &all, ty)),
                None => {
                    c.out.emit(i.op, i.data, &all, &[]);
                    None
                }
            };
            if let (Some(v), Some(new)) = (result, new) {
                c.map(v, new);
            }
            return true;
        }
        if gone && i.op != Op::Call {
            return true;
        }
        if gone || some_gone {
            match i.op {
                Op::Store => return true,
                Op::WithField | Op::WithElem => {
                    let v = c.val(args[0], self);
                    c.map(result.expect("a new value is a result"), v);
                    return true;
                }
                // An array without elements still has code that would use one, behind a condition that never holds.
                Op::Elem | Op::ElemPtr if self.vanishes(src, args[0]) => {
                    let v = result.expect("an element is a result");
                    let ty = self.ty(src.values[v]);
                    let new = match self.t.types.get(ty) {
                        Type::Ptr { to, .. } if i.op == Op::ElemPtr => {
                            let ptr = self.t.types.ptr(to, Space::Local);
                            c.out.val(Op::Var, 0, &[], ptr)
                        }
                        _ => Facts::<Mono>::undef(self.t, ty),
                    };
                    c.map(v, new);
                    return true;
                }
                Op::Break | Op::Continue | Op::Next => {
                    let args = self.kept_args(c, args);
                    let to = c.target(InstId(i.data));
                    c.out.jump(i.op, to, &args);
                }
                _ => {
                    let args = self.kept_args(c, args);
                    let mut tys = List::new();
                    tys.extend(ty.and_then(|t| self.c.of(t)));
                    let new = c.out.emit(i.op, i.data, &args, &tys);
                    c.out.set_flags(new, i.flags);
                    if let (Some(v), false) = (result, gone) {
                        let new = c.out.result(new, 0);
                        c.map(v, new);
                    }
                }
            }
            return true;
        }
        if matches!(i.op, Op::Field | Op::WithField | Op::FieldPtr) {
            let from = self.type_of(src, args[0]);
            let global = args[0].as_const().map(|c| self.t.consts.get(c));
            let k = match (global, self.t.types.get(from)) {
                (Some(Const::Global(g)), _) => self.field_index(self.c.globals[*g], i.data),
                // What lies in memory keeps its fields.
                (_, Type::Ptr { space, .. }) if is_memory(space) => i.data,
                (_, Type::Ptr { to, .. }) => self.field_index(to, i.data),
                _ => self.field_index(from, i.data),
            };
            let args = c.vals(args, self);
            let v = result.expect("a part is a result");
            let to = self.ty(src.values[v]);
            let new = c.out.val(i.op, k, &args, to);
            c.map(v, new);
            return true;
        }
        if i.op == Op::Select
            && let (Some(v), Some(ty)) = (result, ty)
            && self.t.types.get(ty).width().is_none()
        {
            let condition = self.type_of(src, args[0]);
            if self.matrix(condition).is_none() && !matches!(self.t.types.get(ty), Type::Ptr { .. })
            {
                let new = c.vals(args, self);
                let to = self.ty(ty);
                let choice = c.out.begin(Op::If, 0, &[new[0]], 2, &[to]);
                for k in 0..2 {
                    c.out.open(choice, k, &[]);
                    c.out.jump(Op::Break, choice, &[new[k + 1]]);
                    c.out.close();
                }
                let new = c.out.result(choice, 0);
                c.map(v, new);
                return true;
            }
        }
        if self.texel(c, &i, args) {
            return true;
        }
        if matches!(i.op, Op::CoopLoad | Op::CoopStore)
            && self.c.platform.lang != Lang::Spirv
            && self.move_each(c, &i, args)
        {
            return true;
        }
        // What follows is about matrices and cooperative vectors.
        let mut rows = None;
        let mut native = true;
        let is_coop = |s: &mut Self, t: TypeId| matches!(s.t.types.get(t), Type::CoopVec { .. });
        let mut coop = ty.is_some_and(|t| is_coop(self, t));
        for &a in args {
            let t = self.type_of(src, a);
            native &= self.is_native(t);
            coop |= is_coop(self, t);
            rows = rows.or(self.matrix(t));
        }
        if let Some(t) = ty {
            native &= self.is_native(t);
            rows = rows.or(self.matrix(t));
        }
        let Some((_, rows)) = rows else {
            return false;
        };
        match i.op {
            op if coop && native && self.c.platform.computes_coop_vec(op) => return false,
            Op::MatMul if !native => self.product(c, &i, args),
            Op::Transpose if !native => self.transposed(c, &i, args),
            Op::Determinant | Op::Inverse if !native => {
                let v = result.expect("it has a result");
                let m = c.val(args[0], self);
                let from = self.type_of(src, args[0]);
                let (from, to) = (self.ty(from), self.ty(src.values[v]));
                let new = ops::by_minors(self.t, &mut c.out, i.op, m, from, to);
                c.map(v, new);
            }
            Op::Splat if !native => {
                let v = result.expect("it has a result");
                let (row, n) = self.matrix(src.values[v]).expect("the result is a matrix");
                let x = c.val(args[0], self);
                let line = match self.t.types.get(row) {
                    Type::Scalar(_) => x,
                    _ => self.emit(c, Op::Splat, 0, &[x], row),
                };
                let lines: List<Val> = (0..n).map(|_| line).collect();
                let to = self.ty(src.values[v]);
                let new = self.emit(c, Op::Make, 0, &lines, to);
                c.map(v, new);
            }
            Op::Cast
                if ty.map(|t| self.c.of(t)) == {
                    let from = self.type_of(src, args[0]);
                    Some(self.c.of(from))
                } =>
            {
                let new = c.val(args[0], self);
                c.map(result.expect("it has a result"), new);
            }
            op if op.takes_whole_matrix() => return false,
            // The contract allows no choice between whole matrices, not even where all other instructions take them.
            _ if native && self.c.platform.lang.is_d3d() && i.op != Op::Select => return false,
            _ => self.by_rows(c, &i, args, rows),
        }
        true
    }
}

// Tables and indices.

/// A variable for a constant, so that the program can find its elements by an index.
pub fn table(name: Name, ty: TypeId, init: ConstId) -> Global {
    Global {
        name,
        ty,
        kind: GlobalKind::Const,
        space: Space::Private,
        init: Some(init),
        bindings: List::new(),
        io: None,
        format: Format::UNKNOWN,
        coherent: false,
        memory_words: MemoryWords::default(),
        exchange: None,
        is_kept: false,
        called: None,
        semantic: None,
        entry: None,
        note: None,
        span: Span::NONE,
    }
}

/// Puts what is indexed by a variable into memory: constants into a global on every target, other values where the target can index only memory.
///
/// Passes that simplify code may put constants back, so this runs after them.
pub fn index_memory(m: &mut Module<Mono>, platform: &Platform, names: &mut Names) {
    let strict = matches!(platform.lang, Lang::Spirv | Lang::Wgsl);
    // Constants are tables for all functions. They are found first, because functions cannot add globals.
    let mut found: Set<ConstId> = Set::new();
    let (mut t, funcs) = split(m);
    for (_, f) in funcs.iter() {
        for (id, i) in f.body.insts.iter() {
            if i.op == Op::Elem
                && let Some(k) = f.body.args(id)[0].as_const()
                && Facts::<Mono>::number(&t, f.body.args(id)[1]).is_none()
            {
                let ty = Facts::<Mono>::const_ty(&mut t, Val::constant(k));
                let wanted = match t.types.get(ty) {
                    Type::Array { .. }
                    | Type::LateArray { .. }
                    | Type::CoopVec { .. }
                    | Type::CoopMat { .. } => true,
                    Type::Matrix { .. } => strict,
                    _ => false,
                };
                if wanted && !Facts::<Mono>::is_undef(&t, Val::constant(k)) {
                    found.insert(k);
                }
            }
        }
    }
    let mut globals: Map<ConstId, GlobalId> = Map::new();
    for (id, g) in m.globals.iter() {
        if let (GlobalKind::Const, Some(k)) = (g.kind, g.init) {
            globals.get_or_insert_with(k, || id);
        }
    }
    for &k in found.iter() {
        if globals.contains_key(&k) {
            continue;
        }
        let (mut t, _) = split(m);
        let ty = Facts::<Mono>::const_ty(&mut t, Val::constant(k));
        let g = m.globals.push(table(names.add("table"), ty, k));
        globals.insert(k, g);
    }
    let (mut t, funcs) = split(m);
    for (_, f) in funcs.iter_mut() {
        let b = &f.body;
        let mut indexed: Table<ValueId, bool> = Table::new();
        indexed.resize(b.values.len(), false);
        let mut any = false;
        for (id, i) in b.insts.iter() {
            if matches!(i.op, Op::Elem | Op::WithElem)
                && Facts::<Mono>::number(&t, b.args(id)[1]).is_none()
            {
                any = true;
                if let (Op::Elem, Some(v)) = (i.op, b.args(id)[0].as_value()) {
                    let ty = t.types.get(b.values[v]);
                    let is_large = matches!(
                        ty,
                        Type::Array { .. }
                            | Type::LateArray { .. }
                            | Type::Matrix { .. }
                            | Type::CoopVec { .. }
                            | Type::CoopMat { .. }
                    );
                    indexed[v] = strict && is_large;
                }
            }
        }
        if !any {
            continue;
        }
        let new = Copier::run(
            b,
            &mut Indexer {
                t: &mut t,
                strict,
                globals: &globals,
                indexed,
                vars: Map::new(),
                ready: false,
            },
        );
        f.body = new;
    }
}

struct Indexer<'a, 'b> {
    t: &'a mut Tables<'b>,
    strict: bool,
    globals: &'a Map<ConstId, GlobalId>,
    /// Values that some index is applied to which is not a constant.
    indexed: Table<ValueId, bool>,
    /// The variables that hold them.
    vars: Map<ValueId, Val>,
    /// Whether these have been made.
    ready: bool,
}

impl Indexer<'_, '_> {
    fn variable(&mut self, c: C, ty: TypeId) -> Val {
        let ptr = Facts::<Mono>::local(self.t, ty);
        c.out.val(Op::Var, 0, &[], ptr)
    }
    fn read(&mut self, c: C, from: Val, index: Val, space: Space, ty: TypeId) -> Val {
        let to = self.t.types.ptr(ty, space);
        let at = c.out.val(Op::ElemPtr, 0, &[from, index], to);
        c.out.val(Op::Load, 0, &[at], ty)
    }
}

impl Edit<Mono, Mono> for Indexer<'_, '_> {
    fn ty(&mut self, ty: TypeId) -> TypeId {
        ty
    }
    fn constant(&mut self, k: ConstId) -> Val {
        Val::constant(k)
    }
    fn callee(&mut self, f: FuncId) -> FuncId {
        f
    }
    fn inst(&mut self, c: &mut Copier<'_, Mono, Mono>, id: InstId) -> bool {
        let src = c.src;
        let i = src.insts[id];
        if !matches!(i.op, Op::Elem | Op::WithElem) {
            return false;
        }
        let args = src.args(id);
        if Facts::<Mono>::number(self.t, args[1]).is_some() {
            return false;
        }
        let v = i.results.first().expect("an element is a result");
        let new = c.vals(args, self);
        let x = if i.op == Op::WithElem {
            let ty = src.values[v];
            if !self.strict || self.t.types.get(ty).width().is_some() {
                return false;
            }
            // Each change starts from the old value, so it needs a variable of its own.
            let elem = Facts::<Mono>::ty_of(self.t, &c.out, new[2]);
            let var = self.variable(c, ty);
            c.out.emit(Op::Store, 0, &[var, new[0]], &[]);
            let to = self.t.types.ptr(elem, Space::Local);
            let at = c.out.val(Op::ElemPtr, 0, &[var, new[1]], to);
            c.out.emit(Op::Store, 0, &[at, new[2]], &[]);
            c.out.val(Op::Load, 0, &[var], ty)
        } else if let Some(g) = args[0].as_const().and_then(|k| self.globals.get(&k)) {
            let from = Val::constant(self.t.consts.add(Const::Global(*g)));
            self.read(c, from, new[1], Space::Private, src.values[v])
        } else if let Some(&var) = args[0].as_value().and_then(|v| self.vars.get(&v)) {
            self.read(c, var, new[1], Space::Local, src.values[v])
        } else {
            return false;
        };
        c.map(v, x);
        self.made(c, i.results);
        true
    }
    fn made(&mut self, c: &mut Copier<'_, Mono, Mono>, old: slag_base::Range<ValueId>) {
        if !self.ready {
            self.ready = true;
            // The second region of a loop sees the parameters of the first, but not a variable that is made there.
            // So all variables are made at the start of the function, when this runs for its parameters.
            for (v, _) in self.indexed.iter().filter(|v| *v.1) {
                let ptr = Facts::<Mono>::local(self.t, c.src.values[v]);
                let var = c.out.val(Op::Var, 0, &[], ptr);
                self.vars.insert(v, var);
            }
        }
        for v in old.iter().filter(|v| self.indexed[*v]) {
            let new = c.val(Val::value(v), &mut Same);
            c.out.emit(Op::Store, 0, &[self.vars[&v], new], &[]);
        }
    }
}

/// Changes nothing.
struct Same;

impl Edit<Mono, Mono> for Same {
    fn ty(&mut self, ty: TypeId) -> TypeId {
        ty
    }
    fn constant(&mut self, k: ConstId) -> Val {
        Val::constant(k)
    }
    fn callee(&mut self, f: FuncId) -> FuncId {
        f
    }
    fn inst(&mut self, _: &mut Copier<'_, Mono, Mono>, _: InstId) -> bool {
        false
    }
}

// Scalars.

/// Reports the types that a target does not have. The module contains only what is used.
pub fn missing_types<P: Expanded>(m: &Module<P>, platform: &Platform, diags: &mut Diags) {
    let device = |t: TypeId| matches!(m.types.get(t), Type::Ptr { space, .. } if space.is_device());
    if matches!(platform.lang, Lang::Hlsl | Lang::Dxil | Lang::Wgsl)
        && m.types.iter().any(|(id, _)| device(id))
    {
        let place = place_of(m, &device);
        let what = text!("pointers to buffers on {}", platform.lang.name());
        diags.push(Diag::unsupported(place, what));
    }
    if let Some(place) = unknown_text(m) {
        diags.push(Diag::unsupported(
            place,
            "a text that is known only when the shader runs",
        ));
    }
    let missing = |t: TypeId| match m.types.get(t) {
        Type::CoopMat { .. } => !platform.has_coop_mat(),
        t => t.is_coop_matrix_or_tensor() && !platform.has_tensors(),
    };
    if let Some((t, _)) = m.types.iter().find(|(t, _)| missing(*t)) {
        let what = match m.types.get(t) {
            Type::CoopMat { .. } => "cooperative matrices",
            _ => "layouts and views of tensors",
        };
        let place = place_of(m, &missing);
        let is_too_old = platform.lang.is_d3d() && matches!(m.types.get(t), Type::CoopMat { .. });
        diags.push(match is_too_old {
            true => platform.too_old((6, 10), "a cooperative matrix", place),
            false => Diag::unsupported(place, text!("{what} on {}", platform.lang.name())),
        });
    }
    if platform.has_scalar(Scalar::F64) {
        doubles::report_missing(m, diags);
    }
    missing_texels(m, platform, diags);
    let mut seen: Set<Scalar> = Set::new();
    for (_, t) in m.types.iter() {
        let Some(s) = t.scalar() else {
            continue;
        };
        if platform.has_scalar(s) || !seen.insert(s) {
            continue;
        }
        let is = |t: TypeId| m.types.get(t).scalar() == Some(s);
        let place = place_of(m, &is);
        let narrow = platform.lang == Lang::Wgsl && matches!(s, Scalar::I16 | Scalar::U16);
        let code = if narrow { 56103 } else { 55200 };
        diags.push(
            Diag::error(
                code,
                place,
                text!(
                    "the type `{}` does not exist on {}",
                    s.name(),
                    platform.lang.name()
                ),
            )
            .help("use a type of 32 bits, or leave this entry point out for this target"),
        );
    }
}

/// Reports the textures that the target does not have, and those of numbers that it has only elsewhere.
fn missing_texels<P: Expanded>(m: &Module<P>, platform: &Platform, diags: &mut Diags) {
    let lang = platform.lang;
    let notes = |t: TypeId| matches!(m.types.get(t), Type::Texture(t) if t.access.is_feedback());
    if !lang.is_d3d() && lang != Lang::Interp && m.types.iter().any(|(t, _)| notes(t)) {
        let what = "only Direct3D has textures that note how others are sampled";
        diags.push(Diag::error(41400, place_of(m, &notes), what).help(
            "write the levels and places that shaders read into a buffer or a 'RWTexture2D<uint>'",
        ));
    }
    let texel = |t: TypeId| match m.types.get(t) {
        Type::Texture(t) => Some((m.types.get(t.elem).scalar()?, t.is_storage())),
        _ => None,
    };
    let is_missing = |s: Scalar, is_storage: bool| match s {
        Scalar::F64 => matches!(lang, Lang::Spirv | Lang::Glsl),
        Scalar::I64 | Scalar::U64 => lang == Lang::Glsl && !is_storage,
        _ => false,
    };
    let mut seen: Set<Scalar> = Set::new();
    for (id, _) in m.types.iter() {
        let Some((s, is_storage)) = texel(id) else {
            continue;
        };
        if !is_missing(s, is_storage) || !seen.insert(s) {
            continue;
        }
        let is = |t: TypeId| texel(t).is_some_and(|(o, i)| o == s && is_missing(o, i));
        let place = place_of(m, &is);
        let what = text!("{} has no textures of '{}'", lang.name(), s.name());
        let (what, help) = match s {
            Scalar::F64 => (
                what,
                "use a buffer, or keep the bits in texels of 'uint2' and join them with 'asdouble'",
            ),
            _ => (
                text!("{what} that are sampled or only read"),
                "use a 'RWTexture', which becomes a storage image that the host binds as one",
            ),
        };
        diags.push(Diag::error(41400, place, what).help(help));
    }
}

/// Where a text is used that is not a constant. Shaders cannot hold one, so there is nothing to print or compare.
fn unknown_text<P: Expanded>(m: &Module<P>) -> Option<Span> {
    let is = |t: TypeId| matches!(m.types.get(t), Type::String);
    if let Some(place) = first_value(m, &is) {
        return Some(place);
    }
    for (_, f) in m.funcs.iter() {
        if f.body.params().iter().any(|v| is(f.body.values[v])) {
            return Some(f.span);
        }
    }
    let inside = |t: Type| match t {
        Type::Ptr { to, .. } => is(to),
        Type::Array { elem, .. }
        | Type::LateArray { elem, .. }
        | Type::RuntimeArray { elem, .. }
        | Type::ConstantBuffer { elem, .. }
        | Type::ParameterBlock { elem, .. }
        | Type::StructuredBuffer { elem, .. } => is(elem),
        _ => false,
    };
    let field = |(_, s): (StructId, &StructDef)| {
        let has = s.fields.iter().any(|f| is(f.ty));
        has.then_some(s.span)
    };
    let other = || m.types.iter().any(|(_, t)| inside(t));
    let field = m.structs.iter().find_map(field);
    field.or_else(|| other().then(|| place_of(m, &is)))
}

/// Where such a type comes into the program, for a message about it.
///
/// Best is a variable of the whole program that has it, because the declaration says the type that has to change.
/// Next is an instruction that makes a value of it, then the struct that names it, then whatever leads to it.
/// A type that only the host's data has still belongs to an entry point, so there is always a place.
pub fn place_of<P: Expanded>(m: &Module<P>, is: &dyn Fn(TypeId) -> bool) -> Span {
    let named = |(_, s): (StructId, &StructDef)| {
        let has = s.fields.iter().any(|f| is(f.ty));
        has.then_some(s.span)
    };
    let leads = |t: TypeId| leads_to(m, t, is);
    let declared = |(_, g): (GlobalId, &Global)| {
        let mut t = g.ty;
        while let Type::Array { elem, .. } | Type::LateArray { elem, .. } = m.types.get(t) {
            t = elem;
        }
        is(t).then_some(g.span)
    };
    let global = |(_, g): (GlobalId, &Global)| leads(g.ty).then_some(g.span);
    let func = |(_, f): (FuncId, &Func<P>)| {
        let given = f.body.params().iter().map(|v| f.body.values[v]);
        given.chain([f.result]).any(leads).then_some(f.span)
    };
    let known = |at: &Span| *at != Span::NONE;
    let found = m.globals.iter().filter_map(declared).find(known);
    let found = found.or_else(|| first_value(m, is).filter(known));
    let found = found.or_else(|| m.structs.iter().filter_map(named).find(known));
    let found = found.or_else(|| first_value(m, &leads).filter(known));
    let found = found.or_else(|| m.globals.iter().filter_map(global).find(known));
    let found = found.or_else(|| m.funcs.iter().filter_map(func).find(known));
    let mut entries = m.entries.iter().map(|(_, e)| m.funcs[e.func].span);
    found.or_else(|| entries.find(known)).unwrap_or(Span::NONE)
}

/// Whether a type is one of those that are asked for, or holds or points to one.
fn leads_to<P: Expanded>(m: &Module<P>, t: TypeId, is: &dyn Fn(TypeId) -> bool) -> bool {
    let mut open = List::from([t]);
    let mut seen: Set<TypeId> = Set::new();
    while let Some(t) = open.pop() {
        if is(t) {
            return true;
        }
        if !seen.insert(t) {
            continue;
        }
        let mut ty = m.types.get(t);
        match ty {
            Type::Struct(s) => open.extend(m.structs[s].fields.iter().map(|f| f.ty)),
            _ => open.extend(ty.inner_mut().map(|t| *t)),
        }
    }
    false
}

/// The first instruction that makes a value of such a type.
pub fn first_value<P: Expanded>(m: &Module<P>, is: &dyn Fn(TypeId) -> bool) -> Option<Span> {
    for (_, f) in m.funcs.iter() {
        for &i in f.body.order.as_slice() {
            let i = &f.body.insts[i];
            if i.results.iter().any(|v| is(f.body.values[v])) {
                return Some(Span::at(i.loc, 1));
            }
        }
    }
    None
}
