//! Lists of constants: tables that a program searches, and variables that choose among them.

use super::*;

/// The most numbers that a list has, so that a failure is easy to read.
const MOST: u32 = 24;

impl Gen<'_> {
    /// Adds types of lists, and tables of them that nobody writes.
    pub fn tables(&mut self) {
        // With only two numbers there are more zeros, and some compilers lose what stands beside them.
        self.different = [2, 6][self.r.below(2)];
        for k in 0..3 {
            let t = self.list(k);
            if !self.lists.contains(&t) {
                self.lists.push(t);
            }
        }
        for k in 0..2 + self.r.below(2) {
            let mut t = self.lists[self.r.below(self.lists.len())];
            if self.r.chance(70) {
                let len = 2 + self.r.below(2) as u32;
                t = self.m.types.array(t, len);
            }
            let name = self.names.add(&format!("t{k}"));
            // One that nobody writes is a constant too.
            let is_static = self.r.chance(30);
            let kind = match is_static {
                true => GlobalKind::Static,
                false => GlobalKind::Const,
            };
            let init = self.constant_list(t);
            let g = self.m.globals.push(Global {
                init: Some(init),
                ..global(name, t, kind, Space::Private)
            });
            let at = self.m.global_addr(g);
            self.tables.push((at, t));
        }
    }

    /// A type that holds lists of numbers. `form` says what is outermost.
    fn list(&mut self, form: usize) -> TypeId {
        loop {
            let t = match form {
                // Compilers treat a list in another way when it is too long for the registers.
                0 if self.r.chance(10) => {
                    let elem = self.scalar();
                    let len = 33 + self.r.below(8) as u32;
                    return self.m.types.array(elem, len);
                }
                0 => {
                    let elem = self.number();
                    self.array(elem)
                }
                1 => {
                    let inner = self.number();
                    let inner = self.array(inner);
                    self.array(inner)
                }
                _ => {
                    let [a, b] = [self.number(), self.number()];
                    let list = self.array(b);
                    let fields = [("x", a), ("list", list), ("y", b)];
                    let first = self.r.below(2);
                    let s = self.record("Lists", &fields[first..]);
                    if self.r.chance(50) { self.array(s) } else { s }
                }
            };
            if self.numbers_in(t) <= MOST {
                return t;
            }
        }
    }
    fn array(&mut self, elem: TypeId) -> TypeId {
        let len = match self.r.chance(10) {
            true => 1,
            false => 2 + self.r.below(3) as u32,
        };
        self.m.types.array(elem, len)
    }
    fn record(&mut self, name: &str, fields: &[(&str, TypeId)]) -> TypeId {
        let fields = fields.iter();
        let s = StructDef {
            declared: None,
            outside: None,
            keeps: false,
            name: self.names.add(name),
            fields: fields
                .map(|(n, t)| Field::new(self.names.add(n), *t))
                .collect(),
            memory: None,
            span: slag_base::Span::NONE,
            note: None,
        };
        let s = self.m.structs.push(s);
        self.m.types.add(Type::Struct(s))
    }
    fn scalar(&mut self) -> TypeId {
        let all = [
            Scalar::F32,
            Scalar::I32,
            Scalar::U32,
            Scalar::F16,
            Scalar::Bool,
        ];
        self.m.types.scalar(all[self.r.below(5)])
    }
    /// A number, a vector, or a struct that has nothing else.
    fn number(&mut self) -> TypeId {
        let mut t = self.scalar();
        if self.r.chance(25)
            && let Type::Scalar(s) = self.m.ty(t)
        {
            let n = 2 + self.r.below(3) as u32;
            t = self.m.types.vector(s, n);
        }
        match self.r.chance(15) {
            true => self.record("Alone", &[("n", t)]),
            false => t,
        }
    }
    fn numbers_in(&self, t: TypeId) -> u32 {
        match self.m.ty(t) {
            Type::Vector(_, n) => n as u32,
            Type::Array { elem, len, .. } => len * self.numbers_in(elem),
            Type::Struct(s) => {
                let fields = &self.m.structs[s].fields;
                fields.iter().map(|f| self.numbers_in(f.ty)).sum()
            }
            _ => 1,
        }
    }

    /// A constant whose numbers are small, so that many lists share some of them.
    fn constant_list(&mut self, t: TypeId) -> ConstId {
        if self.r.chance(5) {
            return self.m.consts.add(Const::Zero(t));
        }
        let parts: Vec<TypeId> = match self.m.ty(t) {
            Type::Scalar(s) => {
                let n = self.r.below(self.different) as u64;
                let bits = match s {
                    Scalar::Bool => n & 1,
                    _ if s.is_float() => super::super::eval::float_bits(s, n as f64),
                    _ => n,
                };
                let k = self.m.scalar_const(s, bits);
                return k.as_const().expect("a number that is known");
            }
            Type::Vector(s, n) => vec![self.m.types.scalar(s); n as usize],
            Type::Array { elem, len, .. } => vec![elem; len as usize],
            Type::Struct(s) => self.m.structs[s].fields.iter().map(|f| f.ty).collect(),
            t => unreachable!("{t:?}"),
        };
        let parts = parts.into_iter().map(|t| self.constant_list(t)).collect();
        self.m.consts.add(Const::Composite(t, parts))
    }

    /// A way to something of the type in a table or in a variable that holds lists.
    fn place_of(&mut self, t: TypeId) -> Option<Val> {
        let roots: Vec<(Val, TypeId)> = self.held.iter().chain(&self.tables).copied().collect();
        for _ in 0..8 {
            let (mut p, mut ty) = roots[self.r.below(roots.len())];
            while ty != t {
                let Some(next) = self.inner_place((p, ty)) else {
                    break;
                };
                (p, ty) = next;
            }
            if ty == t {
                return Some(p);
            }
        }
        None
    }
    /// The next step into a list or struct. Most numbers of elements are not known.
    fn inner_place(&mut self, at: (Val, TypeId)) -> Option<(Val, TypeId)> {
        let n = self.parts_of(at.1)?;
        if let Type::Struct(_) = self.m.ty(at.1) {
            let k = self.r.below(n as usize) as u32;
            return Some(self.step(at, k));
        }
        let index = self.late_index(n);
        Some(self.element(at, index))
    }
    /// The number of elements, components or fields.
    fn parts_of(&self, ty: TypeId) -> Option<u32> {
        Some(match self.m.ty(ty) {
            Type::Array { len, .. } => len,
            Type::Vector(_, n) => n as u32,
            Type::Struct(s) => self.m.structs[s].fields.len() as u32,
            _ => return None,
        })
    }
    /// The step to the part with this number.
    fn step(&mut self, (p, ty): (Val, TypeId), k: u32) -> (Val, TypeId) {
        let Type::Struct(s) = self.m.ty(ty) else {
            let k = self.m.uint(k);
            return self.element((p, ty), k);
        };
        let to = self.m.structs[s].fields[k as usize].ty;
        let at = self.m.types.ptr(to, self.space(p));
        (self.b.val(Op::FieldPtr, k, &[p], at), to)
    }
    fn element(&mut self, (p, ty): (Val, TypeId), index: Val) -> (Val, TypeId) {
        let to = match self.m.ty(ty) {
            Type::Array { elem, .. } => elem,
            Type::Vector(s, _) => self.m.types.scalar(s),
            t => unreachable!("{t:?} has no elements"),
        };
        let at = self.m.types.ptr(to, self.space(p));
        (self.b.val(Op::ElemPtr, 0, &[p, index], at), to)
    }

    /// A new variable that only ever gets constants, one part after the other.
    fn filled(&mut self) {
        // In a short one the program soon finds the part that has changed.
        let mut t = self.lists[self.r.below(self.lists.len())];
        for &other in &self.lists {
            if self.r.chance(80) && self.numbers_in(other) < self.numbers_in(t) {
                t = other;
            }
        }
        let name = self.names.add(&format!("f{}", self.held.len()));
        let ty = self.m.types.ptr(t, Space::Local);
        let v = self.b.val(Op::Var, name.0, &[], ty);
        self.fill_parts((v, t));
        self.held.push((v, t));
        self.filled.push(v);
    }
    /// Stores a constant in each part, or in the parts of a part.
    fn fill_parts(&mut self, at: (Val, TypeId)) {
        for k in 0..self.parts_of(at.1).unwrap_or(0) {
            if self.o.undefined && self.r.chance(3) {
                continue;
            }
            let part = self.step(at, k);
            match self.parts_of(part.1).is_some() && self.r.chance(30) {
                true => self.fill_parts(part),
                false => self.fill_one(part),
            }
        }
    }
    /// Mostly one of these variables, as long as there is one.
    fn some_filled(&mut self) -> Option<(Val, TypeId)> {
        let all = self.held.iter().filter(|h| self.filled.contains(&h.0));
        let all: Vec<(Val, TypeId)> = all.copied().collect();
        (!all.is_empty() && self.r.chance(60)).then(|| all[self.r.below(all.len())])
    }
    fn fill_one(&mut self, (p, t): (Val, TypeId)) {
        let k = Val::constant(self.constant_list(t));
        self.b.emit(Op::Store, 0, &[p, k], &[]);
    }
    /// Changes something in such a variable. The program itself says where.
    fn refill(&mut self, mut at: (Val, TypeId)) {
        while let Some(n) = self.parts_of(at.1).filter(|_| self.r.chance(70)) {
            if let Type::Vector(s, n) = self.m.ty(at.1)
                && self.r.chance(40)
            {
                // Two components at once, in any order.
                let first = self.r.below(n as usize) as u32;
                let other = (first + 1 + self.r.below(n as usize - 1) as u32) % n as u32;
                let two = self.m.types.vector(s, 2);
                let k = Val::constant(self.constant_list(two));
                let mask = Swizzle::new(&[first, other]).0;
                self.b.emit(Op::StoreSwizzle, mask, &[at.0, k], &[]);
                return;
            }
            let k = self.r.below(n as usize) as u32;
            at = self.step(at, k);
        }
        self.fill_one(at);
    }
    pub fn late_index(&mut self, n: u32) -> Val {
        let uint = self.m.types.scalar(Scalar::U32);
        let late: Vec<Val> = self
            .vals
            .iter()
            .filter(|v| v.1 == uint)
            .map(|v| v.0)
            .collect();
        if self.r.chance(30) || late.is_empty() {
            return self.index(n);
        }
        let x = late[self.r.below(late.len())];
        let n = self.m.uint(n);
        self.b.val(Op::Rem, 0, &[x, n], uint)
    }

    /// A list, mostly one that is a constant.
    pub fn list_value(&mut self, t: TypeId) -> Val {
        match self.r.below(20) {
            0..8 => Val::constant(self.constant_list(t)),
            8..14 => match self.place_of(t) {
                Some(p) => self.b.val(Op::Load, 0, &[p], t),
                None => Val::constant(self.constant_list(t)),
            },
            14 | 15 => {
                // One of several, as the program takes it out of a list that has no address.
                let len = 2 + self.r.below(2) as u32;
                let all = self.m.types.array(t, len);
                let all = match self.place_of(all) {
                    Some(p) if self.r.chance(50) => self.b.val(Op::Load, 0, &[p], all),
                    _ => Val::constant(self.constant_list(all)),
                };
                let i = self.late_index(len);
                self.b.val(Op::Elem, 0, &[all, i], t)
            }
            16 | 17 => {
                let bool_ = self.m.types.scalar(Scalar::Bool);
                let c = self.value(bool_, 1);
                let [a, b] = [self.list_value(t), self.list_value(t)];
                self.b.val(Op::Select, 0, &[c, a, b], t)
            }
            _ => {
                let same: Vec<Val> = self.vals.iter().filter(|v| v.1 == t).map(|v| v.0).collect();
                match same.is_empty() {
                    true => Val::constant(self.constant_list(t)),
                    false => same[self.r.below(same.len())],
                }
            }
        }
    }

    pub fn is_about_lists(&mut self) -> bool {
        self.o.lists > 0 && self.r.chance(self.o.lists)
    }
    /// One statement about lists: a new variable, another list for one, or a number that the program looks for.
    pub fn listed(&mut self) {
        if self.held.is_empty() || self.r.chance(25) {
            if self.r.chance(50) {
                return self.filled();
            }
            let t = self.lists[self.r.below(self.lists.len())];
            let name = self.names.add(&format!("h{}", self.held.len()));
            let ty = self.m.types.ptr(t, Space::Local);
            let v = self.b.val(Op::Var, name.0, &[], ty);
            if !(self.o.undefined && self.r.chance(8)) {
                let x = self.list_value(t);
                self.b.emit(Op::Store, 0, &[v, x], &[]);
            }
            return self.held.push((v, t));
        }
        if self.r.chance(45) {
            if let Some(at) = self.some_filled() {
                return self.refill(at);
            }
            let (p, t) = self.held[self.r.below(self.held.len())];
            if self.filled.contains(&p) {
                return self.refill((p, t));
            }
            let x = self.list_value(t);
            // A variable of which a part gets something else holds more than constants.
            if self.r.chance(10)
                && let Some((p, t)) = self.inner_place((p, t))
            {
                let x = match self.m.ty(t) {
                    Type::Array { .. } | Type::Struct(_) => self.list_value(t),
                    _ => Val::constant(self.constant_list(t)),
                };
                self.b.emit(Op::Store, 0, &[p, x], &[]);
                return;
            }
            self.b.emit(Op::Store, 0, &[p, x], &[]);
            return;
        }
        let roots = self.held.len() + self.tables.len();
        let k = self.r.below(roots + 1);
        let from = match self.held.iter().chain(&self.tables).nth(k) {
            Some(&from) => from,
            None => self.held[0],
        };
        let mut at = self.some_filled().unwrap_or(from);
        while let Some(next) = self.inner_place(at) {
            at = next;
        }
        let (p, t) = at;
        let x = self.b.val(Op::Load, 0, &[p], t);
        self.vals.push((x, t));
        self.tell(x, t);
    }
    /// Shows a small number that is not negative.
    fn tell(&mut self, x: Val, t: TypeId) {
        let uint = self.m.types.scalar(Scalar::U32);
        let [zero, one] = [self.m.uint(0), self.m.uint(1)];
        let n = match self.m.ty(t) {
            Type::Scalar(Scalar::Bool) => self.b.val(Op::Select, 0, &[x, one, zero], uint),
            _ if t == uint => x,
            _ => self.b.val(Op::Cast, 0, &[x], uint),
        };
        let i = self.index(8);
        let at = self.m.global_addr(self.out);
        let ty = self.m.types.ptr(uint, Space::Private);
        let p = self.b.val(Op::ElemPtr, 0, &[at, i], ty);
        self.b.emit(Op::Store, 0, &[p, n], &[]);
    }
}
