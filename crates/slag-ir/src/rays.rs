//! Rays: what a query does, and what a program can ask about a ray and what it hits.

use crate::op::names;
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
    /// How an any-hit shader ends before its last statement.
    HitEnd {
        /// The hit does not count, and the search goes on.
        Ignore "ignore",
        /// The hit counts, and the search is over.
        Accept "accept",
    }
}

names! {
    /// What [`crate::Op::RayQueryGet`] and [`crate::Op::RayGet`] give. Each of them has only some of these.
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
    }
}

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
            FrontFace | NonOpaqueBox | IsSphere | IsSwept => Type::Scalar(Scalar::Bool),
            HitType | Flags | InstanceIndex | InstanceId | PrimitiveIndex | GeometryIndex
            | RecordOffset | ClusterId | HitKind => Type::Scalar(Scalar::U32),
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
