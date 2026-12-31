//! Terms: the types, constants and proofs of the program before generics are expanded.
//!
//! Almost everything is a declaration with arguments, [`Term::Ref`].
//! `float`, `vector<float, 3>`, a struct, a function and the fact that a struct conforms to an interface all have this form.
//! Each term exists once, so two terms are the same exactly when their ids are equal.
//!
//! # Generic parameters
//!
//! A declaration sees the parameters of everything around it as one flat list, outermost first.
//! At each level the types and values come first, followed by the proofs of the constraints on them.
//! An interface adds one more level with two entries: the type that conforms, and the proof that it does.
//! [`Term::Param`] is a position in this list, and the arguments of a [`Term::Ref`] fill exactly this list.

mod ends;
mod packs;

pub use ends::{BadShape, Shape};

use crate::types::Scalar;
use slag_base::map::hash_of;
use slag_base::{Id, List, Map, Name, Set, id};

id!(
    TermId,
    /// An interned list of terms.
    ListId,
    /// A declaration. Numbers are unique in a session, and the core library has the first ones.
    Sym
);

impl TermId {
    /// The term of something that was wrong and has been reported.
    pub const ERROR: TermId = TermId(0);
    pub const VOID: TermId = TermId(1);
    pub const TYPE: TermId = TermId(2);
    pub const INIT_LIST: TermId = TermId(3);
    pub const UNSIZED: TermId = TermId(4);
    pub const REFL: TermId = TermId(5);
    pub const NONE: TermId = TermId(6);
    pub const NULL: TermId = TermId(7);
    pub const OVERLOAD: TermId = TermId(8);
    pub const STRING: TermId = TermId(9);
    pub const SCALARS: u32 = 10;
    /// `intptr_t` and `uintptr_t`, which are types of their own although their values are those of other integers.
    pub const INT_PTR: TermId = TermId(TermId::SCALARS + Scalar::ALL.len() as u32);
    pub const UINT_PTR: TermId = TermId(TermId::INT_PTR.0 + 1);
    pub fn scalar(s: Scalar) -> TermId {
        TermId(TermId::SCALARS + s as u32)
    }
    /// The values of a number type. Only comparing terms tells whether two types are the same.
    pub fn as_scalar(self) -> Option<Scalar> {
        match self {
            TermId::INT_PTR => Some(Scalar::I64),
            TermId::UINT_PTR => Some(Scalar::U64),
            t => Scalar::ALL
                .get(t.0.wrapping_sub(TermId::SCALARS) as usize)
                .copied(),
        }
    }
    /// Whether this is one of the integers that can hold any address.
    pub fn is_address_number(self) -> bool {
        matches!(self, TermId::INT_PTR | TermId::UINT_PTR)
    }
    pub const BOOL: TermId = TermId(TermId::SCALARS);
    pub fn is_error(self) -> bool {
        self == TermId::ERROR
    }
}

impl ListId {
    pub const EMPTY: ListId = ListId(0);
}

impl Sym {
    pub const NONE: Sym = Sym(0);
    pub fn is_none(self) -> bool {
        self == Sym::NONE
    }
}

impl Default for Sym {
    fn default() -> Self {
        Sym::NONE
    }
}

/// How a parameter of a function type is passed.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug, Default)]
#[repr(u8)]
pub enum Pass {
    #[default]
    In,
    Out,
    InOut,
    Ref,
    ConstRef,
}

impl Pass {
    pub fn text(self) -> &'static str {
        match self {
            Pass::In => "",
            Pass::Out => "out ",
            Pass::InOut => "inout ",
            Pass::Ref => "__ref ",
            Pass::ConstRef => "__constref ",
        }
    }
    /// Whether the function can change the argument.
    pub fn writes(self) -> bool {
        matches!(self, Pass::Out | Pass::InOut | Pass::Ref)
    }
}

/// Integer arithmetic on values that are not known yet.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
#[repr(u8)]
pub enum Calc {
    Add,
    Sub,
    Mul,
    Div,
    Rem,
    Shl,
    Shr,
    And,
    Or,
    Xor,
    Lt,
    Le,
    Eq,
    Ne,
    LogicAnd,
    LogicOr,
    Neg,
    BitNot,
    Not,
    /// `cond ? a : b`
    Select,
    /// Converts to the type of the term.
    Cast,
    /// The number of elements of a pack.
    Count,
    SizeOf,
    AlignOf,
    /// Whether a proof exists. A constraint that is optional may have none.
    Holds,
    /// Whether two types are the same.
    Same,
    /// The one of the arguments that fits the target best. They are the numbers of capabilities, and [`crate::Cap::DEFAULT`].
    ///
    /// Only the expansion of a program knows its value.
    Target,
    /// The same for the stage of the entry point.
    Stage,
    /// Always [`crate::Cap::DEFAULT`]. The arguments are capabilities that the target has to have where this is reached.
    Demand,
    /// The value of the variable that is the argument. The host sets it when it makes a pipeline, so not even the finished program knows it.
    Specialized,
    /// The same for a variable that the program computes when it starts.
    Read,
}

#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub enum Term {
    Error,
    Void,
    /// The type of an expression that names a type.
    Type,
    /// The type of `{ ... }` before it is converted.
    InitList,
    /// The length of `T[]`.
    Unsized,
    /// The proof that something equals itself.
    Refl,
    /// The type of `none` before it is converted.
    NoneType,
    NullType,
    /// The type of a set of functions from which none has been chosen.
    Overload,
    String,
    Scalar(Scalar),
    /// `intptr_t` or `uintptr_t`.
    AddressNumber {
        is_signed: bool,
    },
    /// A declaration with the arguments for all parameters that it sees.
    Ref {
        sym: Sym,
        args: ListId,
    },
    Param(u32),
    /// What the proof `witness` has for the requirement `req` of the interface.
    /// `args` are the arguments of the requirement's own parameters.
    Proj {
        witness: TermId,
        req: Sym,
        args: ListId,
    },
    Func {
        params: ListId,
        result: TermId,
        throws: TermId,
    },
    /// The type of a parameter that is not passed by value, in the parameters of a [`Term::Func`].
    Mode {
        pass: Pass,
        ty: TermId,
    },
    /// A value of any type that conforms to an interface, together with its proof.
    /// This differs from the interface itself, which is no type of values.
    Dyn(TermId),
    /// A scalar, or a case of an enum. The bits are those of [`Scalar::wrap`].
    Value {
        ty: TermId,
        bits: u64,
    },
    Text(Name),
    /// A constant with parts.
    Composite {
        ty: TermId,
        items: ListId,
    },
    Calc {
        op: Calc,
        ty: TermId,
        args: ListId,
    },
    /// Several terms that stand for one pack parameter. An entry that is a [`Term::Expand`] stands for several more.
    Pack(ListId),
    /// The pattern, once for each element of the pack `over`.
    ///
    /// The pattern does not have to contain a pack: `expand f(each x)` has the type that `f` returns, whatever `x` is.
    Expand {
        pattern: TermId,
        over: TermId,
    },
    /// One element of a pack inside [`Term::Expand`]. `out` tells how many more expansions lie between the two.
    Each {
        pack: TermId,
        out: u8,
    },
    /// The first or the last element of a pack.
    End {
        pack: TermId,
        last: bool,
    },
    /// A pack without that element.
    Trim {
        pack: TermId,
        last: bool,
    },
    /// The type `empty` when the pack has no elements, and otherwise `filled`. Proofs can be chosen in the same way.
    Branch {
        pack: TermId,
        empty: TermId,
        filled: TermId,
    },
    /// The dimensions of a tensor that an operation makes of others.
    Shape {
        op: Shape,
        args: ListId,
    },
    /// `unorm` or `snorm` on the element of a texture.
    Norm {
        signed: bool,
        ty: TermId,
    },
    /// The type or proof found by opening a box. The number is unique in a function.
    Opened {
        id: u32,
        interface: TermId,
        proof: bool,
    },
}

/// Lists of terms, each stored once.
#[derive(Clone, Default, Debug)]
struct Lists {
    items: List<TermId>,
    ranges: List<(u32, u32)>,
    slots: List<u32>,
}

impl Lists {
    fn get(&self, id: ListId) -> &[TermId] {
        let (a, b) = self.ranges[id.index()];
        &self.items[a as usize..b as usize]
    }
    fn find(&self, terms: &[TermId]) -> Result<ListId, usize> {
        if self.slots.is_empty() {
            return Err(0);
        }
        let mask = self.slots.len() - 1;
        let mut at = hash_of(terms) as usize & mask;
        loop {
            match self.slots[at] {
                u32::MAX => return Err(at),
                i if self.get(ListId(i)) == terms => return Ok(ListId(i)),
                _ => at = (at + 1) & mask,
            }
        }
    }
    fn add(&mut self, terms: &[TermId]) -> ListId {
        if let Ok(id) = self.find(terms) {
            return id;
        }
        if (self.ranges.len() + 1) * 4 > self.slots.len() * 3 {
            let size = (self.slots.len() * 2).max(64);
            self.slots.clear();
            self.slots.resize(size, u32::MAX);
            for i in 0..self.ranges.len() as u32 {
                let mut at = hash_of(self.get(ListId(i))) as usize & (size - 1);
                while self.slots[at] != u32::MAX {
                    at = (at + 1) & (size - 1);
                }
                self.slots[at] = i;
            }
        }
        let at = self.find(terms).err().unwrap_or(0);
        let id = ListId(self.ranges.len() as u32);
        let start = self.items.len() as u32;
        self.items.extend_from_slice(terms);
        self.ranges.push((start, self.items.len() as u32));
        self.slots[at] = id.0;
        id
    }
}

/// What can be said about a term without looking inside it again.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
struct Info {
    /// One more than the largest parameter in the term, or 0 when it has none.
    params: u32,
    error: bool,
    /// There is something that only the declarations can answer: a [`Term::Proj`] or the size of a type.
    proj: bool,
    /// There is a [`Term::Opened`].
    opened: bool,
    /// There is a declaration that means something else in the finished program.
    late: bool,
    /// There is a [`Calc::Specialized`] or a [`Calc::Read`].
    specialized: bool,
    /// There is a [`Calc::Read`].
    read: bool,
    /// There is a [`Term::Shape`].
    shape: bool,
    /// How many expansions have to lie around the term, so that each [`Term::Each`] in it has its own.
    each: u8,
    /// How many terms lie in each other, the term itself included.
    height: u8,
}

/// All terms of a session.
#[derive(Clone, Debug)]
pub struct Terms {
    terms: Map<Term, Info>,
    lists: Lists,
    /// Results of [`Terms::subst`], which often repeats itself.
    cache: Map<(TermId, ListId), TermId>,
    /// Results of [`Terms::identity`], which every name inside of a generic declaration asks for.
    identities: Map<u32, ListId>,
    was_too_high: bool,
    /// Declarations that only the finished program gives a meaning, such as `extern` constants.
    late: Set<Sym>,
    was_too_long: bool,
}

impl Default for Terms {
    fn default() -> Self {
        Terms::new()
    }
}

impl Terms {
    /// How many terms may lie in each other. Upstream has the same limit for types.
    ///
    /// Whoever looks into a term calls itself for the terms inside, and the stacks of threads on phones are small.
    /// Generic code can make a larger type out of each type, so without a limit this would not end either.
    pub const MAX_HEIGHT: u8 = 128;
    /// How many elements a pack may have.
    ///
    /// Generic code can make a pack that is twice as long out of each pack, so a short program could fill the memory.
    pub const MAX_PACK: usize = 1 << 16;

    pub fn new() -> Terms {
        let mut t = Terms {
            terms: Map::new(),
            lists: Lists::default(),
            cache: Map::new(),
            identities: Map::new(),
            was_too_high: false,
            late: Set::new(),
            was_too_long: false,
        };
        t.lists.add(&[]);
        // The constants in `TermId` name these by position.
        for term in [
            Term::Error,
            Term::Void,
            Term::Type,
            Term::InitList,
            Term::Unsized,
            Term::Refl,
            Term::NoneType,
            Term::NullType,
            Term::Overload,
            Term::String,
        ] {
            t.add(term);
        }
        for s in Scalar::ALL {
            t.add(Term::Scalar(s));
        }
        for is_signed in [true, false] {
            t.add(Term::AddressNumber { is_signed });
        }
        t
    }
    pub fn get(&self, id: TermId) -> Term {
        *self.terms.entry_at(id.index()).0
    }
    pub fn list(&self, id: ListId) -> &[TermId] {
        self.lists.get(id)
    }
    pub fn add_list(&mut self, terms: &[TermId]) -> ListId {
        self.lists.add(terms)
    }
    pub fn len(&self) -> usize {
        self.terms.len()
    }
    pub fn is_empty(&self) -> bool {
        false
    }
    pub fn bytes(&self) -> usize {
        let Terms {
            terms,
            lists,
            cache,
            identities,
            was_too_high: _,
            late,
            was_too_long: _,
        } = self;
        terms.bytes()
            + lists.items.bytes()
            + lists.ranges.bytes()
            + lists.slots.bytes()
            + cache.bytes()
            + identities.bytes()
            + late.bytes()
    }
    fn info(&self, id: TermId) -> Info {
        *self.terms.entry_at(id.index()).1
    }
    fn info_of(&self, t: Term) -> Info {
        let mut i = Info {
            params: 0,
            error: t == Term::Error,
            opened: matches!(t, Term::Opened { .. }),
            late: matches!(t, Term::Ref { sym, .. } if self.late.contains(&sym)),
            specialized: matches!(
                t,
                Term::Calc {
                    op: Calc::Specialized | Calc::Read,
                    ..
                }
            ),
            read: matches!(t, Term::Calc { op: Calc::Read, .. }),
            proj: matches!(
                t,
                Term::Proj { .. }
                    | Term::Calc {
                        op: Calc::SizeOf | Calc::AlignOf,
                        ..
                    }
            ),
            each: match t {
                Term::Each { out, .. } => out.saturating_add(1),
                _ => 0,
            },
            shape: matches!(t, Term::Shape { .. }),
            height: 1,
        };
        for x in self.parts(t) {
            let x = self.info(x);
            i.params = i.params.max(x.params);
            i.error |= x.error;
            i.proj |= x.proj;
            i.opened |= x.opened;
            i.late |= x.late;
            i.specialized |= x.specialized;
            i.read |= x.read;
            i.shape |= x.shape;
            i.each = i.each.max(x.each);
            i.height = i.height.max(x.height + 1);
        }
        match t {
            Term::Param(n) => i.params = n + 1,
            Term::Expand { pattern, over } => {
                let inside = self.info(pattern).each.saturating_sub(1);
                i.each = inside.max(self.info(over).each);
            }
            _ => {}
        }
        i
    }
    /// The terms directly inside a term.
    pub fn parts(&self, t: Term) -> impl Iterator<Item = TermId> {
        // The type for an empty pack comes first.
        let first = match t {
            Term::Branch { empty, .. } => Some(empty),
            _ => None,
        };
        let (list, a, b) = match t {
            Term::Ref { args, .. } | Term::Shape { args, .. } => (args, None, None),
            Term::Proj { witness, args, .. } => (args, Some(witness), None),
            Term::Func {
                params,
                result,
                throws,
            } => (params, Some(result), Some(throws)),
            Term::Mode { ty, .. } | Term::Norm { ty, .. } | Term::Value { ty, .. } => {
                (ListId::EMPTY, Some(ty), None)
            }
            Term::Composite { ty, items } => (items, Some(ty), None),
            Term::Calc { ty, args, .. } => (args, Some(ty), None),
            Term::Pack(items) => (items, None, None),
            Term::Expand { pattern, over } => (ListId::EMPTY, Some(pattern), Some(over)),
            Term::Dyn(t)
            | Term::Each { pack: t, .. }
            | Term::End { pack: t, .. }
            | Term::Trim { pack: t, .. } => (ListId::EMPTY, Some(t), None),
            Term::Branch { pack, filled, .. } => (ListId::EMPTY, Some(filled), Some(pack)),
            Term::Opened { interface, .. } => (ListId::EMPTY, Some(interface), None),
            _ => (ListId::EMPTY, None, None),
        };
        self.list(list)
            .iter()
            .copied()
            .chain(first)
            .chain(a)
            .chain(b)
    }
    /// Whether some parameter in the term fulfils the condition.
    pub fn any_param(&self, t: TermId, f: &mut impl FnMut(u32) -> bool) -> bool {
        self.any_new_param(t, f, &mut Set::new())
    }
    fn any_new_param(
        &self,
        t: TermId,
        f: &mut impl FnMut(u32) -> bool,
        seen: &mut Set<TermId>,
    ) -> bool {
        if !self.has_params(t) || self.is_tall(t) && !seen.insert(t) {
            return false;
        }
        match self.get(t) {
            Term::Param(n) => f(n),
            x => self.parts(x).any(|p| self.any_new_param(p, f, seen)),
        }
    }
    /// Adds a term as it is. [`Terms::calc`] and the checker's functions simplify first.
    ///
    /// A term with more than [`Terms::MAX_HEIGHT`] levels becomes [`Term::Error`], and [`Terms::take_too_high`] tells the caller to report it.
    pub fn add(&mut self, t: Term) -> TermId {
        if let Some(i) = self.terms.index_of(&t) {
            return TermId(i as u32);
        }
        let info = self.info_of(t);
        if info.height > Terms::MAX_HEIGHT {
            self.was_too_high = true;
            return TermId::ERROR;
        }
        TermId(self.terms.intern_with(t, || info) as u32)
    }
    /// Whether a term has had too many levels since the last call.
    pub fn take_too_high(&mut self) -> bool {
        core::mem::take(&mut self.was_too_high)
    }
    /// Whether a pack has had too many elements since the last call. It has become [`Term::Error`].
    pub fn take_too_long(&mut self) -> bool {
        core::mem::take(&mut self.was_too_long)
    }
    pub fn reference(&mut self, sym: Sym, args: &[TermId]) -> TermId {
        let args = self.add_list(args);
        self.add(Term::Ref { sym, args })
    }
    pub fn value(&mut self, ty: TermId, bits: u64) -> TermId {
        let bits = ty.as_scalar().map_or(bits, |s| s.wrap(bits));
        self.add(Term::Value { ty, bits })
    }
    pub fn int(&mut self, n: i64) -> TermId {
        self.value(TermId::scalar(Scalar::I32), n as u64)
    }
    pub fn bool(&mut self, b: bool) -> TermId {
        self.value(TermId::BOOL, b as u64)
    }
    pub fn param(&mut self, n: u32) -> TermId {
        self.add(Term::Param(n))
    }
    /// The parameters from 0 up to `n`, which are the arguments of a declaration inside itself.
    pub fn identity(&mut self, n: u32) -> ListId {
        if let Some(&list) = self.identities.get(&n) {
            return list;
        }
        let ps: List<TermId> = (0..n).map(|i| self.param(i)).collect();
        let list = self.add_list(&ps);
        self.identities.insert(n, list);
        list
    }
    /// How many terms lie in each other in this one, which is [`Terms::MAX_HEIGHT`] at most.
    pub fn height(&self, t: TermId) -> u8 {
        self.info(t).height
    }
    /// Whether a walk over the term has to remember where it has been.
    ///
    /// The same part can stand in many places, like `T` in `P<P<T, T>, P<T, T>>`, and their number doubles with every level.
    pub fn is_tall(&self, t: TermId) -> bool {
        self.height(t) > 6
    }
    pub fn has_params(&self, t: TermId) -> bool {
        self.info(t).params > 0
    }
    /// Whether the term depends on the type of a value that is only known at run time.
    pub fn has_opened(&self, t: TermId) -> bool {
        self.info(t).opened
    }
    /// Whether some type or number in the term is not known, or a type only through what it conforms to.
    pub fn is_open(&self, t: TermId) -> bool {
        self.has_params(t) || self.has_opened(t) || self.is_late(t)
    }
    /// Says that only the finished program gives a declaration its meaning. This has to come before the first term that names it.
    pub fn decide_later(&mut self, s: Sym) {
        self.late.insert(s);
    }
    pub fn is_decided_later(&self, s: Sym) -> bool {
        self.late.contains(&s)
    }
    /// Whether there is any such declaration.
    pub fn has_late(&self) -> bool {
        !self.late.is_empty()
    }
    /// Whether the term names one.
    pub fn is_late(&self, t: TermId) -> bool {
        self.info(t).late
    }
    /// Whether the term needs a number that only the host or the running program knows.
    pub fn is_specialized(&self, t: TermId) -> bool {
        self.info(t).specialized
    }
    /// Whether the term needs a number that the running program computes.
    pub fn is_read(&self, t: TermId) -> bool {
        self.info(t).read
    }
    pub fn has_error(&self, t: TermId) -> bool {
        self.info(t).error
    }
    pub fn has_proj(&self, t: TermId) -> bool {
        self.info(t).proj
    }
    /// One more than the largest parameter in the term.
    pub fn param_count(&self, t: TermId) -> u32 {
        self.info(t).params
    }
    pub fn list_has_params(&self, l: ListId) -> bool {
        self.list(l).iter().any(|&t| self.has_params(t))
    }
    /// The number of an integer constant.
    pub fn as_int(&self, t: TermId) -> Option<i64> {
        match self.get(t) {
            Term::Value { ty, bits } if ty.as_scalar().is_none_or(|s| !s.is_float()) => {
                Some(bits as i64)
            }
            _ => None,
        }
    }

    /// Replaces every parameter by the argument at its position.
    ///
    /// Parameters beyond the arguments stay, because they belong to an inner level that is not being filled.
    /// The result may contain a [`Term::Proj`] whose proof is now known; the checker looks up what it stands for.
    pub fn subst(&mut self, t: TermId, args: ListId) -> TermId {
        if self.info(t).params == 0 || args == ListId::EMPTY {
            return t;
        }
        if let Some(&r) = self.cache.get(&(t, args)) {
            return r;
        }
        let r = match self.get(t) {
            Term::Param(n) => self.list(args).get(n as usize).copied().unwrap_or(t),
            _ => self.rebuild(t, &mut |s, x, in_pattern| match in_pattern {
                true => {
                    let args = s.deeper(args);
                    s.subst(x, args)
                }
                false => s.subst(x, args),
            }),
        };
        // Whoever asks again has to learn again that the term is too high.
        if !self.was_too_high {
            self.cache.insert((t, args), r);
        }
        r
    }

    /// Calculates with constants, and brings the rest into one form so that `N + 1` equals `1 + N`.
    pub fn calc(&mut self, op: Calc, ty: TermId, args: &[TermId]) -> TermId {
        let known: Option<List<i64>> = args.iter().map(|&a| self.as_int(a)).collect();
        // The result of a comparison says nothing about the numbers that it compares.
        let of = args.first().and_then(|&a| self.type_of_value(a));
        if let Some(n) = &known
            && let Some(r) = calculate(op, of.unwrap_or(ty), n)
        {
            return self.value(ty, r as u64);
        }
        if args.iter().any(|&a| self.has_error(a)) {
            return TermId::ERROR;
        }
        match (op, args) {
            (Calc::Count, &[p]) => {
                if let Some(n) = self.count(p, ty) {
                    return n;
                }
            }
            (Calc::Select, &[c, a, b]) => {
                if let Some(c) = self.as_int(c) {
                    return if c != 0 { a } else { b };
                }
            }
            (Calc::Cast, &[a]) if self.type_of_value(a) == Some(ty) => return a,
            (Calc::Holds, &[a]) if !self.has_params(a) => {
                return self.value(ty, (a != TermId::NONE) as u64);
            }
            (Calc::Same, &[a, b]) if a == b || !self.is_open(a) && !self.is_open(b) => {
                return self.value(ty, (a == b) as u64);
            }
            (Calc::Add | Calc::Sub | Calc::Mul | Calc::Neg, _) => return self.sum(op, ty, args),
            _ => {}
        }
        let args = self.add_list(args);
        self.add(Term::Calc { op, ty, args })
    }
    /// The type of a constant that names it.
    pub fn type_of_value(&self, t: TermId) -> Option<TermId> {
        match self.get(t) {
            Term::Value { ty, .. } | Term::Calc { ty, .. } | Term::Composite { ty, .. } => Some(ty),
            _ => None,
        }
    }
    /// Writes sums and products as a polynomial: products in the order of their factors, and at the end the constant.
    fn sum(&mut self, op: Calc, ty: TermId, args: &[TermId]) -> TermId {
        type Poly = List<(List<TermId>, i64)>;
        fn read(t: &Terms, x: TermId) -> Poly {
            match t.get(x) {
                Term::Value { bits, .. } => List::from([(List::new(), bits as i64)]),
                Term::Calc { op, args, .. } => {
                    join(t, op, t.list(args)).unwrap_or_else(|| List::from([(List::from([x]), 1)]))
                }
                _ => List::from([(List::from([x]), 1)]),
            }
        }
        fn put(p: &mut Poly, factors: List<TermId>, n: i64) {
            match p.iter_mut().find(|(f, _)| *f == factors) {
                Some((_, m)) => *m = m.wrapping_add(n),
                None => p.push((factors, n)),
            }
        }
        fn join(t: &Terms, op: Calc, args: &[TermId]) -> Option<Poly> {
            let mut out = Poly::new();
            match (op, args) {
                (Calc::Neg, &[a]) => {
                    for (f, n) in read(t, a) {
                        put(&mut out, f, n.wrapping_neg());
                    }
                }
                (Calc::Add | Calc::Sub, &[a, b]) => {
                    out = read(t, a);
                    for (f, n) in read(t, b) {
                        let n = if op == Calc::Sub { n.wrapping_neg() } else { n };
                        put(&mut out, f, n);
                    }
                }
                (Calc::Mul, &[a, b]) => {
                    let b = read(t, b);
                    for (f, n) in read(t, a) {
                        for (g, m) in &b {
                            let mut h = f.clone();
                            h.extend_from_slice(g);
                            h.sort_unstable();
                            put(&mut out, h, n.wrapping_mul(*m));
                        }
                    }
                }
                _ => return None,
            }
            Some(out)
        }
        let Some(mut p) = join(self, op, args) else {
            return TermId::ERROR;
        };
        p.retain(|(_, n)| *n != 0);
        // Longer products first, then by the ids of the factors. The constant is the empty product.
        p.sort_by(|(f, _), (g, _)| g.len().cmp(&f.len()).then_with(|| f.cmp(g)));
        let raw = |s: &mut Terms, op, a: TermId, b: TermId| {
            let args = s.add_list(&[a, b]);
            s.add(Term::Calc { op, ty, args })
        };
        let mut total: Option<TermId> = None;
        for (factors, n) in p {
            let mut product: Option<TermId> = None;
            for f in factors {
                product = Some(match product {
                    Some(p) => raw(self, Calc::Mul, p, f),
                    None => f,
                });
            }
            let part = match (product, n) {
                (Some(p), 1) => p,
                (Some(p), n) => {
                    let n = self.value(ty, n as u64);
                    raw(self, Calc::Mul, p, n)
                }
                (None, n) => self.value(ty, n as u64),
            };
            total = Some(match total {
                Some(t) => raw(self, Calc::Add, t, part),
                None => part,
            });
        }
        total.unwrap_or_else(|| self.value(ty, 0))
    }
}

/// The result of an operation on constants of the type `of`. `None` when it has none, as for a division by zero.
fn calculate(op: Calc, of: TermId, n: &[i64]) -> Option<i64> {
    let unsigned = of.as_scalar().is_some_and(Scalar::is_unsigned);
    let bits = of.as_scalar().map_or(64, Scalar::bits);
    let a = *n.first()?;
    let b = n.get(1).copied().unwrap_or(0);
    Some(match op {
        Calc::Add => a.wrapping_add(b),
        Calc::Sub => a.wrapping_sub(b),
        Calc::Mul => a.wrapping_mul(b),
        Calc::Div if unsigned => (a as u64).checked_div(b as u64)? as i64,
        Calc::Rem if unsigned => (a as u64).checked_rem(b as u64)? as i64,
        // The smallest number divided by -1 does not fit into the type.
        Calc::Div | Calc::Rem if b == -1 && a == i64::MIN >> (64 - bits) => return None,
        Calc::Div => a.checked_div(b)?,
        Calc::Rem => a.checked_rem(b)?,
        // Targets do not agree on what a shift by more bits than there are gives.
        Calc::Shl | Calc::Shr if !(0..bits as i64).contains(&b) => return None,
        Calc::Shl => a.wrapping_shl(b as u32),
        Calc::Shr if unsigned => (a as u64).wrapping_shr(b as u32) as i64,
        Calc::Shr => a.wrapping_shr(b as u32),
        Calc::And => a & b,
        Calc::Or => a | b,
        Calc::Xor => a ^ b,
        Calc::Lt if unsigned => ((a as u64) < b as u64) as i64,
        Calc::Le if unsigned => (a as u64 <= b as u64) as i64,
        Calc::Lt => (a < b) as i64,
        Calc::Le => (a <= b) as i64,
        Calc::Eq => (a == b) as i64,
        Calc::Ne => (a != b) as i64,
        Calc::LogicAnd => (a != 0 && b != 0) as i64,
        Calc::LogicOr => (a != 0 || b != 0) as i64,
        Calc::Neg => a.wrapping_neg(),
        Calc::BitNot => !a,
        Calc::Not => (a == 0) as i64,
        Calc::Select => {
            if a != 0 {
                b
            } else {
                *n.get(2)?
            }
        }
        Calc::Cast => a,
        Calc::Count
        | Calc::SizeOf
        | Calc::AlignOf
        | Calc::Holds
        | Calc::Same
        | Calc::Target
        | Calc::Stage
        | Calc::Demand
        | Calc::Specialized
        | Calc::Read => return None,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    const INT: TermId = TermId(TermId::SCALARS + Scalar::I32 as u32);

    #[test]
    fn equal_sums_are_one_term() {
        let mut t = Terms::new();
        let (n, m) = (t.param(0), t.param(1));
        let (one, two) = (t.int(1), t.int(2));
        let a = t.calc(Calc::Add, INT, &[n, one]);
        let b = t.calc(Calc::Add, INT, &[one, n]);
        assert_eq!(a, b);
        // (n + 1) * 2 - n == n + 2, and n * m == m * n.
        let c = t.calc(Calc::Mul, INT, &[a, two]);
        let c = t.calc(Calc::Sub, INT, &[c, n]);
        assert_eq!(c, t.calc(Calc::Add, INT, &[n, two]));
        assert_eq!(
            t.calc(Calc::Mul, INT, &[n, m]),
            t.calc(Calc::Mul, INT, &[m, n])
        );
        let args = t.int(5);
        let args = t.add_list(&[args]);
        let r = t.subst(c, args);
        assert_eq!(t.as_int(r), Some(7));
    }

    #[test]
    fn arguments_replace_parameters_by_position() {
        let mut t = Terms::new();
        let p = t.param(1);
        let f = t.reference(Sym(7), &[p, TermId::BOOL]);
        let args = t.add_list(&[TermId::VOID, INT]);
        let r = t.subst(f, args);
        assert_eq!(r, t.reference(Sym(7), &[INT, TermId::BOOL]));
        // An inner parameter that is not filled stays.
        let short = t.add_list(&[TermId::VOID]);
        assert_eq!(t.subst(f, short), f);
    }

    #[test]
    fn division_by_zero_stays_a_question() {
        let mut t = Terms::new();
        let (one, zero) = (t.int(1), t.int(0));
        let d = t.calc(Calc::Div, INT, &[one, zero]);
        assert_eq!(t.as_int(d), None);
    }
}
