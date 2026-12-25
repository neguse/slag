//! Computes each value once.
//!
//! An instruction gets the result of an earlier one that computes the same and that has always run before it.
//! The compilers that read the output find most repetitions themselves, but not all, and in a loop one that they miss can double the time.

use crate::facts::{Facts, Tables, split};
use slag_base::{List, Map, Set, Table};
use slag_ir::*;

/// The most operands of an instruction that is compared. Those with more put large values together and hardly ever repeat.
const WIDEST: usize = 4;

pub fn compute_once(m: &mut Module<Mono>) {
    let (mut t, funcs) = split(m);
    for (_, f) in funcs.iter_mut() {
        let mut edit = Once::new(&mut t, &f.body);
        f.body = Copier::run(&f.body, &mut edit);
    }
}

/// All that decides what an instruction gives.
#[derive(Clone, Copy, PartialEq, Eq, Hash)]
struct Work {
    op: Op,
    flags: u16,
    data: u32,
    ty: TypeId,
    args: [Option<Val>; WIDEST],
}

struct Once<'a, 'b> {
    t: &'a mut Tables<'b>,
    /// The region of each instruction.
    home: Table<InstId, RegionId>,
    /// The region around each region.
    around: Table<RegionId, Option<RegionId>>,
    /// The latest result of each work, and the region that it was made in.
    done: Map<Work, (Val, RegionId)>,
    /// The earlier value that a repeated one is equal to.
    equal: Map<Val, Val>,
    /// The results of [`Op::NonUniform`] and all that is computed from them.
    uneven: Set<Val>,
}

impl<'a, 'b> Once<'a, 'b> {
    fn new(t: &'a mut Tables<'b>, b: &Body<Mono>) -> Self {
        let mut home = Table::new();
        home.resize(b.insts.len(), b.root);
        let mut around = Table::new();
        around.resize(b.regions.len(), None);
        let mut open: List<RegionId> = List::from([b.root]);
        while let Some(r) = open.pop() {
            for &i in b.insts_of(r) {
                home[i] = r;
                for inner in b.insts[i].regions.iter() {
                    around[inner] = Some(r);
                    open.push(inner);
                }
            }
        }
        Once {
            t,
            home,
            around,
            done: Map::new(),
            equal: Map::new(),
            uneven: Set::new(),
        }
    }

    /// Whether an instruction gives the same wherever it runs with the same operands.
    fn is_fixed(&mut self, b: &Body<Mono>, i: &Inst, args: &[Val]) -> bool {
        if i.op != Op::Load {
            // Two variables can have the same name and type. Only their places tell them apart.
            return i.op.effect() == Effect::Pure && i.op != Op::Shown;
        }
        let place = match args[0].as_value() {
            Some(v) => b.values[v],
            None => Facts::<Mono>::const_ty(self.t, args[0]),
        };
        let Type::Ptr { space, .. } = self.t.types.get(place) else {
            return false;
        };
        matches!(space, Space::Uniform | Space::Push | Space::Handle)
    }

    /// Whether an instruction costs no time, because it only says where a value is or how it is put together.
    ///
    /// Reading constant memory again is no slower than keeping what was read, and what only takes constants is known before the program runs.
    /// A repetition of these stays, since its text says more than the name of a variable that holds the first one.
    fn is_free(&self, b: &Body<Mono>, i: &Inst, args: &[Val]) -> bool {
        // The address of a variable is a constant, too, but not what is there.
        let is_number = |a: &Val| {
            let known = a.as_const::<ConstId>();
            known.is_some_and(|k| !matches!(self.t.consts.get(k), Const::Global(_)))
        };
        if !args.is_empty() && args.iter().all(is_number) {
            return true;
        }
        match i.op {
            Op::Load | Op::Make | Op::Splat | Op::Swizzle | Op::Field => true,
            Op::FieldPtr | Op::ElemPtr | Op::BufPtr | Op::ConstPtr => true,
            // An integer has the same bits with and without a sign.
            Op::Cast => {
                let ty = |v: ValueId| self.t.types.get(b.values[v]).scalar();
                let from = args[0].as_value().and_then(ty);
                let whole = |s: Option<Scalar>| s.filter(|s| s.is_int()).map(Scalar::bits);
                whole(from).is_some() && whole(from) == whole(ty(i.results.at(0)))
            }
            _ => false,
        }
    }

    /// Whether what was made in `region` can be used in `here`.
    fn is_visible(&self, region: RegionId, here: RegionId) -> bool {
        let mut at = Some(here);
        while let Some(r) = at {
            if r == region {
                return true;
            }
            at = self.around[r];
        }
        false
    }
}

impl Edit<Mono, Mono> for Once<'_, '_> {
    fn ty(&mut self, ty: TypeId) -> TypeId {
        ty
    }
    fn constant(&mut self, c: ConstId) -> Val {
        Val::constant(c)
    }
    fn callee(&mut self, f: FuncId) -> FuncId {
        f
    }
    fn inst(&mut self, c: &mut Copier<'_, Mono, Mono>, id: InstId) -> bool {
        let i = c.src.insts[id];
        let from = c.src.args(id);
        // GLSL and HLSL look for the mark in the index itself, and it is lost on the way through a variable.
        if i.op == Op::NonUniform || from.iter().any(|a| self.uneven.contains(a)) {
            for v in i.results.iter() {
                self.uneven.insert(Val::value(v));
            }
            return false;
        }
        if i.results.len() != 1 || from.len() > WIDEST || !self.is_fixed(c.src, &i, from) {
            return false;
        }
        let old = i.results.at(0);
        let mut args = [None; WIDEST];
        for (to, &a) in args.iter_mut().zip(from) {
            let v = c.val(a, self);
            *to = Some(self.equal.get(&v).copied().unwrap_or(v));
        }
        let work = Work {
            op: i.op,
            flags: i.flags,
            data: i.data,
            ty: c.src.values[old],
            args,
        };
        let here = self.home[id];
        let earlier = self.done.get(&work).copied();
        let earlier = earlier.filter(|&(_, region)| self.is_visible(region, here));
        if let Some((v, _)) = earlier
            && !self.is_free(c.src, &i, from)
        {
            c.map(old, v);
            return true;
        }
        c.copy(id, self);
        let new = c.val(Val::value(old), self);
        if let Some((v, _)) = earlier {
            self.equal.insert(new, v);
            return true;
        }
        // The one that is lost here is in a region that has ended, because everything is visited in the order of the text.
        self.done.insert(work, (new, here));
        true
    }
}
