//! Stages that receive or make whole primitives: tessellation, geometry shaders and meshes.

use super::entry::Output;
use super::expr::Expr;
use super::memory::Stored;
use super::*;

const ELSEWHERE: Code = Code::own(600);

/// The extension of GLSL with the shading rate, both of a pixel and of a primitive.
pub const SHADING_RATE: &str = "GL_EXT_fragment_shading_rate";

/// The values that GLSL keeps in blocks, one block for each vertex or primitive.
fn member(s: System) -> Option<(&'static str, Scalar)> {
    Some(match s {
        System::Position => ("gl_Position", Scalar::F32),
        System::PointSize => ("gl_PointSize", Scalar::F32),
        System::ClipDistance => ("gl_ClipDistance", Scalar::F32),
        System::CullDistance => ("gl_CullDistance", Scalar::F32),
        System::PrimitiveId => ("gl_PrimitiveID", Scalar::I32),
        System::RenderTargetArrayIndex => ("gl_Layer", Scalar::I32),
        System::ViewportArrayIndex => ("gl_ViewportIndex", Scalar::I32),
        System::ShadingRate => ("gl_PrimitiveShadingRateEXT", Scalar::I32),
        System::CullPrimitive => ("gl_CullPrimitiveEXT", Scalar::Bool),
        _ => return None,
    })
}

/// The built-in values that exist once for each vertex or primitive. In GLSL they are members of an array of blocks.
pub struct Vertices {
    head: &'static str,
    name: &'static str,
    /// How many there are, where the language does not know it.
    len: Option<u32>,
    members: List<Text>,
    /// Whether the block has to be in the text. Otherwise the language has declared it already.
    is_own: bool,
}

fn built_in_type(s: System, native: Scalar) -> &'static str {
    match (s, native) {
        (System::Position, _) => "vec4",
        (_, Scalar::F32) => "float",
        (_, Scalar::Bool) => "bool",
        _ => "int",
    }
}

impl Emitter<'_> {
    // Attributes.

    /// What an entry point of HLSL says about itself. `fold` is the name of the function for patches.
    pub fn setup_hlsl(&mut self, e: &EntryPoint, fold: Option<Text>) -> Text {
        let s = &e.setup;
        let mut lines: List<Text> = List::new();
        if !matches!(e.stage, Stage::Vertex | Stage::Fragment) {
            let launch = s.node.map(|n| n.launch.name());
            let launch = launch.map(|l| text!("][NodeLaunch(\"{l}\")"));
            let launch = launch.unwrap_or_default();
            lines.push(text!("shader(\"{}\"){launch}", e.stage.name()));
        }
        let is_alone = match s.node {
            Some(node) => {
                self.node_attributes(&node, &mut lines);
                node.launch == Launch::Thread
            }
            None => false,
        };
        if e.stage.has_groups() && !is_alone {
            let [x, y, z] = e.threads.map(|t| t.known().unwrap_or(1));
            if matches!(e.stage, Stage::Compute | Stage::Node) {
                lines.extend(match s.lanes {
                    Lanes::Any => None,
                    Lanes::Exactly(n) => Some(text!("WaveSize({n})")),
                    Lanes::Within(a, b, None) => Some(text!("WaveSize({a}, {b})")),
                    Lanes::Within(a, b, Some(best)) => Some(text!("WaveSize({a}, {b}, {best})")),
                });
            }
            lines.push(text!("numthreads({x}, {y}, {z})"));
        }
        if let Some(d) = s.domain {
            lines.push(text!("domain(\"{}\")", d.name()));
        }
        if e.stage == Stage::Geometry {
            lines.push(text!("maxvertexcount({})", s.vertices));
            if s.instances > 1 {
                lines.push(text!("instance({})", s.instances));
            }
        }
        if e.stage == Stage::Hull {
            if let Some(p) = s.partitioning {
                lines.push(text!("partitioning(\"{}\")", p.name()));
            }
            lines.push(text!("outputcontrolpoints({})", s.vertices));
            if let Some(x) = s.max_factor {
                lines.push(text!("maxtessfactor({x:?})"));
            }
            lines.extend(fold.map(|f| text!("patchconstantfunc(\"{f}\")")));
        }
        if let Some(p) = s
            .gives
            .filter(|_| matches!(e.stage, Stage::Hull | Stage::Mesh))
        {
            lines.push(text!("outputtopology(\"{}\")", p.name()));
        }
        lines.extend(
            s.node
                .and_then(|n| n.max_records)
                .map(|n| text!("MaxRecords({n})")),
        );
        let mut t = Text::new();
        for l in lines {
            t.push_str(&text!("[{l}]\n"));
        }
        t
    }
    /// How the threads of an entry point of GLSL work with those around them.
    pub fn modes_glsl(&mut self, s: &Setup) -> Text {
        let mut t = Text::new();
        let mut say = |line: &str, extensions: &[&'static str]| {
            t.push_str(line);
            t.push('\n');
            for e in extensions {
                self.extension(e);
            }
        };
        const QUADS: &[&str] = &["GL_KHR_shader_subgroup_vote", "GL_EXT_shader_quad_control"];
        const SLOPES: &[&str] = &["GL_NV_compute_shader_derivatives"];
        if s.post_depth {
            say(
                "layout(post_depth_coverage) in;",
                &["GL_ARB_post_depth_coverage"],
            );
        }
        if s.quad_slopes {
            say("layout(quad_derivatives) in;", QUADS);
        }
        if s.full_quads {
            say("layout(full_quads) in;", QUADS);
        }
        match s.fours.named() {
            Some(Fours::Rows) => say("layout(derivative_group_linearNV) in;", SLOPES),
            Some(Fours::Quads) => say("layout(derivative_group_quadsNV) in;", SLOPES),
            None => {}
        }
        // An attribute belongs to the function behind it, so it comes last.
        if s.reconverges {
            say(
                "[[maximally_reconverges]]",
                &["GL_EXT_maximal_reconvergence"],
            );
        }
        t
    }
    /// The same for GLSL, which wants it before the first use of the arrays that it gives a length.
    pub fn setup_glsl(&mut self, id: EntryId, e: &EntryPoint) -> Text {
        self.span = self.m.funcs[e.func].span;
        let s = &e.setup;
        let mut lines: List<Text> = List::new();
        let gives = |line: &str| match s.gives {
            Some(Primitive::Point) => "points".into(),
            Some(Primitive::Line) => line.into(),
            _ if e.stage == Stage::Geometry => Text::from("triangle_strip"),
            _ => "triangles".into(),
        };
        match e.stage {
            Stage::Geometry => {
                lines.extend(s.takes.map(|p| {
                    let name = match p {
                        Primitive::Point => "points",
                        Primitive::Line => "lines",
                        Primitive::LineAdj => "lines_adjacency",
                        Primitive::TriangleAdj => "triangles_adjacency",
                        _ => "triangles",
                    };
                    text!("layout({name}) in;")
                }));
                if s.instances > 1 {
                    lines.push(text!("layout(invocations = {}) in;", s.instances));
                }
                let gives = gives("line_strip");
                lines.push(text!("layout(max_vertices = {}) out;", s.vertices));
                lines.push(text!("layout({gives}) out;"));
            }
            Stage::Hull => {
                lines.push(text!("layout(vertices = {}) out;", s.vertices));
                self.check_tessellation(s);
            }
            Stage::Domain => {
                let mut words: List<&str> = List::new();
                words.push(match s.domain {
                    Some(Domain::Quad) => "quads",
                    Some(Domain::Isoline) => "isolines",
                    _ => "triangles",
                });
                words.extend(s.partitioning.map(|p| match p {
                    Partitioning::FractionalEven => "fractional_even_spacing",
                    Partitioning::FractionalOdd => "fractional_odd_spacing",
                    Partitioning::Integer | Partitioning::Pow2 => "equal_spacing",
                }));
                match s.gives {
                    Some(Primitive::Point) => words.push("point_mode"),
                    Some(Primitive::TriangleCcw) => words.push("ccw"),
                    Some(Primitive::TriangleCw) => words.push("cw"),
                    _ => {}
                }
                lines.push(text!(
                    "{} in;",
                    Expr::call(
                        "layout",
                        &words.iter().map(|w| Text::from(*w)).collect::<List<_>>()
                    )
                    .text
                ));
            }
            Stage::Mesh => {
                self.extension("GL_EXT_mesh_shader");
                let gives = gives("lines");
                lines.push(text!("layout(max_vertices = {}) out;", s.vertices));
                lines.push(text!("layout(max_primitives = {}) out;", s.primitives));
                lines.push(text!("layout({gives}) out;"));
            }
            Stage::Amplification => self.extension("GL_EXT_mesh_shader"),
            s if s.is_of_rays() => {
                self.need_rays("GL_EXT_ray_tracing");
                let m = self.m;
                // The shader that sends them expects them, also when nobody reads them here.
                let is_mine = |g: &Global| g.space.is_received() && g.entry == Some(id);
                for (g, _) in m.globals.iter().filter(|(_, g)| is_mine(g)) {
                    self.global(g);
                }
            }
            _ => {}
        }
        let mut t = Text::new();
        for l in &lines {
            t.push_str(&text!("{l}\n"));
        }
        if !lines.is_empty() {
            t.push('\n');
        }
        t
    }
    /// GLSL lets only the domain shader say how a patch is divided.
    fn check_tessellation(&mut self, s: &Setup) {
        let spacing = s
            .partitioning
            .is_some_and(|p| !matches!(p, Partitioning::Integer | Partitioning::Pow2));
        let order = s
            .gives
            .is_some_and(|p| matches!(p, Primitive::TriangleCw | Primitive::Point));
        if !spacing && !order {
            return;
        }
        let what = if spacing {
            "partitioning"
        } else {
            "outputtopology"
        };
        self.diags.push(
            Diag::new(
                Severity::Warning,
                ELSEWHERE,
                self.span,
                text!("GLSL takes '{what}' only from the domain shader"),
            )
            .here("this shader cannot pass it on")
            .help(text!("put the same '[{what}(\"…\")]' on the domain shader")),
        );
    }

    // What goes in and out.

    /// A parameter of HLSL for vertices, primitives or the payload of a mesh.
    pub fn primitive_param(
        &mut self,
        stage: Stage,
        p: &Param,
        ty: TypeId,
        name: &str,
    ) -> Option<Text> {
        let t = self.m.ty(ty);
        let semantic = |e: &mut Self| p.io.as_ref().map(|io| e.semantic(io)).unwrap_or_default();
        let setup = self.frame.setup;
        match t {
            Type::Outlet { of, kind } if kind.is_stream() => {
                let of = self.type_name(of);
                let word = match kind {
                    Outlet::Points => "Point",
                    Outlet::Lines => "Line",
                    _ => "Triangle",
                };
                Some(text!("inout {word}Stream<{of}> {name}"))
            }
            Type::Outlet { of, kind } => {
                let semantic = match kind {
                    // Their word says enough.
                    Outlet::Indices => Text::new(),
                    _ => semantic(self),
                };
                let d = self.declare(of, name, Stored::default());
                Some(text!("out {} {d}{semantic}", kind.name()))
            }
            _ if p
                .io
                .is_some_and(|io| io.system == Some(System::MeshPayload)) =>
            {
                let d = self.declare(ty, name, Stored::default());
                Some(text!("in payload {d}"))
            }
            Type::Array { .. } if stage == Stage::Geometry => {
                let semantic = semantic(self);
                let takes = setup.takes.map_or("triangle", Primitive::name);
                let order = self.order_of(ty);
                let d = self.declare(ty, name, Stored::default());
                Some(text!("{takes} {order}{d}{semantic}"))
            }
            Type::Array { elem, len, .. } if let Some(patch) = p.patch => {
                let semantic = semantic(self);
                let elem = self.type_name(elem);
                let word = match patch {
                    Patch::Received => "InputPatch",
                    Patch::Made => "OutputPatch",
                };
                Some(text!("{word}<{elem}, {len}> {name}{semantic}"))
            }
            _ => None,
        }
    }
    /// Writes the function of a hull shader that runs once for a patch. Gives its name.
    pub fn patch_function(&mut self, f: FuncId, setup: &Setup) -> Text {
        let m = self.m;
        let func = &m.funcs[f];
        self.begin(f);
        (self.frame.setup, self.frame.folds) = (*setup, true);
        let name = self.namer.fresh(self.names.get(func.name));
        self.functions.insert(f, name.clone());
        self.indent = 1;
        let mut params: List<Text> = List::new();
        self.inputs(f, Stage::Hull, &mut params);
        self.hidden_inputs(f, Stage::Hull, &mut params);
        let result = self.type_name(func.result);
        let semantic = func.result_io.as_ref().map(|io| self.semantic(io));
        let order = self.order_of(func.result);
        let list = Expr::call(&name, &params).text;
        self.statements(f);
        self.end(text!(
            "{order}{result} {list}{}\n{{",
            semantic.unwrap_or_default()
        ));
        name
    }

    /// Finds the structs that Metal gets as vertices and primitives of a mesh.
    pub fn find_meshes(&mut self, entries: &[EntryId]) {
        let m = self.m;
        for &e in entries.iter().filter(|_| self.lang == Lang::Metal) {
            let body = &m.funcs[m.entries[e].func].body;
            for v in body.params().iter() {
                if let Type::Outlet { of, .. } = m.ty(body.values[v])
                    && let Type::Array { elem, .. } = m.ty(of)
                    && let Type::Struct(s) = m.ty(elem)
                    && !self.has_c_array(s)
                {
                    self.returned.insert(s, Stage::Mesh);
                }
            }
        }
    }
    /// The parameters of Metal around a mesh. One object receives all of its parts.
    pub fn mesh_metal(&mut self, func: &Func<Target>, stage: Stage, params: &mut List<Text>) {
        if self.lang != Lang::Metal || !matches!(stage, Stage::Mesh | Stage::Amplification) {
            return;
        }
        let mut parts = [Outlet::Vertices, Outlet::Primitives].map(|_| Text::from("void"));
        // No name of the source begins like this, because the writer gives all of them a number.
        let object = Text::from(match stage {
            Stage::Mesh => "_slang_mesh",
            _ => "_slang_mgp",
        });
        for (p, v) in func.params.iter().zip(func.body.params().iter()) {
            match self.m.ty(func.body.values[v]) {
                Type::Outlet { of, kind } => {
                    if let Type::Array { elem, .. } = self.m.ty(of)
                        && kind != Outlet::Indices
                    {
                        parts[(kind == Outlet::Primitives) as usize] = match self.m.ty(elem) {
                            // Only vertices have distances, which are the only arrays between stages here.
                            Type::Struct(s) if self.has_c_array(s) => {
                                let fields = self.output_fields(s);
                                let (name, output) =
                                    self.output_struct("vertexOutput", stage, &fields);
                                self.frame.vertex = output;
                                name
                            }
                            _ => self.type_name(elem),
                        };
                    }
                    self.frame.values.insert(v, Expr::atom(object.clone()));
                }
                Type::Ptr {
                    to,
                    space: Space::Payload,
                } => {
                    let (word, name) = match stage {
                        Stage::Mesh => ("const ", self.namer.fresh(self.names.get(p.name))),
                        _ => ("", "_slang_mesh_payload".into()),
                    };
                    let ty = self.type_name(to);
                    params.push(text!("{word}{ty} object_data* {name} [[payload]]"));
                    let place = Expr::deref(&Expr::atom(name));
                    self.frame.values.insert(v, place);
                }
                _ => {}
            }
        }
        if stage == Stage::Amplification {
            params.push(text!("mesh_grid_properties  {object}"));
            self.frame.mesh = object;
            return;
        }
        let s = self.frame.setup;
        let [vertex, primitive] = parts;
        if &*vertex == "void" {
            self.unsupported("a mesh shader without vertices in Metal");
        }
        let topology = match s.gives {
            Some(Primitive::Point) => "point",
            Some(Primitive::Line) => "line",
            _ => "triangle",
        };
        params.push(text!(
            "metal::mesh<{vertex}, {primitive}, {}U, {}U, metal::topology::{topology}> {object}",
            s.vertices,
            s.primitives
        ));
        self.frame.mesh = object;
    }

    /// Whether a parameter is one of those that [`Emitter::mesh_metal`] writes.
    pub fn is_mesh_part(&self, ty: TypeId) -> bool {
        self.lang == Lang::Metal
            && matches!(
                self.m.ty(ty),
                Type::Outlet { .. }
                    | Type::Ptr {
                        space: Space::Payload,
                        ..
                    }
            )
    }

    /// The place of a built-in value that exists once for each vertex or primitive.
    pub fn vertices_glsl(&mut self, global: &Global, io: &Io) -> Option<Expr> {
        let s = io.system?;
        let is_input = global.kind == GlobalKind::Input;
        let (head, block) = match (self.stage?, is_input) {
            (Stage::Geometry | Stage::Hull | Stage::Domain, true) => ("in gl_PerVertex", "gl_in"),
            (Stage::Hull, false) => ("out gl_PerVertex", "gl_out"),
            (Stage::Mesh, false) if io.interp.per_primitive => (
                "perprimitiveEXT out gl_MeshPerPrimitiveEXT",
                "gl_MeshPrimitivesEXT",
            ),
            (Stage::Mesh, false) => ("out gl_MeshPerVertexEXT", "gl_MeshVerticesEXT"),
            _ => return None,
        };
        let Type::Array { elem, len, .. } = self.m.ty(global.ty) else {
            return None;
        };
        let t = self.m.ty(elem);
        if s == System::PrimitiveIndices {
            let name = match t.width() {
                Some(1) => "gl_PrimitivePointIndicesEXT",
                Some(2) => "gl_PrimitiveLineIndicesEXT",
                _ => "gl_PrimitiveTriangleIndicesEXT",
            };
            return Some(Expr::atom(name));
        }
        if matches!(s, System::TessFactor | System::InsideTessFactor) {
            return None;
        }
        let Some((name, native)) = member(s) else {
            self.lacks_system(s);
            return Some(Expr::atom("0"));
        };
        if s == System::ShadingRate {
            self.extension(SHADING_RATE);
        }
        let mut how = Stored {
            native: Some(native),
            each: Some(name),
            ..Stored::default()
        };
        let mut line = text!("{} {name}", built_in_type(s, native));
        let is_mesh = self.stage == Some(Stage::Mesh);
        let is_distance = matches!(s, System::ClipDistance | System::CullDistance);
        if is_distance {
            how.native = None;
            let n = self.length_of(elem);
            line.push_str(&text!("[{n}]"));
        }
        let k = self.vertices.iter().position(|b| b.name == block);
        let k = k.unwrap_or_else(|| {
            self.vertices.push(Vertices {
                head,
                name: block,
                len: is_mesh.then_some(len),
                members: List::new(),
                is_own: false,
            });
            self.vertices.len() - 1
        });
        let own = &mut self.vertices[k];
        // Without its own block a mesh shader keeps room for all built-in values that exist, and arrays have no length.
        own.is_own |= is_mesh || is_distance;
        if !own.members.contains(&line) {
            own.members.push(line);
        }
        Some(Expr::atom(block).stored(how))
    }
    /// The blocks with built-in values, which hold no more than the shader uses.
    pub fn vertex_blocks(&self) -> Text {
        let mut t = Text::new();
        for b in self.vertices.iter().filter(|b| b.is_own) {
            t.push_str(&text!("{}\n{{\n", b.head));
            for m in &b.members {
                t.push_str(&text!("    {m};\n"));
            }
            let n = b.len.map_or(Text::new(), |n| text!("{n}"));
            t.push_str(&text!("}} {}[{n}];\n\n", b.name));
        }
        t
    }

    // Statements.

    /// Gives a vertex or a primitive, or says how many there are.
    pub fn primitive_statement(&mut self, i: InstId) {
        let body = self.body();
        let inst = &body.insts[i];
        let args: List<Expr> = body.args(i).iter().map(|&a| self.val(a)).collect();
        let texts: List<Text> = args.iter().map(|a| a.arg(self.lang)).collect();
        let line = match (inst.op, self.lang) {
            (Op::EmitVertex, Lang::Hlsl) => text!("{}.Append({});", args[0].text, texts[1]),
            (Op::EmitVertex, _) => "EmitVertex();".into(),
            (Op::EndStrip, Lang::Hlsl) => text!("{}.RestartStrip();", args[0].text),
            (Op::EndStrip, _) => "EndPrimitive();".into(),
            (Op::MeshCounts, Lang::Metal) => {
                text!("{}.set_primitive_count({});", self.frame.mesh, texts[1])
            }
            (Op::MeshCounts, Lang::Glsl) => {
                self.extension("GL_EXT_mesh_shader");
                text!("{};", Expr::call("SetMeshOutputsEXT", &texts).text)
            }
            (Op::MeshCounts, _) => text!("{};", Expr::call("SetMeshOutputCounts", &texts).text),
            (Op::DispatchMesh, Lang::Metal) => text!(
                "{}.set_threadgroups_per_grid({});",
                self.frame.mesh,
                Expr::call("uint3", &texts[..3]).text
            ),
            (Op::DispatchMesh, Lang::Glsl) => {
                self.extension("GL_EXT_mesh_shader");
                text!("{};", Expr::call("EmitMeshTasksEXT", &texts[..3]).text)
            }
            (Op::DispatchMesh, _) => text!("{};", Expr::call("DispatchMesh", &texts).text),
            (Op::OutletSet, Lang::Metal) => return self.set_metal(i, &args),
            _ => {
                self.lacks_operation(inst.op.name());
                return;
            }
        };
        self.put(line);
    }
    /// Metal has a function for each kind of part, and takes the numbers of vertices one by one.
    fn set_metal(&mut self, i: InstId, args: &[Expr]) {
        let body = self.body();
        let [object, index, value] = args else { return };
        let Type::Outlet { kind, .. } = self.val_type(body, body.args(i)[0]) else {
            return;
        };
        if kind != Outlet::Indices {
            let word = match kind {
                Outlet::Primitives => "primitive",
                _ => "vertex",
            };
            let value = match (kind, self.frame.vertex.clone()) {
                (Outlet::Vertices, Output::Struct { name, types }) => {
                    let from = self.val_type(body, body.args(i)[2]);
                    self.make_output(value.clone(), from, &name, &types)
                }
                _ => value.arg(self.lang),
            };
            let list = [index.arg(self.lang), value];
            let call = Expr::call(&text!("set_{word}"), &list).text;
            self.put(text!("{}.{call};", object.text));
            return;
        }
        let from = body.args(i)[2];
        let n = self.val_type(body, from).width().unwrap_or(1);
        // Each text stands there once for each number.
        let [index, value] = [(index, body.args(i)[1]), (value, from)].map(|(e, v)| {
            if n == 1 || e.text.len() <= 24 {
                return e.clone();
            }
            let name = self.namer.temp();
            let t = self.val_type(body, v);
            let ty = self.shape_name(t);
            self.put(text!("{ty} {name} = {};", e.text));
            Expr::atom(name)
        });
        for k in 0..n {
            let at = text!("{}*{n}+{k}", index.primary());
            let v = match n {
                1 => value.arg(self.lang),
                _ => text!("{}[{k}]", value.primary()),
            };
            self.put(text!("{}.set_index({at},{v});", object.text));
        }
    }
}
