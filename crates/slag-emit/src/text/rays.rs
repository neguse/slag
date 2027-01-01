//! Rays: those that a shader follows by itself, and the shaders that a ray runs.

use super::expr::{Expr, Prec};
use super::numbers::Numbered;
use super::*;
use crate::flags;
use crate::hits::location;
use slag_ir::rays::COMMITTED;

/// The names of an answer: in HLSL for the candidate and for the committed hit, in GLSL between `rayQueryGet` and `EXT`, and in MSL.
/// `@` in the last stands for the hit that is meant. An empty name means that the language has no answer.
type Names = ([&'static str; 2], &'static str, &'static str);

fn names(v: RayValue) -> Names {
    use RayValue::*;
    match v {
        // These two are numbers of an enumeration in MSL.
        HitType => (
            ["CandidateType", "CommittedStatus"],
            "IntersectionType",
            "get_@_intersection_type",
        ),
        Distance => (
            ["CandidateTriangleRayT", "CommittedRayT"],
            "IntersectionT",
            "",
        ),
        Flags => (["RayFlags"; 2], "RayFlags", "get_intersection_params"),
        MinDistance => (["RayTMin"; 2], "RayTMin", "get_ray_min_distance"),
        WorldOrigin => (
            ["WorldRayOrigin"; 2],
            "WorldRayOrigin",
            "get_world_space_ray_origin",
        ),
        WorldDirection => (
            ["WorldRayDirection"; 2],
            "WorldRayDirection",
            "get_world_space_ray_direction",
        ),
        ObjectOrigin => (
            ["CandidateObjectRayOrigin", "CommittedObjectRayOrigin"],
            "IntersectionObjectRayOrigin",
            "get_@_ray_origin",
        ),
        ObjectDirection => (
            ["CandidateObjectRayDirection", "CommittedObjectRayDirection"],
            "IntersectionObjectRayDirection",
            "get_@_ray_direction",
        ),
        ObjectToWorld => (
            ["CandidateObjectToWorld4x3", "CommittedObjectToWorld4x3"],
            "IntersectionObjectToWorld",
            "get_@_object_to_world_transform",
        ),
        WorldToObject => (
            ["CandidateWorldToObject4x3", "CommittedWorldToObject4x3"],
            "IntersectionWorldToObject",
            "get_@_world_to_object_transform",
        ),
        InstanceIndex => (
            ["CandidateInstanceIndex", "CommittedInstanceIndex"],
            "IntersectionInstanceId",
            "get_@_instance_id",
        ),
        InstanceId => (
            ["CandidateInstanceID", "CommittedInstanceID"],
            "IntersectionInstanceCustomIndex",
            "get_@_user_instance_id",
        ),
        PrimitiveIndex => (
            ["CandidatePrimitiveIndex", "CommittedPrimitiveIndex"],
            "IntersectionPrimitiveIndex",
            "get_@_primitive_id",
        ),
        GeometryIndex => (
            ["CandidateGeometryIndex", "CommittedGeometryIndex"],
            "IntersectionGeometryIndex",
            "get_@_geometry_id",
        ),
        RecordOffset => (
            [
                "CandidateInstanceContributionToHitGroupIndex",
                "CommittedInstanceContributionToHitGroupIndex",
            ],
            "IntersectionInstanceShaderBindingTableRecordOffset",
            "",
        ),
        Barycentrics => (
            [
                "CandidateTriangleBarycentrics",
                "CommittedTriangleBarycentrics",
            ],
            "IntersectionBarycentrics",
            "get_@_triangle_barycentric_coord",
        ),
        FrontFace => (
            ["CandidateTriangleFrontFace", "CommittedTriangleFrontFace"],
            "IntersectionFrontFace",
            "is_@_triangle_front_facing",
        ),
        NonOpaqueBox => (
            ["CandidateProceduralPrimitiveNonOpaque"; 2],
            "IntersectionCandidateAABBOpaque",
            "is_candidate_non_opaque_bounding_box",
        ),
        TrianglePositions => (["", ""], "IntersectionTriangleVertexPositions", ""),
        ClusterId => (["", ""], "IntersectionClusterId", ""),
        SpherePosition => (["", ""], "IntersectionSpherePosition", ""),
        SphereRadius => (["", ""], "IntersectionSphereRadius", ""),
        SweptPositions => (["", ""], "IntersectionLSSPositions", ""),
        SweptRadii => (["", ""], "IntersectionLSSRadii", ""),
        SweptParameter => (["", ""], "IntersectionLSSHitValue", ""),
        IsSphere => (["", ""], "SphereHit", ""),
        IsSwept => (["", ""], "LSSHit", ""),
        // Only a shader that a ray runs has them.
        LaunchIndex | LaunchSize | HitKind | Time => (["", ""], "", ""),
        // Only a hit object has them.
        IsMiss | IsHit | IsEmpty | Record | RecordAddress | RootConstant => (["", ""], "", ""),
    }
}

/// The function of HLSL and the variable of GLSL with a value of the ray or the hit for which a shader runs.
/// An empty name means that the language has none.
fn stage_names(v: RayValue) -> [&'static str; 2] {
    use RayValue::*;
    match v {
        LaunchIndex => ["DispatchRaysIndex", "gl_LaunchIDEXT"],
        LaunchSize => ["DispatchRaysDimensions", "gl_LaunchSizeEXT"],
        HitKind => ["HitKind", "gl_HitKindEXT"],
        Time => ["", "gl_CurrentRayTimeNV"],
        MinDistance => ["RayTMin", "gl_RayTminEXT"],
        Distance => ["RayTCurrent", "gl_RayTmaxEXT"],
        Flags => ["RayFlags", "gl_IncomingRayFlagsEXT"],
        WorldOrigin => ["WorldRayOrigin", "gl_WorldRayOriginEXT"],
        WorldDirection => ["WorldRayDirection", "gl_WorldRayDirectionEXT"],
        ObjectOrigin => ["ObjectRayOrigin", "gl_ObjectRayOriginEXT"],
        ObjectDirection => ["ObjectRayDirection", "gl_ObjectRayDirectionEXT"],
        ObjectToWorld => ["ObjectToWorld4x3", "gl_ObjectToWorldEXT"],
        WorldToObject => ["WorldToObject4x3", "gl_WorldToObjectEXT"],
        InstanceIndex => ["InstanceIndex", "gl_InstanceID"],
        InstanceId => ["InstanceID", "gl_InstanceCustomIndexEXT"],
        PrimitiveIndex => ["PrimitiveIndex", "gl_PrimitiveID"],
        GeometryIndex => ["GeometryIndex", "gl_GeometryIndexEXT"],
        TrianglePositions => ["", "gl_HitTriangleVertexPositionsEXT"],
        ClusterId => ["", "gl_ClusterIDNV"],
        SpherePosition => ["", "gl_HitSpherePositionNV"],
        SphereRadius => ["", "gl_HitSphereRadiusNV"],
        SweptPositions => ["", "gl_HitLSSPositionsNV"],
        SweptRadii => ["", "gl_HitLSSRadiiNV"],
        IsSphere => ["", "gl_HitIsSphereNV"],
        IsSwept => ["", "gl_HitIsLSSNV"],
        HitType | RecordOffset | Barycentrics | FrontFace | NonOpaqueBox | SweptParameter
        | IsMiss | IsHit | IsEmpty | Record | RecordAddress | RootConstant => ["", ""],
    }
}

/// Who uses a field of a payload.
pub fn access_hlsl(access: PayloadAccess) -> Text {
    let mut t = Text::new();
    for (word, set) in [("read", access.read), ("write", access.write)] {
        let Some(set) = set else { continue };
        let stages: List<Text> = PayloadAccess::names(set).map(Text::from).collect();
        t.push_str(&text!(" : {}", Expr::call(word, &stages).text));
    }
    t
}

/// The extension of GLSL for what only some vendors have.
fn vendor_extension(v: RayValue) -> Option<&'static str> {
    use RayValue::*;
    match v {
        ClusterId => Some("GL_NV_cluster_acceleration_structure"),
        SpherePosition | SphereRadius | SweptPositions | SweptRadii | SweptParameter | IsSphere
        | IsSwept => Some("GL_NV_linear_swept_spheres"),
        _ => None,
    }
}

/// The type of a query. The part about curves and motion is left out, because nothing here asks for it.
const METAL_QUERY: &str =
    "raytracing::intersection_query<raytracing::triangle_data, raytracing::instancing>";

/// The flags of a ray and what MSL has for them: the parameter with its setter, its getter and its value.
const METAL_FLAGS: &[(u32, &str, &str, &str)] = &[
    (
        0x1,
        "force_opacity",
        "get_forced_opacity",
        "forced_opacity::opaque",
    ),
    (
        0x2,
        "force_opacity",
        "get_forced_opacity",
        "forced_opacity::non_opaque",
    ),
    (
        0x4,
        "accept_any_intersection",
        "should_accept_any_intersection",
        "",
    ),
    (
        0x10,
        "set_triangle_cull_mode",
        "get_triangle_cull_mode",
        "triangle_cull_mode::back",
    ),
    (
        0x20,
        "set_triangle_cull_mode",
        "get_triangle_cull_mode",
        "triangle_cull_mode::front",
    ),
    (
        0x40,
        "set_opacity_cull_mode",
        "get_opacity_cull_mode",
        "opacity_cull_mode::opaque",
    ),
    (
        0x80,
        "set_opacity_cull_mode",
        "get_opacity_cull_mode",
        "opacity_cull_mode::non_opaque",
    ),
    (
        0x100,
        "set_geometry_cull_mode",
        "get_geometry_cull_mode",
        "geometry_cull_mode::triangle",
    ),
    (
        0x200,
        "set_geometry_cull_mode",
        "get_geometry_cull_mode",
        "geometry_cull_mode::bounding_box",
    ),
];

impl Expr {
    /// The call of a function of the object at this place.
    pub fn method(&self, lang: Lang, name: &str, args: &[Text]) -> Expr {
        let call = self.member(lang, &Expr::call(name, args).text);
        Expr::atom(call.text)
    }
}

impl Emitter<'_> {
    /// Says at the top of a file of GLSL that it uses rays, which only a later version of the language knows.
    pub fn need_rays(&mut self, extension: &str) {
        self.glsl_version = self.glsl_version.max(460);
        self.extension(extension);
    }
    pub fn query_type(&mut self, flags: u32) -> Text {
        match self.lang {
            Lang::Glsl => {
                self.need_rays("GL_EXT_ray_query");
                "rayQueryEXT".into()
            }
            Lang::Metal => METAL_QUERY.into(),
            _ if flags & flags::MICROMAPS != 0 => {
                text!("RayQuery<{flags}U, RAYQUERY_FLAG_ALLOW_OPACITY_MICROMAPS>")
            }
            _ => text!("RayQuery<{flags}U>"),
        }
    }
    /// Says what the flags of a new ray need besides the ray itself.
    pub fn ray_flags(&mut self, id: InstId) {
        let body = self.body();
        let flags = flags::of(self.m, body, id);
        match self.lang {
            Lang::Glsl if flags & flags::SKIPS != 0 => {
                self.extension("GL_EXT_ray_flags_primitive_culling");
                self.skips_primitives = true;
            }
            Lang::Hlsl if flags & flags::MICROMAPS != 0 => {
                let Type::Ptr { to, .. } = self.val_type(body, body.args(id)[0]) else {
                    return;
                };
                // Direct3D wants to know it from the type of the query, not only when the ray starts.
                if let Type::RayQuery { flags } = self.m.ty(to)
                    && flags & flags::MICROMAPS == 0
                {
                    let what = "RAY_FLAG_FORCE_OMM_2_STATE for a query whose type does not have it in HLSL";
                    self.diags.push(Diag::unsupported(
                        self.span,
                        what,
                        "write 'RayQuery<RAY_FLAG_FORCE_OMM_2_STATE>'",
                    ));
                }
            }
            _ => {}
        }
    }
    /// The type of an array of queries in MSL, where `array` cannot hold them, because it is a struct.
    pub fn query_array(&mut self, len: u32) -> Text {
        let name = self.helper("queries", |name| {
            text!("template<int N> using {name} = {METAL_QUERY}[N];\n")
        });
        text!("{name}<{len}>")
    }
    /// One step of a search, or a question to it.
    pub fn ray_query(&mut self, i: &Inst, args: &[Expr], result: Type) -> Expr {
        let texts: List<Text> = args.iter().map(|a| a.arg(self.lang)).collect();
        let e = match (i.op, self.lang) {
            (_, Lang::Wgsl) => None,
            (Op::RayQueryGet, _) => self.answer(
                RayValue::from_bits(i.data),
                i.data & COMMITTED != 0,
                args,
                result,
            ),
            (_, Lang::Glsl) => {
                self.need_rays("GL_EXT_ray_query");
                let name = match RayStep::from_bits(i.data) {
                    RayStep::Trace => "rayQueryInitializeEXT",
                    RayStep::Proceed => "rayQueryProceedEXT",
                    RayStep::Abort => "rayQueryTerminateEXT",
                    RayStep::CommitTriangle => "rayQueryConfirmIntersectionEXT",
                    RayStep::CommitBox => "rayQueryGenerateIntersectionEXT",
                };
                Some(Expr::call(name, &texts))
            }
            (_, Lang::Metal) => {
                let (name, texts) = match RayStep::from_bits(i.data) {
                    RayStep::Trace => {
                        let ray = [4, 6, 5, 7].map(|k| texts[k].clone());
                        let ray = Expr::call("raytracing::ray", &ray).text;
                        let flags = self.metal_flags(&texts[2]);
                        (
                            "reset",
                            List::from([ray, texts[1].clone(), texts[3].clone(), flags]),
                        )
                    }
                    RayStep::Proceed => ("next", List::new()),
                    RayStep::Abort => ("abort", List::new()),
                    RayStep::CommitTriangle => ("commit_triangle_intersection", List::new()),
                    RayStep::CommitBox => {
                        ("commit_bounding_box_intersection", List::from(&texts[1..]))
                    }
                };
                Some(args[0].method(self.lang, name, &texts))
            }
            (_, _) => {
                let (name, texts) = match RayStep::from_bits(i.data) {
                    RayStep::Trace => {
                        let ray = self.namer.temp();
                        let parts = [4, 5, 6, 7].map(|k| texts[k].clone());
                        let [origin, min, direction, max] = parts;
                        self.put(text!(
                            "RayDesc {ray} = {{ {origin}, {min}, {direction}, {max} }};"
                        ));
                        let all = [texts[1].clone(), texts[2].clone(), texts[3].clone(), ray];
                        ("TraceRayInline", List::from(all))
                    }
                    RayStep::Proceed => ("Proceed", List::new()),
                    RayStep::Abort => ("Abort", List::new()),
                    RayStep::CommitTriangle => ("CommitNonOpaqueTriangleHit", List::new()),
                    RayStep::CommitBox => ("CommitProceduralPrimitiveHit", List::from(&texts[1..])),
                };
                Some(args[0].method(self.lang, name, &texts))
            }
        };
        e.unwrap_or_else(|| {
            self.lacks_operation(i.op.name());
            Expr::atom("0")
        })
    }
    fn answer(&mut self, v: RayValue, committed: bool, args: &[Expr], t: Type) -> Option<Expr> {
        let (hlsl, glsl, metal) = names(v);
        let query = &args[0];
        match self.lang {
            Lang::Glsl => Some(self.answer_glsl(v, glsl, committed, query.arg(self.lang), t)),
            Lang::Hlsl if hlsl[0].is_empty() => {
                self.absent(
                    text!("value '{}' of a ray query", v.name()),
                    crate::instead::NOTHING,
                );
                Some(Expr::atom("0"))
            }
            Lang::Hlsl => Some(query.method(self.lang, hlsl[committed as usize], &[])),
            _ => {
                let hit = if committed { "committed" } else { "candidate" };
                let name = match v {
                    RayValue::Distance if committed => "get_committed_distance",
                    RayValue::Distance => "get_candidate_triangle_distance",
                    _ => metal,
                };
                if name.is_empty() {
                    return None;
                }
                let e = query.method(self.lang, &name.replace('@', hit), &[]);
                Some(match v {
                    RayValue::HitType => {
                        let number = Expr::call("uint", &[e.text]);
                        match committed {
                            true => number,
                            // The first of the numbers is for no hit, which a candidate always is.
                            false => {
                                let one = Expr::atom("1U");
                                Expr::infix(self.lang, "-", Prec::Additive, &number, &one)
                            }
                        }
                    }
                    RayValue::Flags => self.flags_of_metal(&e.text),
                    _ => e,
                })
            }
        }
    }
    fn answer_glsl(
        &mut self,
        v: RayValue,
        name: &str,
        committed: bool,
        query: Text,
        t: Type,
    ) -> Expr {
        use RayValue::*;
        self.need_rays("GL_EXT_ray_query");
        let vendor = vendor_extension(v);
        if let Some(extension) = vendor {
            self.extension(extension);
        }
        let word = match v {
            IsSphere | IsSwept => "Is",
            _ => "Get",
        };
        let ending = if vendor.is_some() { "NV" } else { "EXT" };
        let name = text!("rayQuery{word}{name}{ending}");
        let mut all = List::from([query]);
        if !v.is_of_ray() && v != NonOpaqueBox {
            all.push(text!("{committed}"));
        }
        match v {
            // The functions fill an array.
            TrianglePositions | SweptPositions | SweptRadii => {
                if v == TrianglePositions {
                    self.extension("GL_EXT_ray_tracing_position_fetch");
                }
                let (elem, len) = match v {
                    TrianglePositions => ("vec3", 3),
                    SweptPositions => ("vec3", 2),
                    _ => ("float", 2),
                };
                let list = self.namer.temp();
                self.put(text!("{elem} {list}[{len}];"));
                all.push(list.clone());
                let call = Expr::call(&name, &all).text;
                self.put(text!("{call};"));
                Expr::atom(list)
            }
            NonOpaqueBox => Expr::new(text!("!{}", Expr::call(&name, &all).text), Prec::Prefix),
            // Some of these numbers have a sign there.
            _ if t.scalar() == Some(Scalar::U32) => {
                Expr::call("uint", &[Expr::call(&name, &all).text])
            }
            _ => Expr::call(&name, &all),
        }
    }
    /// The word before a variable of GLSL with a value that shaders exchange. `None` for other memory.
    pub fn exchanged(&mut self, g: GlobalId) -> Option<Text> {
        let global = &self.m.globals[g];
        let word = match global.space {
            Space::Payload => {
                self.extension("GL_EXT_mesh_shader");
                return Some("taskPayloadSharedEXT ".into());
            }
            Space::RayPayload => "rayPayloadEXT",
            Space::RayPayloadIn => "rayPayloadInEXT",
            Space::CallableData => "callableDataEXT",
            Space::CallableDataIn => "callableDataInEXT",
            Space::HitAttribute => "hitAttributeEXT",
            Space::HitObjectAttribute => self.hit_attribute_word(),
            _ => return None,
        };
        self.need_rays("GL_EXT_ray_tracing");
        Some(match location(self.m, g) {
            Some(n) => {
                self.check_number(Numbered::Location, n, global.span);
                text!("layout(location = {n}) {word}\n")
            }
            None => text!("{word}\n"),
        })
    }
    /// The number that the operand of an instruction has as a variable of what shaders exchange.
    pub fn payload_name(&mut self, i: &Inst, at: usize) -> Text {
        let body = self.body();
        let v = body.args[i.args.at(at)];
        let global = v.as_const().and_then(|c| match self.m.consts.get(c) {
            Const::Global(g) => Some(*g),
            _ => None,
        });
        match global.and_then(|g| location(self.m, g)) {
            Some(n) => text!("{n}"),
            None => {
                self.unsupported("a payload that is not in a variable of its own in GLSL");
                "0".into()
            }
        }
    }
    /// An instruction that runs another shader, or says something about the hit for which this one runs.
    pub fn ray_stage(&mut self, i: &Inst, args: &[Expr], result: Type) -> Expr {
        let glsl = match self.lang {
            Lang::Glsl => true,
            Lang::Hlsl => false,
            _ => {
                self.lacks_operation(i.op.name());
                return Expr::atom("0");
            }
        };
        if glsl {
            self.need_rays("GL_EXT_ray_tracing");
        }
        let mut texts: List<Text> = args.iter().map(|a| a.arg(self.lang)).collect();
        match i.op {
            Op::TraceRay if glsl => {
                texts[10] = self.payload_name(i, 10);
                let name = match texts.len() {
                    12 => {
                        // Here the time comes before the payload.
                        texts.swap(10, 11);
                        self.extension("GL_NV_ray_tracing_motion_blur");
                        "traceRayMotionNV"
                    }
                    _ => "traceRayEXT",
                };
                Expr::call(name, &texts)
            }
            Op::TraceRay => {
                if texts.len() > 11 {
                    self.absent("rays with a time", "leave the time out for HLSL");
                }
                let ray = self.namer.temp();
                let [origin, min, direction, max] = [6, 7, 8, 9].map(|k| texts[k].clone());
                self.put(text!(
                    "RayDesc {ray} = {{ {origin}, {min}, {direction}, {max} }};"
                ));
                let payload = texts[10].clone();
                texts.truncate(6);
                texts.extend([ray, payload]);
                Expr::call("TraceRay", &texts)
            }
            Op::CallShader if glsl => {
                texts[1] = self.payload_name(i, 1);
                Expr::call("executeCallableEXT", &texts)
            }
            Op::CallShader => Expr::call("CallShader", &texts),
            Op::ReportHit if glsl => Expr::call("reportIntersectionEXT", &texts),
            Op::ReportHit => {
                texts[2] = self.attributes_hlsl(i, 2, &texts[2]);
                Expr::call("ReportHit", &texts)
            }
            Op::EndHit => {
                let names = match HitEnd::from_bits(i.data) {
                    HitEnd::Ignore => ["IgnoreHit()", "ignoreIntersectionEXT"],
                    HitEnd::Accept => ["AcceptHitAndEndSearch()", "terminateRayEXT"],
                };
                Expr::atom(names[glsl as usize])
            }
            _ => self.ray_value(RayValue::from_bits(i.data), glsl, result),
        }
    }
    fn ray_value(&mut self, v: RayValue, glsl: bool, t: Type) -> Expr {
        let name = stage_names(v)[glsl as usize];
        if name.is_empty() {
            match glsl {
                true => self.unsupported("this value outside of a query in GLSL"),
                false => self.absent(
                    text!("value '{}' of a ray in a shader", v.name()),
                    crate::instead::NOTHING,
                ),
            }
            return Expr::atom("0");
        }
        if !glsl {
            return Expr::call(name, &[]);
        }
        let more = match v {
            RayValue::Time => Some("GL_NV_ray_tracing_motion_blur"),
            RayValue::TrianglePositions => Some("GL_EXT_ray_tracing_position_fetch"),
            v => vendor_extension(v),
        };
        if let Some(extension) = more {
            self.extension(extension);
        }
        use RayValue::*;
        match v {
            // These have a sign there.
            InstanceIndex | InstanceId | PrimitiveIndex | GeometryIndex | ClusterId
                if t.scalar() == Some(Scalar::U32) =>
            {
                Expr::call("uint", &[name.into()])
            }
            _ => Expr::atom(name),
        }
    }
    /// The parameters of MSL for the flags of a ray.
    fn metal_flags(&mut self, flags: &str) -> Text {
        let name = self.helper("rayParameters", |name| {
            let mut t = text!(
                "raytracing::intersection_params {name}(uint flags)\n{{\n    raytracing::intersection_params p;\n"
            );
            for (flag, set, _, value) in METAL_FLAGS {
                let value = match *value {
                    "" => "true".into(),
                    value => text!("raytracing::{value}"),
                };
                t.push_str(&text!("    if((flags & {flag}U) != 0U)\n        p.{set}({value});\n"));
            }
            t.push_str("    return p;\n}\n");
            t
        });
        Expr::call(&name, &[flags.into()]).text
    }
    /// The other way round.
    fn flags_of_metal(&mut self, params: &str) -> Expr {
        let name = self.helper("rayFlags", |name| {
            let mut t =
                text!("uint {name}(raytracing::intersection_params p)\n{{\n    uint flags = 0U;\n");
            for (flag, _, get, value) in METAL_FLAGS {
                let is = match *value {
                    "" => Text::new(),
                    value => text!(" == raytracing::{value}"),
                };
                t.push_str(&text!("    if(p.{get}(){is})\n        flags |= {flag}U;\n"));
            }
            t.push_str("    return flags;\n}\n");
            t
        });
        Expr::call(&name, &[params.into()])
    }
}
