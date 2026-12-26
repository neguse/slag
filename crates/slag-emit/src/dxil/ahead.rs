//! What the compiler behind a file in HLSL will say about the values that a shader exchanges with others.
//!
//! Direct3D checks these in the finished DXIL, so the rules are in the emitter for it.
//! For HLSL this makes as much of the DXIL as the rules look at, and throws it away.

use super::emit::{Emitter, Options};
use super::signature::Side;
use crate::exported::Exported;
use crate::limits::BEYOND;
use slag_base::{Code, Diag, Diags, List, Map, Names};
use slag_ir::*;

/// What a part of a vertex or primitive is.
#[derive(Clone, Copy)]
struct Part {
    taker: usize,
    /// The number of its first scalar.
    first: usize,
    ty: TypeId,
}

/// What Direct3D does not allow about the inputs, outputs and primitives of an entry point.
pub fn look_ahead(m: &Module<Target>, e: EntryId, names: &Names) -> List<Diag> {
    let entry = &m.entries[e];
    // The others exchange nothing with the stages of a pipeline.
    if matches!(entry.stage, Stage::Compute | Stage::Node) {
        return List::new();
    }
    let mut diags = Diags::new();
    let (options, exported) = (Options::default(), Exported::default());
    let mut e = Emitter::for_entry(m, entry, &options, &exported, names, &mut diags);
    e.receive();
    e.find_sizes();
    e.find_other_positions();
    e.mark_written();
    e.check_exchange();
    if let (Stage::Hull, Some(fold)) = (entry.stage, entry.setup.patch) {
        e = e.start_fold(fold);
        e.receive();
        e.check_exchange();
    }
    if e.place_signatures().is_some() && e.reads(System::ViewId) {
        e.has_room_for_view();
    }
    let is_limit = |d: &&Diag| d.code == Code::upstream(BEYOND);
    diags.iter().filter(is_limit).cloned().collect()
}

impl Emitter<'_> {
    /// Finds how large the values are that the code sends to other shaders.
    fn find_sizes(&mut self) {
        let m = self.m;
        let Some(entry) = self.entry else { return };
        for &f in m.reached([entry.func]).0.iter() {
            let b = &m.funcs[f].body;
            for id in b.walk() {
                let (i, args) = (&b.insts[id], b.args(id));
                self.loc = i.loc;
                match (i.op, args) {
                    (Op::DispatchMesh, &[.., payload]) => {
                        if let Some(g) = self.global_of(payload) {
                            let ty = self.packed_type(m.globals[g].ty);
                            self.mesh.payload = self.mesh.payload.max(self.size_of(ty).0);
                        }
                    }
                    (Op::ReportHit, &[_, _, attributes]) => {
                        let ty = match attributes.as_value() {
                            Some(v) => b.values[v],
                            None => self.type_id(attributes),
                        };
                        let ty = self.packed_type(ty);
                        self.check_attributes(self.size_of(ty).0);
                    }
                    _ => {}
                }
            }
        }
    }
    fn find_other_positions(&mut self) {
        let b = self.b;
        let mut defs = None;
        for id in b.walk() {
            if b.insts[id].op != Op::Attribute {
                continue;
            }
            let defs = defs.get_or_insert_with(|| b.definitions());
            if self.meaning_of(b.args(id)[0], defs) == Some(System::Position) {
                self.loc = b.insts[id].loc;
                self.refuse_other_position();
            }
        }
    }
    /// Whether the code reads this value of the hardware, or at least the struct with it.
    fn reads(&self, x: System) -> bool {
        let (m, b) = (self.m, self.b);
        let uses = b.use_counts();
        let is = |io: Option<Io>| io.is_some_and(|io| io.system == Some(x));
        let mut params = self.func.params.iter().zip(b.params().iter());
        params.any(|(p, v)| {
            let is_inside = || match m.ty(b.values[v]) {
                Type::Struct(s) => m.structs[s].fields.iter().any(|f| is(f.io)),
                _ => false,
            };
            uses[v] > 0 && (is(p.io) || is_inside())
        })
    }
    /// Finds which numbers of vertices and primitives the code of a mesh shader writes.
    fn mark_written(&mut self) {
        let (m, b) = (self.m, self.b);
        let mut parts: Map<ValueId, Part> = Map::new();
        for id in b.walk() {
            let (i, args) = (&b.insts[id], b.args(id));
            let Some(base) = args.first().and_then(|v| v.as_value()) else {
                continue;
            };
            let result = i.results.first();
            let pointee = result.and_then(|r| match m.ty(b.values[r]) {
                Type::Ptr { to, .. } => Some(to),
                _ => None,
            });
            let taker = self.mesh.takers.iter().position(|t| t.param == base);
            if let Some(taker) = taker {
                match (i.op, result, pointee) {
                    (Op::OutletPtr, Some(r), Some(ty)) => {
                        let first = 0;
                        parts.insert(r, Part { taker, first, ty });
                    }
                    _ => self.mark(taker, 0..usize::MAX),
                }
                continue;
            }
            let Some(&part) = parts.get(&base) else {
                continue;
            };
            let size = |t: TypeId| self.leaf_count(t) as usize;
            let all = part.first..part.first.saturating_add(size(part.ty));
            match (i.op, result, pointee) {
                (Op::FieldPtr, Some(r), Some(ty)) => {
                    let mut first = part.first;
                    if let Type::Struct(s) = m.ty(part.ty) {
                        let before = m.structs[s].fields.iter().take(i.data as usize);
                        first += before.map(|f| size(f.ty)).sum::<usize>();
                    }
                    parts.insert(r, Part { first, ty, ..part });
                }
                (Op::ElemPtr, Some(r), Some(ty)) => {
                    let first = match args[1].as_const().map(|c| m.consts.get(c)) {
                        Some(&Const::Scalar(_, n)) => part.first + n as usize * size(ty),
                        // The hardware counts what any of the elements gets.
                        _ => part.first,
                    };
                    parts.insert(r, Part { first, ty, ..part });
                }
                (Op::StoreSwizzle, ..) => {
                    for c in Swizzle(i.data).iter() {
                        let n = part.first + c as usize;
                        self.mark(part.taker, n..n + 1);
                    }
                }
                _ => self.mark(part.taker, all),
            }
        }
    }
    fn mark(&mut self, taker: usize, numbers: core::ops::Range<usize>) {
        let taker = &self.mesh.takers[taker];
        let side = match taker.kind {
            Outlet::Primitives => Side::Patch,
            _ => Side::Output,
        };
        let own = taker.spots.iter().enumerate();
        let own = own.filter(|(k, _)| numbers.contains(k));
        let spots: List<(u32, u32)> = own.map(|(_, s)| (s.id, s.col)).collect();
        for (id, col) in spots {
            self.side_mut(side).elements[id as usize].used |= 1 << col;
        }
    }
}
