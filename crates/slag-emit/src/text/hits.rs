//! Hit objects: what a ray has found, before its shaders run.

use super::expr::Expr;
use super::*;
use crate::hits::{Vendor, is_zero};

/// The function of HLSL and the one of GLSL behind `hitObject` that answer a question.
/// An empty name means that the language has none.
fn names(v: RayValue) -> [&'static str; 2] {
    use RayValue::*;
    match v {
        IsMiss => ["IsMiss", "IsMiss"],
        IsHit => ["IsHit", "IsHit"],
        IsEmpty => ["IsNop", "IsEmpty"],
        Record => ["GetShaderTableIndex", "GetShaderBindingTableRecordIndex"],
        RecordAddress => ["", "GetShaderRecordBufferHandle"],
        RootConstant => ["LoadLocalRootTableConstant", ""],
        InstanceIndex => ["GetInstanceIndex", "GetInstanceId"],
        InstanceId => ["GetInstanceID", "GetInstanceCustomIndex"],
        GeometryIndex => ["GetGeometryIndex"; 2],
        PrimitiveIndex => ["GetPrimitiveIndex"; 2],
        HitKind => ["GetHitKind"; 2],
        ObjectOrigin => ["GetObjectRayOrigin"; 2],
        ObjectDirection => ["GetObjectRayDirection"; 2],
        WorldOrigin => ["GetWorldRayOrigin"; 2],
        WorldDirection => ["GetWorldRayDirection"; 2],
        ObjectToWorld => ["GetObjectToWorld4x3", "GetObjectToWorld"],
        WorldToObject => ["GetWorldToObject4x3", "GetWorldToObject"],
        MinDistance => ["GetRayTMin"; 2],
        Distance => ["GetRayTCurrent", "GetRayTMax"],
        Flags => ["GetRayFlags"; 2],
        Time => ["", "GetCurrentTime"],
        TrianglePositions => ["", "GetIntersectionTriangleVertexPositions"],
        ClusterId => ["", "GetClusterId"],
        SpherePosition | SphereRadius | SweptPositions | SweptRadii | IsSphere | IsSwept
        | LaunchIndex | LaunchSize | HitType | RecordOffset | Barycentrics | FrontFace
        | NonOpaqueBox | SweptParameter => ["", ""],
    }
}

/// What the extension for all devices has and the one of the vendor lacks.
fn is_only_ext(v: RayValue) -> bool {
    matches!(v, RayValue::Flags | RayValue::TrianglePositions)
}

impl Emitter<'_> {
    /// Says that the file uses hit objects, and tells from whom it has them.
    fn need_hits(&mut self) -> Vendor {
        let vendor = *self
            .hits_of
            .get_or_insert_with(|| Vendor::of(self.m, self.options.has_nv_hits));
        self.need_rays("GL_EXT_ray_tracing");
        self.extension(match vendor {
            Vendor::Nv => "GL_NV_shader_invocation_reorder",
            Vendor::Ext => "GL_EXT_shader_invocation_reorder",
        });
        vendor
    }
    pub fn hit_type(&mut self) -> Text {
        match self.lang {
            Lang::Glsl => text!("hitObject{}", self.need_hits().suffix()),
            _ => "dx::HitObject".into(),
        }
    }
    /// The word before a variable with the attributes of a hit object.
    pub fn hit_attribute_word(&mut self) -> &'static str {
        match self.need_hits() {
            Vendor::Nv => "hitObjectAttributeNV",
            Vendor::Ext => "hitObjectAttributeEXT",
        }
    }
    /// An instruction that fills a hit object, uses one or asks it something.
    pub fn hit_object(&mut self, i: &Inst, args: &[Expr], result: Type) -> Expr {
        let texts: List<Text> = args.iter().map(|a| a.arg(self.lang)).collect();
        match (i.op, self.lang) {
            (Op::HitObject, Lang::Glsl) => self.hit_step_glsl(i, args, texts),
            (Op::HitObject, Lang::Hlsl) => self.hit_step_hlsl(i, args, texts),
            (Op::HitObjectGet, Lang::Glsl) => {
                self.hit_value_glsl(RayValue::from_bits(i.data), texts, result)
            }
            (Op::HitObjectGet, Lang::Hlsl) => {
                let value = RayValue::from_bits(i.data);
                match names(value)[0] {
                    "" => {
                        let what = text!("value '{}' of a hit object", value.name());
                        self.absent(what, crate::instead::NOTHING);
                        Expr::atom("0")
                    }
                    name => args[0].method(self.lang, name, &texts[1..]),
                }
            }
            (Op::ReorderThread, Lang::Glsl) => {
                let name = text!("reorderThread{}", self.need_hits().suffix());
                Expr::call(&name, &texts)
            }
            (Op::ReorderThread, Lang::Hlsl) => Expr::call("dx::MaybeReorderThread", &texts),
            (op, _) => {
                self.lacks_operation(op.name());
                Expr::atom("0")
            }
        }
    }
    fn lacks_hit(&mut self, what: &str) -> Expr {
        self.unsupported(what);
        Expr::atom("0")
    }
    fn hit_step_glsl(&mut self, i: &Inst, args: &[Expr], mut texts: List<Text>) -> Expr {
        let vendor = self.need_hits();
        let step = HitStep::from_bits(i.data);
        // What the shader exchanges with others is the operand behind the fixed ones, and the time comes before it.
        let shared = match step {
            // GLSL has no function for this, so there is nothing to exchange either.
            HitStep::FromQuery => None,
            _ => slag_ir::rays::passed(i).map(|(_, at, _)| at),
        };
        if let Some(at) = shared {
            texts[at] = self.payload_name(i, at);
        }
        let has_time = match (step, shared) {
            (HitStep::Miss, _) => texts.len() > 7,
            (_, Some(at)) => texts.len() > at + 1,
            _ => false,
        };
        if has_time {
            self.extension("GL_NV_ray_tracing_motion_blur");
            if let Some(at) = shared {
                texts.swap(at, at + 1);
            }
        }
        let name = match step {
            HitStep::Trace => "TraceRay",
            HitStep::Make | HitStep::MakeAt => {
                // The numbers of the hit have a sign there.
                let [uint, int] = [Scalar::U32, Scalar::I32].map(Type::Scalar);
                for at in 2..5 {
                    texts[at] = self.cast(&args[at], uint, int).arg(self.lang);
                }
                // The primitive comes before the geometry here.
                texts.swap(3, 4);
                match step {
                    HitStep::Make => "RecordHit",
                    _ => "RecordHitWithIndex",
                }
            }
            HitStep::Miss => {
                if vendor == Vendor::Nv {
                    if !is_zero(self.m, self.body().args[i.args.at(1)]) {
                        return self
                            .lacks_hit("a miss with ray flags in GL_NV_shader_invocation_reorder");
                    }
                    texts.remove(1);
                }
                "RecordMiss"
            }
            HitStep::Empty => "RecordEmpty",
            HitStep::Invoke => "ExecuteShader",
            HitStep::Attributes => "GetAttributes",
            HitStep::SetRecord if vendor == Vendor::Ext => "SetShaderBindingTableRecordIndex",
            HitStep::SetRecord => {
                return self.lacks_hit(
                    "another record for a hit object in GL_NV_shader_invocation_reorder",
                );
            }
            HitStep::FromQuery => return self.lacks_hit("a hit object from a ray query in GLSL"),
        };
        let motion = if has_time { "Motion" } else { "" };
        Expr::call(&text!("hitObject{name}{motion}{}", vendor.suffix()), &texts)
    }
    fn hit_step_hlsl(&mut self, i: &Inst, args: &[Expr], texts: List<Text>) -> Expr {
        let mut ray = |at: usize| {
            let name = self.namer.temp();
            let [origin, min, direction, max] = [0, 1, 2, 3].map(|k| texts[at + k].clone());
            self.put(text!(
                "RayDesc {name} = {{ {origin}, {min}, {direction}, {max} }};"
            ));
            name
        };
        let step = HitStep::from_bits(i.data);
        let (name, given) = match step {
            HitStep::Trace if texts.len() > 12 => {
                self.absent("rays with a time", "leave the time out for HLSL");
                return Expr::atom("0");
            }
            HitStep::Trace => {
                let ray = ray(7);
                let mut all = List::from(&texts[1..7]);
                all.extend([ray, texts[11].clone()]);
                ("TraceRay", all)
            }
            HitStep::Miss if texts.len() > 7 => {
                self.absent("rays with a time", "leave the time out for HLSL");
                return Expr::atom("0");
            }
            HitStep::Miss => {
                let ray = ray(3);
                (
                    "MakeMiss",
                    List::from([texts[1].clone(), texts[2].clone(), ray]),
                )
            }
            HitStep::Empty => ("MakeNop", List::new()),
            HitStep::FromQuery => {
                let mut all = List::from(&texts[1..]);
                if all.len() > 2 {
                    all[2] = self.attributes_hlsl(i, 3, &texts[3]);
                }
                ("FromRayQuery", all)
            }
            HitStep::Make | HitStep::MakeAt => {
                self.absent(
                    "hits that a program makes from numbers",
                    crate::instead::TRACED,
                );
                return Expr::atom("0");
            }
            HitStep::Invoke => return Expr::call("dx::HitObject::Invoke", &texts),
            HitStep::SetRecord => {
                return args[0].method(self.lang, "SetShaderTableIndex", &texts[1..]);
            }
            HitStep::Attributes => return args[0].method(self.lang, "GetAttributes", &texts[1..]),
        };
        let call = Expr::call(&text!("dx::HitObject::{name}"), &given).text;
        Expr::atom(text!("{} = {call}", args[0].text))
    }
    fn hit_value_glsl(&mut self, v: RayValue, mut texts: List<Text>, t: Type) -> Expr {
        let vendor = self.need_hits();
        let name = names(v)[1];
        if name.is_empty() {
            return self.lacks_hit("this value of a hit object in GLSL");
        }
        if vendor == Vendor::Nv && is_only_ext(v) {
            return self.lacks_hit("this value of a hit object in GL_NV_shader_invocation_reorder");
        }
        let name = text!("hitObject{name}{}", vendor.suffix());
        match v {
            RayValue::TrianglePositions => {
                self.extension("GL_EXT_ray_tracing_position_fetch");
                // The function fills an array.
                let list = self.namer.temp();
                self.put(text!("vec3 {list}[3];"));
                texts.push(list.clone());
                let call = Expr::call(&name, &texts).text;
                self.put(text!("{call};"));
                return Expr::atom(list);
            }
            RayValue::ClusterId => self.extension("GL_NV_cluster_acceleration_structure"),
            RayValue::RecordAddress => self.extension("GL_EXT_buffer_reference_uvec2"),
            _ => {}
        }
        let call = Expr::call(&name, &texts);
        match t.scalar() {
            // Some of these numbers have a sign there.
            Some(Scalar::U32) if t.width() == Some(1) => Expr::call("uint", &[call.text]),
            _ => call,
        }
    }
    /// A variable with the attributes of a hit, because DXC finds their type only by one.
    pub fn attributes_hlsl(&mut self, i: &Inst, at: usize, given: &Text) -> Text {
        let body = self.body();
        let ty = self.val_type(body, body.args[i.args.at(at)]);
        let is_name = given.chars().all(|c| c.is_ascii_alphanumeric() || c == '_');
        let (Type::Struct(s), false) = (ty, is_name) else {
            return given.clone();
        };
        let ty = self.struct_name(s, Abi::Value);
        let hit = self.namer.temp();
        self.put(text!("{ty} {hit} = {given};"));
        hit
    }
}
