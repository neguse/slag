//! Rays: those that a shader follows by itself, and the shaders that a ray runs.
//!
//! The state of a query is hidden, and code has only its number.
//! A variable holds this number, so a query can stand in arrays and structs like any other number.
//!
//! What a ray carries is a struct in memory, because its shaders can come from different compilers and have to lay it out in the same way.
//! So it is written as the payload of a mesh shader is.

use super::emit::{Emitter, Known};
use super::ir::{self as ll, MdId, Ty, TyId, Value};
use super::memory::Place;
use super::mesh::Packed;
use super::table::{OPS, op};
use crate::flags;
use slag_base::{Diag, List, Map, Name, Set, list, text};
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

/// The operation that answers a question about the ray or the hit for which a shader runs.
fn question_of_stage(v: RayValue) -> Option<u16> {
    use RayValue::*;
    Some(match v {
        LaunchIndex => op::DISPATCH_RAYS_INDEX,
        LaunchSize => op::DISPATCH_RAYS_DIMENSIONS,
        HitKind => op::HIT_KIND,
        MinDistance => op::RAY_T_MIN,
        Distance => op::RAY_T_CURRENT,
        Flags => op::RAY_FLAGS,
        WorldOrigin => op::WORLD_RAY_ORIGIN,
        WorldDirection => op::WORLD_RAY_DIRECTION,
        ObjectOrigin => op::OBJECT_RAY_ORIGIN,
        ObjectDirection => op::OBJECT_RAY_DIRECTION,
        ObjectToWorld => op::OBJECT_TO_WORLD,
        WorldToObject => op::WORLD_TO_OBJECT,
        InstanceIndex => op::INSTANCE_INDEX,
        InstanceId => op::INSTANCE_ID,
        PrimitiveIndex => op::PRIMITIVE_INDEX,
        GeometryIndex => op::GEOMETRY_INDEX,
        Time | TrianglePositions | ClusterId | SpherePosition | SphereRadius | SweptPositions
        | SweptRadii | SweptParameter | IsSphere | IsSwept => return None,
        // Only a query or a hit object has them.
        HitType | RecordOffset | Barycentrics | FrontFace | NonOpaqueBox => return None,
        IsMiss | IsHit | IsEmpty | Record | RecordAddress | RootConstant => return None,
    })
}

/// The bytes that describe a hit, which is the most that Direct3D allows.
const ATTRIBUTES: u32 = 32;

/// What passes between the shaders that a ray runs.
#[derive(Default, Debug)]
pub struct Rays {
    /// The variables that go to other shaders, or a part of which does.
    pub sent: Set<ValueId>,
    /// The same for variables outside of functions, with their memory once somebody has asked for it.
    statics: Map<GlobalId, Option<Value>>,
    /// The bytes of the payload and of the attributes that the shader receives.
    pub received: [u32; 2],
    /// The types of the structs that go to other shaders. Each has one of its own, because two with the same fields can have other users.
    pub structs: Map<StructId, TyId>,
    /// The variables that get a hit before anybody asks for the one that they have at first.
    pub filled: Set<ValueId>,
}

/// The operand of an instruction that is the address of what goes to other shaders.
fn payload_of(i: &Inst) -> Option<usize> {
    match i.op {
        Op::TraceRay => Some(10),
        Op::CallShader => Some(1),
        Op::HitObject => match HitStep::from_bits(i.data) {
            HitStep::Trace => Some(11),
            HitStep::Invoke | HitStep::Attributes => Some(1),
            _ => None,
        },
        _ => None,
    }
}

impl Emitter<'_> {
    // What the shaders pass to each other.

    /// Finds the variables that go to other shaders. All code has to see them as the structs that are sent.
    pub fn find_sent(&mut self) {
        let sends = self.b.insts.iter().filter_map(|(_, i)| {
            let at = payload_of(i)?;
            self.b.args.slice(i.args).get(at).copied()
        });
        let sends: List<Val> = sends.collect();
        if sends.is_empty() {
            return;
        }
        let definitions = self.b.definitions();
        for mut at in sends {
            // The struct can be a part of a larger variable.
            while let Some(v) = at.as_value()
                && let Some(d) = definitions[v]
            {
                let i = &self.b.insts[d];
                if !matches!(i.op, Op::FieldPtr | Op::ElemPtr) {
                    self.rays.sent.insert(v);
                    break;
                }
                at = self.b.args.slice(i.args)[0];
            }
            if let Some(g) = self.global_of(at) {
                self.rays.statics.insert(g, None);
            }
        }
    }
    /// A variable of the function that has the layout of what shaders exchange.
    pub fn packed_variable(&mut self, t: TypeId, name: Name) -> Packed {
        let ty = self.packed_type(t);
        Packed::new(self.allocate(ty, name))
    }
    /// The memory of a variable outside of functions that goes to other shaders.
    pub fn sent_static(&mut self, id: GlobalId) -> Option<Packed> {
        if let Some(ptr) = *self.rays.statics.get(&id)? {
            return Some(Packed::new(ptr));
        }
        let g = &self.m.globals[id];
        let p = self.packed_variable(g.ty, g.name);
        self.rays.statics.insert(id, Some(p.ptr));
        if let Some(c) = g.init {
            let mut leaves = List::new();
            self.constant(c, super::emit::MAX_LEAVES, &mut leaves);
            self.in_prologue(|e| e.store_packed(&p, g.ty, &leaves));
        }
        Some(p)
    }
    /// The address of attributes that the shader has made.
    pub fn packed_attributes(&mut self, v: Val) -> Value {
        let ty = self.type_id(v);
        let leaves = self.leaves(v);
        let p = self.packed_variable(ty, Name::NONE);
        let packed = self.packed_type(ty);
        self.check_attributes(self.size_of(packed).0);
        self.store_packed(&p, ty, &leaves);
        p.ptr
    }
    pub fn check_attributes(&mut self, size: u32) {
        if size > ATTRIBUTES {
            self.exceeds(
                text!(
                    "the attributes of a hit have {size} bytes, and Direct3D allows {ATTRIBUTES}"
                ),
                "pass less, or let the shader of the hit compute it again",
            );
        }
    }
    /// Gives the parameters of a shader that a ray runs their values: the payload, and what describes the hit.
    pub fn receive_from_ray(&mut self) {
        let mut params = List::new();
        for (k, (v, p)) in (0..).zip(self.b.params().iter().zip(&self.func.params)) {
            let is_payload = p.mode != Mode::In;
            let ty = match self.m.ty(self.b.values[v]) {
                Type::Ptr { to, .. } if is_payload => to,
                _ => self.b.values[v],
            };
            let ty = self.packed_type(ty);
            let size = self.size_of(ty).0;
            if !is_payload {
                self.loc = self.func.span.start;
                self.check_attributes(size);
            }
            self.rays.received[!is_payload as usize] = size;
            params.push(self.out.ptr(ty, 0));
            // Nobody changes the attributes, so each part is read where the code needs it.
            self.set(v, Known::Place(Place::Packed(Packed::new(Value::Arg(k)))));
        }
        let ty = self.out.add_type(Ty::Func {
            ret: self.t.void,
            params,
            varargs: false,
        });
        self.build.f.ty = ty;
        self.build.f.ptr = self.out.ptr(ty, 0);
    }
    /// What an entry point says about the bytes that it receives.
    pub fn ray_properties(&mut self, more: &mut List<Option<MdId>>) {
        const PAYLOAD: u32 = 6;
        const ATTRIBUTES: u32 = 7;
        for (tag, size) in [PAYLOAD, ATTRIBUTES].into_iter().zip(self.rays.received) {
            if size > 0 {
                more.extend([tag, size].map(|n| Some(self.out.md_int(32, n))));
            }
        }
    }
    /// Writes which shaders use the fields of the payloads. Before shader model 6.7 nobody reads this.
    pub fn describe_payloads(&mut self) {
        /// The places of the shaders in [`PayloadAccess::STAGES`], as the bits of the first thing that each of them can do.
        const FIRST: [u32; 4] = [0, 12, 4, 8];
        const STRUCTS: u32 = 0;
        const ACCESS: u32 = 0;
        let m = self.m;
        let structs = core::mem::take(&mut self.rays.structs);
        let described = structs.iter().filter(|(s, _)| m.structs[**s].names_users());
        let mut described = described.peekable();
        if self.minor < 7 || described.peek().is_none() {
            return;
        }
        let bits = |set: Option<u8>| {
            let set = set.unwrap_or_default();
            let used = (0..FIRST.len()).filter(|k| set >> k & 1 != 0);
            used.fold(0u32, |n, k| n | 1 << FIRST[k])
        };
        let mut all = list![Some(self.out.md_int(32, STRUCTS))];
        for (s, ty) in described {
            let mut fields = List::new();
            for f in m.structs[*s].fields.iter() {
                // The fields of a payload inside of a payload speak for themselves.
                let access = f.access.filter(|_| !m.names_users(f.ty));
                let access = access.map_or(0, |a| bits(a.read) | bits(a.write) << 1);
                let node = [ACCESS, access].map(|n| Some(self.out.md_int(32, n)));
                fields.push(Some(self.out.md_node(List::from(&node[..]))));
            }
            let what = self.out.undef(*ty);
            all.push(Some(self.out.md_value(*ty, what)));
            all.push(Some(self.out.md_node(fields)));
        }
        let node = self.out.md_node(all);
        self.out.add_named("dx.dxrPayloadAnnotations", node);
    }

    // The instructions of these shaders.

    /// The address of what goes to other shaders.
    pub fn sent(&mut self, v: Val) -> Value {
        match self.place(v) {
            Some(Place::Packed(p)) => self.packed_struct(&p, self.target_of(v)),
            _ => {
                self.internal(text!(
                    "what goes to another shader is not in memory of its own"
                ));
                Value::Arg(0)
            }
        }
    }
    /// An instruction that runs another shader, or says something about the hit for which this one runs.
    pub fn ray_stage(&mut self, i: &Inst, args: &[Val]) {
        let void = self.t.void;
        match i.op {
            Op::RayGet => {
                let value = RayValue::from_bits(i.data);
                match question_of_stage(value) {
                    Some(op) => self.answer(i, op, &[]),
                    None => {
                        self.unsupported(text!("the value `{}` of a ray in DXIL", value.name()));
                    }
                }
            }
            Op::EndHit => {
                let op = match HitEnd::from_bits(i.data) {
                    HitEnd::Ignore => op::IGNORE_HIT,
                    HitEnd::Accept => op::ACCEPT_HIT_AND_END_SEARCH,
                };
                self.dx_call(op, void, &[]);
                // It never comes back, and only behind such a call DXIL allows this instruction.
                self.inst(ll::Op::Unreachable, void, &[], 0);
                self.build.block = None;
            }
            Op::ReportHit => {
                let mut all = self.operands(&args[..2]);
                let attributes = self.packed_attributes(args[2]);
                all.push(attributes);
                let of = self.type_of(attributes);
                let hits = self.dx_call(op::REPORT_HIT, of, &all);
                self.give(i, &[hits]);
            }
            Op::CallShader => {
                let mut all = self.operands(&args[..1]);
                all.push(self.sent(args[1]));
                let of = self.type_of(all[1]);
                self.dx_call(op::CALL_SHADER, of, &all);
            }
            _ => {
                if args.len() > 11 {
                    self.unsupported("rays with a time in DXIL");
                    return;
                }
                let mut all = self.operands(&args[..10]);
                let payload = self.sent(args[10]);
                all.push(payload);
                let of = self.type_of(payload);
                self.dx_call(op::TRACE_RAY, of, &all);
            }
        }
    }

    // Queries.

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
    pub fn query(&mut self, v: Val) -> Value {
        match self.place(v) {
            Some(Place::Memory { object, part, at }) => self.load_scalar(object, part, at),
            _ => {
                self.internal(text!("a query is not in a variable"));
                Value::Arg(0)
            }
        }
    }
    /// The numbers of a value, each as an operand, and a resource as its handle.
    pub fn operands(&mut self, args: &[Val]) -> List<Value> {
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
        self.answer(i, op, &[query]);
    }
    /// Asks for each number of an answer. `of` is what comes before the place of the number.
    pub fn answer(&mut self, i: &Inst, op: u16, of: &[Value]) {
        let Some(result) = i.results.first() else {
            return;
        };
        let ty = self.m.ty(self.b.values[result]);
        let one = self.t.scalar(ty.scalar().unwrap_or(Scalar::U32));
        // Hit objects count the numbers in another type.
        let is_byte = OPS[op as usize].types.ends_with('c');
        let place = |e: &mut Self, n: u32| if is_byte { e.byte(n) } else { e.int(n) };
        let mut out = List::new();
        let mut ask = |e: &mut Self, which: &[Value]| {
            let args: List<Value> = of.iter().chain(which).copied().collect();
            out.push(e.dx_call(op, one, &args));
        };
        match ty {
            // The operation has the rows of the other form of the matrix, where a point stands on the right.
            Type::Matrix { rows, cols, .. } => {
                for r in 0..rows as u32 {
                    for c in 0..cols as u32 {
                        let which = [self.int(c), place(self, r)];
                        ask(self, &which);
                    }
                }
            }
            Type::Vector(_, n) => {
                for k in 0..n as u32 {
                    let which = [place(self, k)];
                    ask(self, &which);
                }
            }
            _ => ask(self, &[]),
        }
        self.give(i, &out);
    }
}
