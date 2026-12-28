//! Textures that threads change with atomic instructions and also read or write in the ordinary way.
//!
//! A program expects that a thread sees its own changes at once, and those of other threads behind a barrier.
//! Metal keeps this promise among atomic instructions, but not between them and ordinary ones, and neither its fences nor its barriers help.
//! So whatever runs together with an atomic instruction on a texture reads and writes this texture only with such instructions.
//! They are slower than ordinary reads, so shaders that never change the texture atomically keep those.
//! Integers of 64 bits have no such instructions that read or write a texel, so there is only a warning.
//!
//! SPIR-V promises the order itself, but on Apple's devices a converter makes Metal's language of it, instruction by instruction.

use crate::facts::{Facts, Tables, split};
use crate::reduce;
use crate::statics::global_of;
use slag_base::{Code, Diag, Diags, List, Loc, Map, Set, Severity, Span, Table};
use slag_ir::*;

/// Ordinary and atomic instructions on one texture that are in no order.
const NO_ORDER: Code = Code::own(516);

/// Textures and arrays of them. `None` stands for all that a program finds in its memory.
type Textures = Set<Option<GlobalId>>;

type Definitions = Table<ValueId, Option<InstId>>;

/// Where a texture comes from.
fn origin(t: &Tables, b: &Body<Mono>, defs: &Definitions, texture: Val) -> Option<GlobalId> {
    let mut v = texture;
    loop {
        let Some(id) = v.as_value() else {
            return global_of(t, v);
        };
        let d = defs[id]?;
        if !matches!(b.insts[d].op, Op::Load | Op::ElemPtr) {
            return None;
        }
        v = b.args(d)[0];
    }
}

/// Makes the accesses to a texture atomic in all functions that run together with an atomic instruction on it.
///
/// `order` has callees first.
pub fn settle(m: &mut Module<Mono>, order: &[FuncId], platform: &Platform, diags: &mut Diags) {
    if !matches!(platform.lang, Lang::Metal | Lang::Spirv) {
        return;
    }
    let (mut t, funcs) = split(m);
    // Where the first instruction is that changes each of them.
    let mut changes: Map<Option<GlobalId>, Loc> = Map::new();
    let mut changed_in = |b: &Body<Mono>| -> Textures {
        let mut all = Textures::new();
        let mut defs = None;
        for &i in b.order.as_slice() {
            if b.insts[i].op == Op::TexAtomic {
                let defs = defs.get_or_insert_with(|| b.definitions());
                let texture = origin(&t, b, defs, b.args(i)[0]);
                all.insert(texture);
                changes.get_or_insert_with(texture, || b.insts[i].loc);
            }
        }
        all
    };
    let mut changed: Table<FuncId, Textures> =
        funcs.iter().map(|(_, f)| changed_in(&f.body)).collect();
    if changed.ids().all(|f| changed[f].is_empty()) {
        return;
    }
    let calls_of = |f: FuncId| -> List<FuncId> {
        let b = &funcs[f].body;
        let all = b.order.as_slice().iter().map(|&i| &b.insts[i]);
        let calls = all.filter(|i| i.op.names_function());
        calls.map(|i| FuncId(i.data)).collect()
    };
    let calls: Table<FuncId, List<FuncId>> = funcs.ids().map(calls_of).collect();
    let mut share = |from: FuncId, to: FuncId| {
        let more: List<Option<GlobalId>> = changed[from].iter().copied().collect();
        for g in more {
            changed[to].insert(g);
        }
    };
    // First each function gets what those that it calls change, and then everybody what the functions that lead there change.
    for &f in order {
        for &callee in &calls[f] {
            share(callee, f);
        }
    }
    for &f in order.iter().rev() {
        for &callee in &calls[f] {
            share(f, callee);
        }
    }
    let mut told = Textures::new();
    for &f in order {
        if changed[f].is_empty() {
            continue;
        }
        let b = &funcs[f].body;
        if platform.lang == Lang::Metal {
            warn(&t, b, &changed[f], &changes, &mut told, diags);
        }
        let mut edit = Atomically {
            t: &mut t,
            changed: &changed[f],
            defs: b.definitions(),
        };
        funcs[f].body = Copier::run(b, &mut edit);
    }
}

/// Warns once for each texture of long integers that is also read or written in the ordinary way.
fn warn(
    t: &Tables,
    b: &Body<Mono>,
    changed: &Textures,
    changes: &Map<Option<GlobalId>, Loc>,
    told: &mut Textures,
    diags: &mut Diags,
) {
    let defs = b.definitions();
    for &i in b.order.as_slice() {
        if !matches!(b.insts[i].op, Op::TexLoad | Op::TexStore) {
            continue;
        }
        let v = b.args(i)[0];
        let elem = match v.as_value().map(|v| t.types.get(b.values[v])) {
            Some(Type::Texture(t)) => t.elem,
            _ => continue,
        };
        let texture = origin(t, b, &defs, v);
        let is_long = t.types.get(elem).scalar() == Some(Scalar::U64);
        if !is_long || !changed.contains(&texture) || !told.insert(texture) {
            continue;
        }
        let at = |loc: Loc| Span::at(loc, 1);
        let what = "Metal keeps no order between this and the atomic instructions on the same texture of 'uint64_t'";
        let help = "read and write the texture in an entry point that the host runs before or after this one";
        let mut diag = Diag::new(Severity::Warning, NO_ORDER, at(b.insts[i].loc), what);
        if let Some(&change) = changes.get(&texture) {
            diag = diag.label(at(change), "one of them is here");
        }
        diags.push(diag.help(help));
    }
}

struct Atomically<'a, 'b> {
    t: &'a mut Tables<'b>,
    changed: &'a Textures,
    defs: Definitions,
}

impl Atomically<'_, '_> {
    /// The texture whose texel an ordinary instruction reads or writes, if it has to do that atomically.
    fn texture(&self, b: &Body<Mono>, id: InstId) -> Option<Texture> {
        if !matches!(b.insts[id].op, Op::TexLoad | Op::TexStore) {
            return None;
        }
        let v = b.args(id)[0];
        let Type::Texture(t) = self.t.types.get(b.values[v.as_value()?]) else {
            return None;
        };
        // Textures of other numbers in memory cannot be the changed one, because no atomic instruction takes them.
        let elem = self.t.types.get(t.elem);
        let fits = matches!(elem, Type::Scalar(Scalar::U32 | Scalar::I32)) && t.is_storage();
        let is_changed = || self.changed.contains(&origin(self.t, b, &self.defs, v));
        (fits && is_changed()).then_some(t)
    }
    fn number(&mut self, ty: TypeId, n: u64) -> Val {
        let s = self.t.types.get(ty).scalar().unwrap_or(Scalar::U32);
        Val::constant(self.t.consts.add(Const::Scalar(s, n)))
    }
}

impl Edit<Mono, Mono> for Atomically<'_, '_> {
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
        let Some(t) = self.texture(c.src, id) else {
            return false;
        };
        let i = c.src.insts[id];
        let mut args = c.vals(c.src.args(id), self);
        let place = t.place_operands();
        if i.op == Op::TexLoad {
            let mut texel = c
                .out
                .val(Op::TexAtomic, Atomic::Load as u32, &args[..place], t.elem);
            let old = i.results.at(0);
            let asked = c.src.values[old];
            if asked != t.elem {
                // GLSL reads four numbers, and those that the texture does not have are 0, 0 and 1.
                let [zero, one] = [0, 1].map(|n| self.number(t.elem, n));
                texel = c.out.val(Op::Make, 0, &[texel, zero, zero, one], asked);
            }
            c.map(old, texel);
            return true;
        }
        if Facts::<Mono>::ty_of(self.t, &c.out, args[place]) != t.elem {
            // GLSL also writes four numbers.
            let first = Swizzle::new(&[0]).0;
            args[place] = reduce::val(
                self.t,
                &mut c.out,
                Op::Swizzle,
                first,
                &[args[place]],
                t.elem,
            );
        }
        c.out
            .val(Op::TexAtomic, Atomic::Store as u32, &args, t.elem);
        true
    }
}
