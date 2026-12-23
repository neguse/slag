//! Rays that a shader follows by itself.
//!
//! The state of such a query is hidden, and code has only its number.
//! A variable holds this number, so a query can stand in arrays and structs like any other number.

use super::emit::Emitter;
use super::ir::Value;
use super::memory::Place;
use super::table::op;
use crate::flags;
use slag_base::{Diag, List, list, text};
use slag_ir::rays::COMMITTED;
use slag_ir::*;

/// The operations that answer a question about the candidate and about the committed hit of a query.
fn question(v: RayValue) -> Option<[u16; 2]> {
    use RayValue::*;
    Some(match v {
        HitType => [op::RAY_QUERY_CANDIDATE_TYPE, op::RAY_QUERY_COMMITTED_STATUS],
        Distance => [
            op::RAY_QUERY_CANDIDATE_TRIANGLE_RAY_T,
            op::RAY_QUERY_COMMITTED_RAY_T,
        ],
        MinDistance => [op::RAY_QUERY_RAY_T_MIN; 2],
        Flags => [op::RAY_QUERY_RAY_FLAGS; 2],
        WorldOrigin => [op::RAY_QUERY_WORLD_RAY_ORIGIN; 2],
        WorldDirection => [op::RAY_QUERY_WORLD_RAY_DIRECTION; 2],
        ObjectOrigin => [
            op::RAY_QUERY_CANDIDATE_OBJECT_RAY_ORIGIN,
            op::RAY_QUERY_COMMITTED_OBJECT_RAY_ORIGIN,
        ],
        ObjectDirection => [
            op::RAY_QUERY_CANDIDATE_OBJECT_RAY_DIRECTION,
            op::RAY_QUERY_COMMITTED_OBJECT_RAY_DIRECTION,
        ],
        ObjectToWorld => [
            op::RAY_QUERY_CANDIDATE_OBJECT_TO_WORLD3X4,
            op::RAY_QUERY_COMMITTED_OBJECT_TO_WORLD3X4,
        ],
        WorldToObject => [
            op::RAY_QUERY_CANDIDATE_WORLD_TO_OBJECT3X4,
            op::RAY_QUERY_COMMITTED_WORLD_TO_OBJECT3X4,
        ],
        InstanceIndex => [
            op::RAY_QUERY_CANDIDATE_INSTANCE_INDEX,
            op::RAY_QUERY_COMMITTED_INSTANCE_INDEX,
        ],
        InstanceId => [
            op::RAY_QUERY_CANDIDATE_INSTANCE_ID,
            op::RAY_QUERY_COMMITTED_INSTANCE_ID,
        ],
        PrimitiveIndex => [
            op::RAY_QUERY_CANDIDATE_PRIMITIVE_INDEX,
            op::RAY_QUERY_COMMITTED_PRIMITIVE_INDEX,
        ],
        GeometryIndex => [
            op::RAY_QUERY_CANDIDATE_GEOMETRY_INDEX,
            op::RAY_QUERY_COMMITTED_GEOMETRY_INDEX,
        ],
        RecordOffset => [
            op::RAY_QUERY_CANDIDATE_INSTANCE_CONTRIBUTION_TO_HIT_GROUP_INDEX,
            op::RAY_QUERY_COMMITTED_INSTANCE_CONTRIBUTION_TO_HIT_GROUP_INDEX,
        ],
        Barycentrics => [
            op::RAY_QUERY_CANDIDATE_TRIANGLE_BARYCENTRICS,
            op::RAY_QUERY_COMMITTED_TRIANGLE_BARYCENTRICS,
        ],
        FrontFace => [
            op::RAY_QUERY_CANDIDATE_TRIANGLE_FRONT_FACE,
            op::RAY_QUERY_COMMITTED_TRIANGLE_FRONT_FACE,
        ],
        NonOpaqueBox => [op::RAY_QUERY_CANDIDATE_PROCEDURAL_PRIMITIVE_NON_OPAQUE; 2],
        TrianglePositions | ClusterId | SpherePosition | SphereRadius | SweptPositions
        | SweptRadii | SweptParameter | IsSphere | IsSwept => return None,
        // Only a shader that a ray runs has them.
        LaunchIndex | LaunchSize | HitKind | Time => return None,
        // Only a hit object has them.
        IsMiss | IsHit | IsEmpty | Record | RecordAddress | RootConstant => return None,
    })
}

impl Emitter<'_> {
    /// The number of a new query whose type has these flags.
    pub fn new_query(&mut self, flags: u32) -> Value {
        const ALLOWS_MICROMAPS: u32 = 1;
        match flags & flags::MICROMAPS {
            0 => self.need(5, "a ray query"),
            _ => self.need(9, "a ray query with opacity micromaps"),
        }
        if self.has_failed() {
            return self.int(0);
        }
        let void = self.t.void;
        let own = self.int(flags);
        if flags & flags::MICROMAPS == 0 {
            return self.dx_call(op::ALLOCATE_RAY_QUERY, void, &[own]);
        }
        let more = self.int(ALLOWS_MICROMAPS);
        self.dx_call(op::ALLOCATE_RAY_QUERY2, void, &[own, more])
    }
    /// The number of the query at an address.
    fn query(&mut self, v: Val) -> Value {
        match self.place(v) {
            Some(Place::Memory { object, part, at }) => self.load_scalar(object, part, at),
            _ => {
                self.internal(text!("a query is not in a variable"));
                Value::Arg(0)
            }
        }
    }
    /// The numbers of a value, each as an operand, and a resource as its handle.
    fn operands(&mut self, args: &[Val]) -> List<Value> {
        let mut out = List::new();
        for &a in args {
            match self.ty(a) {
                Type::AccelerationStructure => {
                    out.extend(self.handle_of(Some(&a)).map(|h| h.value))
                }
                _ => out.append(&mut self.leaves(a)),
            }
        }
        out
    }
    /// One step of a search.
    pub fn ray_query(&mut self, id: InstId, i: &Inst, args: &[Val]) {
        let step = RayStep::from_bits(i.data);
        if step == RayStep::Trace {
            self.check_query_flags(id, args[0]);
        }
        let mut all = list![self.query(args[0])];
        all.append(&mut self.operands(&args[1..]));
        let op = match step {
            RayStep::Trace => op::RAY_QUERY_TRACE_RAY_INLINE,
            RayStep::Proceed => {
                let goes_on = self.dx_call(op::RAY_QUERY_PROCEED, self.t.bit, &all);
                return self.give(i, &[goes_on]);
            }
            RayStep::Abort => op::RAY_QUERY_ABORT,
            RayStep::CommitTriangle => op::RAY_QUERY_COMMIT_NON_OPAQUE_TRIANGLE_HIT,
            RayStep::CommitBox => op::RAY_QUERY_COMMIT_PROCEDURAL_PRIMITIVE_HIT,
        };
        self.dx_call(op, self.t.void, &all);
    }
    /// Direct3D wants to know from the type of a query that it uses micromaps, not only when the ray starts.
    fn check_query_flags(&mut self, id: InstId, query: Val) {
        if flags::of(self.m, self.b, id) & flags::MICROMAPS == 0 {
            return;
        }
        if let Type::RayQuery { flags } = self.m.ty(self.target_of(query))
            && flags & flags::MICROMAPS == 0
        {
            let what = "RAY_FLAG_FORCE_OMM_2_STATE for a query whose type does not have it in DXIL";
            let d = Diag::unsupported(self.span(), what);
            self.report(d.help("write 'RayQuery<RAY_FLAG_FORCE_OMM_2_STATE>'"));
        }
    }
    pub fn ray_query_get(&mut self, i: &Inst, args: &[Val]) {
        let value = RayValue::from_bits(i.data);
        let Some(ops) = question(value) else {
            self.unsupported(text!("the value `{}` of a query in DXIL", value.name()));
            return;
        };
        let query = self.query(args[0]);
        let op = ops[(i.data & COMMITTED != 0) as usize];
        self.answer(i, op, query);
    }
    /// Asks for each number of an answer. `of` is what is asked, if the operation has to know it.
    fn answer(&mut self, i: &Inst, op: u16, of: Value) {
        let Some(result) = i.results.first() else {
            return;
        };
        let ty = self.m.ty(self.b.values[result]);
        let one = self.t.scalar(ty.scalar().unwrap_or(Scalar::U32));
        let mut out = List::new();
        match ty {
            // The operation has the rows of the other form of the matrix, where a point stands on the right.
            Type::Matrix { rows, cols, .. } => {
                for r in 0..rows as u32 {
                    for c in 0..cols as u32 {
                        let args = [of, self.int(c), self.byte(r)];
                        out.push(self.dx_call(op, one, &args));
                    }
                }
            }
            Type::Vector(_, n) => {
                for k in 0..n as u32 {
                    let args = [of, self.byte(k)];
                    out.push(self.dx_call(op, one, &args));
                }
            }
            _ => out.push(self.dx_call(op, one, &[of])),
        }
        self.give(i, &out);
    }
}
