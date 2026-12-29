//! Hit objects: what a ray has found, before its shaders run.
//!
//! A hit is a value that no instruction changes. A step that changes one gives another value, and the variable of the program holds the newest.

use super::emit::{Emitter, MAX_LEAVES};
use super::ir::{self as ll, Ty, TyId, Value};
use super::memory::{Cell, Object, Part, Place};
use super::table::op;
use crate::instead;
use slag_base::{List, Name, Table, list, text};
use slag_ir::*;

/// The operation that answers a question about a hit.
fn question(v: RayValue) -> Option<u16> {
    use RayValue::*;
    Some(match v {
        IsMiss => op::HIT_OBJECT_IS_MISS,
        IsHit => op::HIT_OBJECT_IS_HIT,
        IsEmpty => op::HIT_OBJECT_IS_NOP,
        Record => op::HIT_OBJECT_SHADER_TABLE_INDEX,
        RootConstant => op::HIT_OBJECT_LOAD_LOCAL_ROOT_TABLE_CONSTANT,
        InstanceIndex => op::HIT_OBJECT_INSTANCE_INDEX,
        InstanceId => op::HIT_OBJECT_INSTANCE_ID,
        GeometryIndex => op::HIT_OBJECT_GEOMETRY_INDEX,
        PrimitiveIndex => op::HIT_OBJECT_PRIMITIVE_INDEX,
        HitKind => op::HIT_OBJECT_HIT_KIND,
        ObjectOrigin => op::HIT_OBJECT_OBJECT_RAY_ORIGIN,
        ObjectDirection => op::HIT_OBJECT_OBJECT_RAY_DIRECTION,
        WorldOrigin => op::HIT_OBJECT_WORLD_RAY_ORIGIN,
        WorldDirection => op::HIT_OBJECT_WORLD_RAY_DIRECTION,
        ObjectToWorld => op::HIT_OBJECT_OBJECT_TO_WORLD3X4,
        WorldToObject => op::HIT_OBJECT_WORLD_TO_OBJECT3X4,
        MinDistance => op::HIT_OBJECT_RAY_T_MIN,
        Distance => op::HIT_OBJECT_RAY_T_CURRENT,
        Flags => op::HIT_OBJECT_RAY_FLAGS,
        // Direct3D has these two from shader model 6.10 on.
        TrianglePositions | ClusterId => return None,
        RecordAddress | Time | SpherePosition | SphereRadius | SweptPositions | SweptRadii
        | IsSphere | IsSwept => return None,
        // Only a query or a shader that a ray runs has them.
        LaunchIndex | LaunchSize | HitType | RecordOffset | Barycentrics | FrontFace
        | NonOpaqueBox | SweptParameter => return None,
    })
}

impl Emitter<'_> {
    /// How many hits a variable of this type has, if it is one for hits.
    pub fn hits_in(&self, t: TypeId) -> Option<u64> {
        match self.m.ty(t) {
            Type::HitObject => Some(1),
            Type::Array { elem, len, .. } => Some(self.hits_in(elem)?.saturating_mul(len as u64)),
            _ => None,
        }
    }
    /// Finds the variables that get a hit before anybody asks for the one that they have at first.
    pub fn find_filled(&mut self) {
        let b = self.b;
        let is_hit = |t: TypeId| matches!(self.m.ty(t), Type::Ptr { to, .. } if self.m.ty(to) == Type::HitObject);
        let mut region = Table::new();
        region.resize(b.insts.len(), b.root);
        for r in b.regions.ids() {
            for &i in b.insts_of(r) {
                region[i] = r;
            }
        }
        // The regions of the variables that nobody has used so far.
        let mut fresh: Table<ValueId, Option<RegionId>> = Table::new();
        fresh.resize(b.values.len(), None);
        for i in b.walk() {
            let inst = &b.insts[i];
            if inst.op == Op::Var
                && let Some(v) = b.result(i).filter(|&v| is_hit(b.values[v]))
            {
                fresh[v] = Some(region[i]);
            }
            let fills = inst.op == Op::HitObject && {
                let step = HitStep::from_bits(inst.data);
                !step.is_reading() && step != HitStep::SetRecord
            };
            for (k, v) in b.args(i).iter().enumerate() {
                if let Some(v) = v.as_value()
                    && let Some(home) = fresh[v].take()
                    // From another region the code can go on without this step.
                    && k == 0
                    && fills
                    && region[i] == home
                {
                    self.rays.filled.insert(v);
                }
            }
        }
    }
    pub fn hit_type(&mut self) -> TyId {
        let p = self.out.ptr(self.t.byte, 0);
        self.known_struct("dx.types.HitObject", list![p])
    }
    /// A variable for hits, without any of them.
    pub fn make_hits(&mut self, count: u64, name: Name) -> u32 {
        let mut parts = List::new();
        if count > MAX_LEAVES {
            self.unsupported("so many hit objects in one variable in DXIL");
        } else {
            let one = self.hit_type();
            let ty = match count {
                1 => one,
                _ => self.out.add_type(Ty::Array(count, one)),
            };
            parts.push(Part {
                // Nobody reads a number from this memory.
                cell: Cell::Number(Scalar::U32),
                len: count as u32,
                ptr: self.allocate(ty, name),
                ty,
            });
        }
        self.objects.push(Object { parts, space: 0 });
        self.objects.len() as u32 - 1
    }
    /// Gives each hit of a variable the value that it has at first: it stands for no ray.
    pub fn empty_hits(&mut self, object: u32) {
        let ty = self.hit_type();
        let len = self.objects[object as usize]
            .parts
            .first()
            .map_or(0, |p| p.len);
        for n in 0..len {
            let hit = self.dx_call(op::HIT_OBJECT_MAKE_NOP, self.t.void, &[]);
            let ptr = self.element_address(object, n);
            self.keep(ptr, ty, hit);
        }
    }
    fn hit_address(&mut self, v: Val) -> Value {
        match self.place(v) {
            Some(Place::Memory { object, part, at }) => self.address(object, part, at).0,
            _ => {
                self.internal(text!("a hit object is not in a variable"));
                Value::Arg(0)
            }
        }
    }
    /// The hit that is in a variable.
    fn hit(&mut self, v: Val) -> Value {
        let ty = self.hit_type();
        let ptr = self.hit_address(v);
        let i = self.raw(ll::Op::Load, ty, &[ptr], 0);
        self.build.f.insts[i].align = super::build::natural_alignment(self.out.ty(ty));
        Value::Inst(i)
    }
    fn keep(&mut self, ptr: Value, ty: TyId, hit: Value) {
        let i = self.raw(ll::Op::Store, self.t.void, &[ptr, hit], 0);
        self.build.f.insts[i].align = super::build::natural_alignment(self.out.ty(ty));
    }
    /// An instruction that makes a hit, uses one or asks it something.
    pub fn hit_object(&mut self, i: &Inst, args: &[Val]) {
        self.need(9, "a hit object");
        let void = self.t.void;
        match i.op {
            Op::HitObjectGet => {
                let value = RayValue::from_bits(i.data);
                let Some(op) = question(value) else {
                    let name = value.name();
                    if matches!(value, RayValue::TrianglePositions | RayValue::ClusterId) {
                        self.unsupported(text!("the value '{name}' of a hit object in DXIL"));
                    } else {
                        self.absent(text!("value '{name}' of a hit object"), instead::NOTHING);
                    }
                    return;
                };
                let mut of = list![self.hit(args[0])];
                of.extend(self.operands(&args[1..]));
                if let Some(at) = of.get(1).and_then(|v| self.out.as_int(*v))
                    && at % 4 != 0
                {
                    self.exceeds(
                        text!("a constant of a shader record is at byte {at}, which is no multiple of 4"),
                        "count the bytes from the start of the record, 4 for each number",
                    );
                }
                self.answer(i, op, &of);
            }
            Op::ReorderThread => {
                let (hit, hint) = match args {
                    [hint, bits] => {
                        let none = self.dx_call(op::HIT_OBJECT_MAKE_NOP, void, &[]);
                        (none, self.operands(&[*hint, *bits]))
                    }
                    [hit, hint @ ..] => (self.hit(*hit), self.operands(hint)),
                    [] => return,
                };
                let mut all = list![hit];
                all.extend(hint);
                if all.len() == 1 {
                    // No bit of the hint counts.
                    all.extend([self.undef(self.t.int), self.int(0)]);
                }
                self.dx_call(op::MAYBE_REORDER_THREAD, void, &all);
            }
            _ => self.hit_step(HitStep::from_bits(i.data), args),
        }
    }
    fn hit_step(&mut self, step: HitStep, args: &[Val]) {
        let void = self.t.void;
        let made = match step {
            HitStep::Trace if args.len() > 12 => {
                return self.absent("rays with a time", "leave the time out for Direct3D");
            }
            HitStep::Miss if args.len() > 7 => {
                return self.absent("rays with a time", "leave the time out for Direct3D");
            }
            HitStep::Trace => {
                let mut all = self.operands(&args[1..11]);
                let payload = self.sent(args[11]);
                all.push(payload);
                let of = self.type_of(payload);
                self.dx_call(op::HIT_OBJECT_TRACE_RAY, of, &all)
            }
            HitStep::Miss => {
                let all = self.operands(&args[1..]);
                self.dx_call(op::HIT_OBJECT_MAKE_MISS, void, &all)
            }
            HitStep::Empty => self.dx_call(op::HIT_OBJECT_MAKE_NOP, void, &[]),
            HitStep::FromQuery => {
                let mut all = list![self.query(args[1])];
                if let [kind, attributes] = args[2..] {
                    all.extend(self.operands(&[kind]));
                    let p = self.packed_attributes(attributes);
                    all.push(p);
                    let of = self.type_of(p);
                    self.dx_call(op::HIT_OBJECT_FROM_RAY_QUERY_WITH_ATTRS, of, &all)
                } else {
                    self.dx_call(op::HIT_OBJECT_FROM_RAY_QUERY, void, &all)
                }
            }
            HitStep::Make | HitStep::MakeAt => {
                let what = "hits that a program makes from numbers";
                return self.absent(what, instead::TRACED);
            }
            HitStep::SetRecord => {
                let mut all = list![self.hit(args[0])];
                all.extend(self.operands(&args[1..]));
                self.dx_call(op::HIT_OBJECT_SET_SHADER_TABLE_INDEX, void, &all)
            }
            HitStep::Invoke | HitStep::Attributes => {
                let hit = self.hit(args[0]);
                let shared = self.sent(args[1]);
                let of = self.type_of(shared);
                let op = match step {
                    HitStep::Invoke => op::HIT_OBJECT_INVOKE,
                    _ => {
                        let ty = self.packed_type(self.target_of(args[1]));
                        self.check_attributes(self.size_of(ty).0);
                        op::HIT_OBJECT_ATTRIBUTES
                    }
                };
                self.dx_call(op, of, &[hit, shared]);
                return;
            }
        };
        let ty = self.hit_type();
        let ptr = self.hit_address(args[0]);
        self.keep(ptr, ty, made);
    }
}
