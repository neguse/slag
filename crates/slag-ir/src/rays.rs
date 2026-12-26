//! Rays: what a query does, and what a program can ask about a ray and what it hits.

use crate::body::Inst;
use crate::op::{Op, names};
use crate::types::{Major, Scalar, Type, TypeId, Types};
use slag_base::List;

names! {
    /// What [`crate::Op::RayQuery`] does. The first operand is always the address of the query.
    RayStep {
        /// Starts a ray: `[query, acceleration structure, flags, mask, origin, smallest distance, direction, largest distance]`.
        /// The flags include those in the type of the query.
        Trace "trace",
        /// Goes on to the next candidate that the program has to judge. Gives whether there is one.
        Proceed "proceed",
        /// Ends the search. What was committed before stays.
        Abort "abort",
        /// The candidate, a triangle, becomes the closest hit.
        CommitTriangle "commit_triangle",
        /// `[query, distance]`. The candidate, a box, becomes the closest hit at this distance.
        CommitBox "commit_box",
    }
}

names! {
    /// What [`crate::Op::HitObject`] does. The first operand is always the address of the hit.
    HitStep {
        /// The hit is what a ray finds, whose shaders do not run yet. The operands are those of [`crate::Op::TraceRay`].
        Trace "trace",
        /// `[hit, acceleration structure, instance, geometry, primitive, kind, offset and stride of the records with the shaders of the hit,
        /// origin, smallest distance, direction, largest distance, attributes]`, and the time of the ray if it has one.
        Make "make",
        /// The same with one number in the place of the offset and the stride, which is that of the record.
        MakeAt "make_at",
        /// `[hit, flags, number of the miss shader, origin, smallest distance, direction, largest distance]`, and the time of the ray if it has one.
        Miss "miss",
        /// The hit stands for no ray at all.
        Empty "empty",
        /// `[hit, query]`, and the kind and the attributes of the hit if the program has found it in a box.
        FromQuery "from_query",
        /// `[hit, address of the payload]`. Runs the shaders of the hit.
        Invoke "invoke",
        /// `[hit, number of the record]`
        SetRecord "set_record",
        /// `[hit, address]`. Stores the attributes there.
        Attributes "attributes",
    }
}

names! {
    /// How an any-hit shader ends before its last statement.
    HitEnd {
        /// The hit does not count, and the search goes on.
        Ignore "ignore",
        /// The hit counts, and the search is over.
        Accept "accept",
    }
}

names! {
    /// What [`crate::Op::RayQueryGet`], [`crate::Op::HitObjectGet`] and [`crate::Op::RayGet`] give. Each of them has only some of these.
    ///
    /// The words "candidate" and "committed" say which of the two hits of a query is meant. A query has both at the same time.
    RayValue {
        /// For a candidate 0 is a triangle and 1 a box. For a committed hit 0 is none, 1 a triangle and 2 a box.
        HitType "hit_type",
        /// How far away the hit is, in lengths of the direction.
        Distance "distance",
        MinDistance "min_distance",
        Flags "flags",
        WorldOrigin "world_origin",
        WorldDirection "world_direction",
        /// The ray as the object of the hit sees it.
        ObjectOrigin "object_origin",
        ObjectDirection "object_direction",
        /// Four rows with three components, as Direct3D has them with `4x3` in the name. A point is multiplied from the left.
        ObjectToWorld "object_to_world",
        WorldToObject "world_to_object",
        /// Where the instance is in the acceleration structure.
        InstanceIndex "instance_index",
        /// The number that the host gave to the instance.
        InstanceId "instance_id",
        PrimitiveIndex "primitive_index",
        GeometryIndex "geometry_index",
        /// What the instance adds to the number of the record with the shaders of the hit.
        RecordOffset "record_offset",
        /// The parts that the second and the third vertex have in the point that was hit.
        Barycentrics "barycentrics",
        FrontFace "front_face",
        /// Whether the candidate is a box that the host has not declared opaque.
        NonOpaqueBox "non_opaque_box",
        TrianglePositions "triangle_positions",
        ClusterId "cluster_id",
        SpherePosition "sphere_position",
        SphereRadius "sphere_radius",
        /// The two ends of a swept sphere.
        SweptPositions "swept_positions",
        SweptRadii "swept_radii",
        /// Where between the two ends the hit is, from 0 to 1.
        SweptParameter "swept_parameter",
        IsSphere "is_sphere",
        IsSwept "is_swept",
        /// Which of the rays that the host has started this is, and how many there are.
        LaunchIndex "launch_index",
        LaunchSize "launch_size",
        /// The number from the intersection shader, or one for each side of a triangle.
        HitKind "hit_kind",
        /// When in the movement of the scene the ray is.
        Time "time",
        /// Whether a hit object stands for a ray without a hit, for one with a hit, or for no ray.
        IsMiss "is_miss",
        IsHit "is_hit",
        IsEmpty "is_empty",
        /// The number of the record with the shaders of a hit object.
        Record "record",
        /// The address of the data in this record.
        RecordAddress "record_address",
        /// A number in this record, whose offset in bytes is the second operand of the question.
        RootConstant "root_constant",
    }
}

/// The flag `RAY_FLAG_FORCE_OMM_2_STATE`, which belongs to opacity micromaps.
pub const MICROMAPS: u32 = 0x400;

/// In the `data` of a question to a query: the committed hit is meant, not the candidate.
pub const COMMITTED: u32 = 1 << 8;

impl RayValue {
    /// The type of the answer, which is the same for every target.
    pub fn ty(self, types: &mut Types) -> TypeId {
        use RayValue::*;
        let float3 = Type::Vector(Scalar::F32, 3);
        let t = match self {
            Distance | MinDistance | SphereRadius | SweptParameter | Time => {
                Type::Scalar(Scalar::F32)
            }
            LaunchIndex | LaunchSize => Type::Vector(Scalar::U32, 3),
            Barycentrics => Type::Vector(Scalar::F32, 2),
            WorldOrigin | WorldDirection | ObjectOrigin | ObjectDirection | SpherePosition => {
                float3
            }
            ObjectToWorld | WorldToObject => Type::Matrix {
                scalar: Scalar::F32,
                rows: 4,
                cols: 3,
                major: Major::Row,
            },
            TrianglePositions | SweptPositions => {
                let elem = types.add(float3);
                return types.array(elem, if self == SweptPositions { 2 } else { 3 });
            }
            SweptRadii => {
                let elem = types.scalar(Scalar::F32);
                return types.array(elem, 2);
            }
            RecordAddress => Type::Vector(Scalar::U32, 2),
            FrontFace | NonOpaqueBox | IsSphere | IsSwept | IsMiss | IsHit | IsEmpty => {
                Type::Scalar(Scalar::Bool)
            }
            HitType | Flags | InstanceIndex | InstanceId | PrimitiveIndex | GeometryIndex
            | RecordOffset | ClusterId | HitKind | Record | RootConstant => {
                Type::Scalar(Scalar::U32)
            }
        };
        types.add(t)
    }
    /// Whether it belongs to the ray itself, so that there is no difference between a candidate and a committed hit.
    pub fn is_of_ray(self) -> bool {
        use RayValue::*;
        matches!(self, MinDistance | Flags | WorldOrigin | WorldDirection)
    }
}

impl RayStep {
    /// The types of the operands behind the query, and of the result.
    pub fn signature(self, types: &mut Types) -> (List<TypeId>, Option<TypeId>) {
        let [uint, float, bool_] =
            [Scalar::U32, Scalar::F32, Scalar::Bool].map(|s| types.scalar(s));
        let float3 = types.vector(Scalar::F32, 3);
        match self {
            RayStep::Trace => {
                let scene = types.add(Type::AccelerationStructure);
                let all = [scene, uint, uint, float3, float, float3, float];
                (List::from(all), None)
            }
            RayStep::Proceed => (List::new(), Some(bool_)),
            RayStep::Abort | RayStep::CommitTriangle => (List::new(), None),
            RayStep::CommitBox => (List::from([float]), None),
        }
    }
}

impl HitStep {
    /// The operands between the hit and the ones whose types depend on the program.
    pub fn signature(self, types: &mut Types) -> List<TypeId> {
        let [uint, float] = [Scalar::U32, Scalar::F32].map(|s| types.scalar(s));
        let float3 = types.vector(Scalar::F32, 3);
        let scene = types.add(Type::AccelerationStructure);
        let ray = [float3, float, float3, float];
        let mut all = List::new();
        match self {
            HitStep::Trace => all.extend(trace_operands(types)),
            HitStep::Make | HitStep::MakeAt => {
                all.push(scene);
                let numbers = if self == HitStep::Make { 6 } else { 5 };
                all.extend(core::iter::repeat_n(uint, numbers));
                all.extend(ray);
            }
            HitStep::Miss => {
                all.extend([uint, uint]);
                all.extend(ray);
            }
            HitStep::SetRecord => all.push(uint),
            HitStep::Empty | HitStep::FromQuery | HitStep::Invoke | HitStep::Attributes => {}
        }
        all
    }
    /// Whether the hit stays as it was.
    pub fn is_reading(self) -> bool {
        matches!(self, HitStep::Invoke | HitStep::Attributes)
    }
}

/// What a value is for that a shader exchanges with the others of a ray.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Debug)]
pub enum Role {
    Payload,
    Callable,
    Attributes,
    /// The attributes in a hit object, which a shader can have of several types.
    OfObject,
}

/// The operand that the other shaders of a ray see: what it is for, its number, and whether it is an address.
pub fn passed(i: &Inst) -> Option<(Role, usize, bool)> {
    Some(match i.op {
        Op::TraceRay => (Role::Payload, 10, true),
        Op::CallShader => (Role::Callable, 1, true),
        Op::ReportHit => (Role::Attributes, 2, false),
        Op::HitObject => match HitStep::from_bits(i.data) {
            HitStep::Trace => (Role::Payload, 11, true),
            HitStep::Invoke => (Role::Payload, 1, true),
            HitStep::Make => (Role::OfObject, 12, false),
            HitStep::MakeAt => (Role::OfObject, 11, false),
            // The hit of a triangle has no attributes of its own.
            HitStep::FromQuery if i.args.len() > 3 => (Role::OfObject, 3, false),
            HitStep::Attributes => (Role::OfObject, 1, true),
            _ => return None,
        },
        _ => return None,
    })
}

/// The types of the operands of [`crate::Op::TraceRay`] before the payload.
pub fn trace_operands(types: &mut Types) -> [TypeId; 10] {
    let scene = types.add(Type::AccelerationStructure);
    let [uint, float] = [Scalar::U32, Scalar::F32].map(|s| types.scalar(s));
    let float3 = types.vector(Scalar::F32, 3);
    [
        scene, uint, uint, uint, uint, uint, float3, float, float3, float,
    ]
}

/// Which shaders read a field of a payload and which ones write it. Direct3D wants to know this from version 6.7 on.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub struct PayloadAccess {
    /// A bit for each of [`PayloadAccess::STAGES`]. `None` when the source says nothing.
    pub read: Option<u8>,
    pub write: Option<u8>,
}

impl PayloadAccess {
    /// The shader that starts the ray, and those that the ray runs.
    pub const STAGES: [&'static str; 4] = ["caller", "anyhit", "closesthit", "miss"];
    pub const ALL: u8 = 0xf;
    /// The bit of the shader that starts the ray.
    pub const CALLER: u8 = 1;

    /// The names of the stages in a set.
    pub fn names(set: u8) -> impl Iterator<Item = &'static str> {
        let all = Self::STAGES.iter().enumerate();
        all.filter(move |(k, _)| set >> k & 1 != 0).map(|(_, n)| *n)
    }
    /// The bit of a stage.
    pub fn bit(name: &str) -> Option<u8> {
        let at = Self::STAGES.iter().position(|s| *s == name)?;
        Some(1 << at)
    }
}
