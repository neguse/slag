//! Functions, entry points, and what goes in and out of them.
//!
//! The languages place inputs and outputs differently:
//!
//! | | Inputs and outputs |
//! |---|---|
//! | HLSL | Parameters and the result, with semantics on them or on the fields of their structs |
//! | MSL, WGSL | One struct with everything that comes from the previous stage, parameters for what the hardware gives, and one struct as the result |
//! | GLSL | Global variables, those of the hardware with fixed names |

use super::body::Frame;
use super::expr::{Expr, Prec};
use super::globals::Hidden;
use super::memory::{Abi, Stored};
use super::names;
use super::setup::SHADING_RATE;
use super::{Emitter, Kind};
use slag_base::{Code, Diag, List, Severity, Text, text};
use slag_ir::*;

const MORE_PARAMETERS: Code = Code::own(602);

/// How many images a fragment shader of Metal can write to.
const ATTACHMENTS: u32 = 8;

/// How `return` writes the result of the function.
#[derive(Clone, Default)]
pub enum Output {
    /// The value as it is.
    #[default]
    Plain,
    /// A struct that is made of the value, or of its fields.
    Struct {
        name: Text,
        /// The type that each field has there.
        types: List<Type>,
    },
}

/// The names of the values that the hardware defines, for inputs, and the types that the languages give them.
struct Builtin {
    metal: &'static str,
    wgsl: &'static str,
    ty: Type,
}

const fn uint(n: u8) -> Type {
    if n == 1 {
        Type::Scalar(Scalar::U32)
    } else {
        Type::Vector(Scalar::U32, n)
    }
}
const FLOAT: Type = Type::Scalar(Scalar::F32);
const FLOAT4: Type = Type::Vector(Scalar::F32, 4);

/// Input of a stage. An empty name means that the language does not have it.
fn input(s: System) -> Option<Builtin> {
    let (metal, wgsl, ty) = match s {
        System::Position => ("position", "position", FLOAT4),
        System::IsFrontFace => ("front_facing", "front_facing", Type::Scalar(Scalar::Bool)),
        System::SampleIndex => ("sample_id", "sample_index", uint(1)),
        System::Coverage => ("sample_mask", "sample_mask", uint(1)),
        System::PrimitiveId => ("primitive_id", "", uint(1)),
        System::RenderTargetArrayIndex => ("render_target_array_index", "", uint(1)),
        System::ViewportArrayIndex => ("viewport_array_index", "", uint(1)),
        System::Barycentrics => ("barycentric_coord", "", Type::Vector(Scalar::F32, 3)),
        System::PointCoord => ("point_coord", "", Type::Vector(Scalar::F32, 2)),
        System::ViewId => ("amplification_id", "", uint(1)),
        System::VertexId | System::VulkanVertexId => ("vertex_id", "vertex_index", uint(1)),
        System::InstanceId | System::VulkanInstanceId => ("instance_id", "instance_index", uint(1)),
        System::StartVertex => ("base_vertex", "", uint(1)),
        System::StartInstance => ("base_instance", "", uint(1)),
        System::DispatchThreadId => ("thread_position_in_grid", "global_invocation_id", uint(3)),
        System::GroupId => ("threadgroup_position_in_grid", "workgroup_id", uint(3)),
        System::GroupThreadId => (
            "thread_position_in_threadgroup",
            "local_invocation_id",
            uint(3),
        ),
        System::GroupIndex => (
            "thread_index_in_threadgroup",
            "local_invocation_index",
            uint(1),
        ),
        System::GroupCount => ("threadgroups_per_grid", "num_workgroups", uint(3)),
        System::WaveLaneCount => ("threads_per_simdgroup", "subgroup_size", uint(1)),
        System::WaveLaneIndex => (
            "thread_index_in_simdgroup",
            "subgroup_invocation_id",
            uint(1),
        ),
        System::QuadLaneIndex => ("thread_index_in_quadgroup", "", uint(1)),
        System::WaveIndex => ("simdgroup_index_in_threadgroup", "subgroup_id", uint(1)),
        System::WaveCount => ("simdgroups_per_threadgroup", "num_subgroups", uint(1)),
        _ => return None,
    };
    Some(Builtin { metal, wgsl, ty })
}

/// Output of a stage, in the same form.
fn output(s: System) -> Option<Builtin> {
    let (metal, wgsl, ty) = match s {
        System::Position => ("position", "position", FLOAT4),
        System::PointSize => ("point_size", "", FLOAT),
        System::ClipDistance => ("clip_distance", "clip_distances", FLOAT),
        System::RenderTargetArrayIndex => ("render_target_array_index", "", uint(1)),
        System::ViewportArrayIndex => ("viewport_array_index", "", uint(1)),
        System::Depth => ("depth(any)", "frag_depth", FLOAT),
        System::DepthGreaterEqual => ("depth(greater)", "frag_depth", FLOAT),
        System::DepthLessEqual => ("depth(less)", "frag_depth", FLOAT),
        System::Coverage => ("sample_mask", "sample_mask", uint(1)),
        System::StencilRef => ("stencil", "", uint(1)),
        System::PrimitiveId => ("primitive_id", "", uint(1)),
        System::CullPrimitive => ("primitive_culled", "", Type::Scalar(Scalar::Bool)),
        _ => return None,
    };
    Some(Builtin { metal, wgsl, ty })
}

/// The word of HLSL for the order in which the numbers of a matrix lie.
pub fn order_hlsl(major: Major) -> &'static str {
    match major {
        Major::Row => "row_major ",
        Major::Column => "column_major ",
    }
}

impl Emitter<'_> {
    // Functions.

    pub fn begin(&mut self, f: FuncId) {
        let plan = self.plan(f);
        self.frame = Frame {
            func: Some(f),
            plan,
            ..Frame::default()
        };
        self.out.clear();
        self.indent = 0;
        self.line = None;
        self.place = None;
        self.span = self.m.funcs[f].span;
    }
    pub fn end(&mut self, header: Text) {
        self.funcs.push_str(&header);
        self.funcs.push('\n');
        self.funcs.push_str(&self.out);
        self.funcs.push('\n');
    }
    pub fn statements(&mut self, f: FuncId) {
        self.region(self.m.funcs[f].body.root);
        self.close();
    }

    /// Whether the compiler behind the text can keep a function apart.
    ///
    /// Apple's one stops with an internal error when the result is a large struct with a vector of three or four 64-bit integers.
    /// The one for Direct3D refuses the whole shader when anything but numbers goes in or out.
    fn can_stay_apart(&self, f: FuncId) -> bool {
        let func = &self.m.funcs[f];
        if self.lang == Lang::Metal {
            let is_wide = |t: Type| matches!(t, Type::Vector(Scalar::I64 | Scalar::U64, 3..));
            let (types, structs) = (&self.m.types, &self.m.structs);
            return !self.has_parts(func.result) || !contains(types, structs, func.result, is_wide);
        }
        let is_plain = |mut t: TypeId| {
            if let Type::Ptr { to, .. } = self.m.ty(t) {
                t = to;
            }
            // DXC makes one list of a list of lists only where it lies in a variable.
            if let Type::Array { elem, .. } = self.m.ty(t) {
                t = elem;
            }
            matches!(self.m.ty(t), Type::Scalar(_) | Type::Void)
        };
        let params = func.body.params().iter().map(|v| func.body.values[v]);
        params.chain([func.result]).all(is_plain)
    }
    /// Whether a function gets a value by reference, although it only reads it.
    ///
    /// Apple's compiler stops with an internal error at some small structs with a vector of three in a struct inside, when it has to keep the function apart and puts them into registers.
    pub fn is_by_reference(&self, f: FuncId, ty: TypeId) -> bool {
        let is_apart = self.m.funcs[f].inline == Inline::Never;
        self.lang == Lang::Metal && is_apart && self.has_parts(ty)
    }
    fn has_parts(&self, ty: TypeId) -> bool {
        matches!(
            self.m.ty(ty),
            Type::Struct(_) | Type::Array { .. } | Type::LateArray { .. }
        )
    }
    /// Says what an exported function takes besides the parameters of the source.
    ///
    /// The language gives such things only to entry points, and callers have to pass them on.
    fn report_hidden(&mut self, own: &str, hidden: &[Hidden]) {
        let lang = self.lang.title();
        let mut more = Text::new();
        for h in hidden {
            let name = match *h {
                Hidden::System(s) => s.name(),
                Hidden::Block(k) => self
                    .names
                    .get(self.m.globals[self.blocks[k as usize].first].name),
                Hidden::Global(g) => self.names.get(self.m.globals[g].name),
            };
            if let Hidden::Global(g) = *h
                && self.m.globals[g].kind == GlobalKind::Static
            {
                let what = text!(
                    "{lang} has no variables outside of functions that an exported function could use"
                );
                let d = Diag::error(55204, self.span, what);
                self.diags.push(
                    d.here(text!("it uses '{name}'"))
                        .label(self.m.globals[g].span, "nobody keeps it between two calls")
                        .help(text!("make '{name}' a parameter with 'inout'")),
                );
                continue;
            }
            let comma = if more.is_empty() { "" } else { ", " };
            more.push_str(&text!("{comma}'{name}'"));
        }
        if more.is_empty() {
            return;
        }
        let what = text!(
            "in {lang}, the exported function '{own}' has more parameters than in the source"
        );
        self.diags.push(
            Diag::new(Severity::Warning, MORE_PARAMETERS, self.span, what)
                .here(text!("it also takes {more}"))
                .help(text!(
                    "pass these behind the others in this order, because {lang} gives them only to entry points"
                )),
        );
    }
    /// Writes a function that is not an entry point.
    pub fn function(&mut self, f: FuncId) {
        let m = self.m;
        let func = &m.funcs[f];
        self.begin(f);
        let is_exported = func.inline.is_exported();
        let own = self.names.get(func.name);
        let mut hidden = self.hidden.get(&f).cloned().unwrap_or_default();
        hidden.retain(|h| !matches!(h, Hidden::Global(g) if self.taken.contains(g)));
        if is_exported && !hidden.is_empty() {
            self.report_hidden(own, &hidden);
        }
        let name = match self.exported.functions.get(&f) {
            Some(name) => name.clone(),
            None => self.namer.fresh(own),
        };
        self.functions.insert(f, name.clone());
        let mut params: List<Text> = List::new();
        for (k, (p, v)) in func
            .params
            .iter()
            .zip(func.body.params().iter())
            .enumerate()
        {
            if let Some(g) = p.holds {
                let text = self.taken_param(g);
                params.push(text);
                continue;
            }
            let name = self.namer.fresh(self.names.get(p.name));
            let ty = func.body.values[v];
            let writes = self.lent.get(&(f, k as u32)).copied().unwrap_or(true);
            let (text, e) = if self.is_by_reference(f, ty) {
                let t = self.type_name(ty);
                (text!("const {t} thread& {name}"), Expr::atom(name.clone()))
            } else {
                self.parameter(p.mode, ty, &name, writes)
            };
            let order = match m.ty(ty) {
                // A matrix that is passed by value has no address, so nobody sees how it lies.
                Type::Ptr { to, .. } if is_exported && self.lang == Lang::Hlsl => self.order_of(to),
                _ => "",
            };
            params.push(text!("{order}{text}"));
            self.frame.values.insert(v, e);
        }
        for h in hidden {
            let (text, e) = self.hidden_param(h);
            params.push(text);
            self.frame.hidden.insert(h, e);
        }
        let mut result = match m.ty(func.result) {
            Type::Void => Text::new(),
            _ => self.type_name(func.result),
        };
        if self.lang == Lang::Hlsl && result.contains('[') {
            // A function cannot return an array, but it can return a named type that is one.
            let alias = self.namer.fresh("Array");
            let d = self.declare_text(&result, &alias);
            self.decls.push_str(&text!("typedef {d};\n\n"));
            result = alias;
        }
        let once = match (self.lang, func.inline) {
            // The word is only a wish, so a shader that no compiler accepts is not worth it.
            (Lang::Metal, Inline::Never) if self.can_stay_apart(f) => "__attribute__((noinline))\n",
            (Lang::Hlsl, Inline::Never) if self.can_stay_apart(f) => "[noinline]\n",
            // Libraries of older models have no word for it.
            (Lang::Hlsl, Inline::Exported(_)) if self.platform.allows((6, 3)) => "export\n",
            _ => "",
        };
        let list = Expr::call(&name, &params).text;
        let header = match (self.lang, result.is_empty()) {
            (Lang::Wgsl, true) => text!("fn {list}"),
            (Lang::Wgsl, false) => text!("fn {list} -> {result}"),
            (_, true) => text!("{once}void {list}"),
            (_, false) => text!("{once}{result} {list}"),
        };
        self.open();
        self.region(func.body.root);
        // Compilers of these languages want a result even from a function that never ends.
        let returns = super::plan::all_insts(&func.body)
            .iter()
            .any(|&i| func.body.insts[i].op == Op::Return);
        let wanted = matches!(self.lang, Lang::Glsl | Lang::Hlsl);
        if wanted && m.ty(func.result) != Type::Void && !returns {
            let zero = self.zero(func.result);
            self.put(text!("return {};", zero.text));
        }
        self.close();
        self.end(header);
    }
    /// The declaration of a parameter, and what stands for it in the function.
    /// `writes` tells whether the buffer that it points into can be written.
    fn parameter(&mut self, mode: Mode, ty: TypeId, name: &str, writes: bool) -> (Text, Expr) {
        let (to, space) = match self.m.ty(ty) {
            Type::Ptr { to, space } if space != Space::Device => (to, space),
            _ => {
                let d = self.declare(ty, name, Stored::default());
                let e = self.held(Expr::atom(name), ty);
                return (d, e);
            }
        };
        let place = Expr::atom(name);
        let how = match (self.lang, space) {
            (Lang::Metal, Space::Storage | Space::Uniform) => self.device_target(to),
            (Lang::Wgsl, Space::Storage | Space::Uniform) => Stored::new(Abi::Wgsl),
            _ => Stored::default(),
        };
        match self.lang {
            Lang::Metal => {
                let space = match space {
                    Space::Shared => "threadgroup",
                    Space::Storage => "device",
                    Space::Uniform => "constant",
                    _ => "thread",
                };
                let t = self.type_as(to, how);
                let e = Expr::deref(&place).stored(how);
                let c = if writes { "" } else { "const " };
                (text!("{c}{t} {space}* {name}"), e)
            }
            Lang::Wgsl => {
                let t = self.type_as(to, how);
                let space = match space {
                    Space::Private => "private",
                    Space::Shared => "workgroup",
                    Space::Storage => "storage",
                    Space::Uniform => "uniform",
                    _ => "function",
                };
                if matches!(space, "storage" | "uniform") {
                    self.head("requires unrestricted_pointer_parameters;");
                }
                let access = match space {
                    "storage" if writes => ", read_write",
                    "storage" => ", read",
                    _ => "",
                };
                let e = Expr::deref(&place).stored(how);
                (text!("{name} : ptr<{space}, {t}{access}>"), e)
            }
            _ => {
                if matches!(space, Space::Shared | Space::Storage | Space::Uniform) {
                    self.unsupported(format_args!(
                        "a pointer to memory of other threads as a parameter in {}",
                        self.lang.title()
                    ));
                }
                let word = if mode == Mode::Out { "out" } else { "inout" };
                let d = self.declare(to, name, Stored::default());
                (text!("{word} {d}"), place)
            }
        }
    }

    /// The word for the order in which the numbers of a matrix lie, before the type of what others see.
    ///
    /// It decides which of them share a register or where they are in memory, and without a word an option of the compiler does.
    pub fn order_of(&self, mut t: TypeId) -> &'static str {
        loop {
            match self.m.ty(t) {
                Type::Matrix { major, .. } => return order_hlsl(major),
                // The type itself says it for an array with a distance between its elements.
                Type::Array {
                    elem, stride: 0, ..
                } => t = elem,
                _ => return "",
            }
        }
    }

    // Entry points.

    pub fn entry_point(&mut self, e: EntryId) {
        let m = self.m;
        let entry = &m.entries[e];
        let f = entry.func;
        let stage = entry.stage;
        self.span = m.funcs[f].span;
        let known = match self.lang {
            Lang::Hlsl | Lang::Glsl => true,
            Lang::Metal => matches!(
                stage,
                Stage::Vertex
                    | Stage::Fragment
                    | Stage::Compute
                    | Stage::Mesh
                    | Stage::Amplification
            ),
            _ => matches!(stage, Stage::Vertex | Stage::Fragment | Stage::Compute),
        };
        if !known {
            self.unsupported(format_args!("{} shaders", stage.name()));
            return;
        }
        let fold = entry
            .setup
            .patch
            .map(|p| self.patch_function(p, &entry.setup));
        self.begin(f);
        self.frame.setup = entry.setup;
        let own = self
            .names
            .get(self.options.entry_name.unwrap_or(entry.name));
        let name = if self.lang == Lang::Glsl {
            "main".into()
        } else if !names::is_reserved(self.lang, own) {
            self.keep(Kind::EntryPoint, self.span, own)
        } else {
            self.rename(Kind::EntryPoint, self.span, own)
        };
        self.functions.insert(f, name.clone());

        self.indent = 1;
        let mut params: List<Text> = List::new();
        self.inputs(f, stage, &mut params);
        self.hidden_inputs(f, stage, &mut params);
        let result = self.result(f, stage);
        let mut t = Text::new();
        match self.lang {
            Lang::Metal => {
                let word = match stage {
                    Stage::Vertex => "vertex",
                    Stage::Fragment => "fragment",
                    Stage::Mesh => "mesh",
                    Stage::Amplification => "object",
                    _ => "kernel",
                };
                if entry.early_depth {
                    t.push_str("[[early_fragment_tests]]\n");
                }
                let result = if result.is_empty() {
                    "void".into()
                } else {
                    result
                };
                t.push_str(&text!(
                    "[[{word}]] {result} {}",
                    Expr::call(&name, &params).text
                ));
            }
            Lang::Wgsl => {
                match stage {
                    Stage::Vertex => t.push_str("@vertex\n"),
                    Stage::Fragment => t.push_str("@fragment\n"),
                    _ => {
                        // All three have to be of one type, and constants can be of two.
                        let [x, y, z] = entry.threads.map(|t| match t {
                            Count::Known(n) => text!("{n}"),
                            Count::Constant(g, _) => {
                                let of = m.ty(m.globals[g].ty).scalar();
                                let name = self.global(g).text;
                                match of {
                                    Some(Scalar::U32) => name,
                                    _ => text!("u32({name})"),
                                }
                            }
                        });
                        t.push_str(&text!("@compute\n@workgroup_size({x}, {y}, {z})\n"));
                        if let Lanes::Exactly(n) = entry.setup.lanes {
                            self.head("enable subgroups;");
                            self.head("enable subgroup_size_control;");
                            t.push_str(&text!("@subgroup_size({n})\n"));
                        }
                    }
                }
                t.push_str(&text!("fn {}", Expr::call(&name, &params).text));
                if !result.is_empty() {
                    t.push_str(&text!(" -> {result}"));
                }
            }
            Lang::Hlsl => {
                let func = &m.funcs[f];
                t.push_str(&self.setup_hlsl(entry, fold));
                if entry.early_depth {
                    t.push_str("[earlydepthstencil]\n");
                }
                let semantic = match &func.result_io {
                    Some(io) if stage == Stage::Fragment => {
                        let io = self.render_target(io);
                        self.semantic(&io)
                    }
                    Some(io) => self.semantic(io),
                    None => Text::new(),
                };
                let result = if result.is_empty() {
                    "void".into()
                } else {
                    text!("{}{result}", self.order_of(func.result))
                };
                t.push_str(&text!(
                    "{result} {}{semantic}",
                    Expr::call(&name, &params).text
                ));
            }
            _ => {
                if stage.has_groups() {
                    self.group_size(entry, &mut t);
                }
                if entry.early_depth {
                    t.push_str("layout(early_fragment_tests) in;\n");
                }
                if self.has_interlock(f) {
                    t.push_str("layout(pixel_interlock_ordered) in;\n");
                }
                t.push_str(&self.modes_glsl(&entry.setup));
                t.push_str("void main()");
            }
        }
        t.push_str("\n{");
        self.statements(f);
        self.end(t);
    }

    /// The number of threads in a group for GLSL.
    fn group_size(&mut self, entry: &EntryPoint, t: &mut Text) {
        let (mut sizes, mut defaults) = (List::new(), List::new());
        for (axis, count) in ["x", "y", "z"].into_iter().zip(entry.threads) {
            let g = match count {
                Count::Known(n) => {
                    sizes.push(text!("local_size_{axis} = {n}"));
                    continue;
                }
                Count::Constant(g, _) => &self.m.globals[g],
            };
            if let GlobalKind::Specialization(id) = g.kind {
                sizes.push(text!("local_size_{axis}_id = {id}"));
            }
            // Naming the constant does not give the number its default value.
            if let Some(Const::Scalar(_, n @ 1..)) = g.init.map(|c| self.m.consts.get(c)) {
                defaults.push(text!("local_size_{axis} = {n}"));
            }
        }
        for line in [sizes, defaults] {
            if !line.is_empty() {
                t.push_str(&text!("{} in;\n", Expr::call("layout", &line).text));
            }
        }
    }

    /// The parameters of the entry point in the IR.
    pub fn inputs(&mut self, f: FuncId, stage: Stage, params: &mut List<Text>) {
        let m = self.m;
        let func = &m.funcs[f];
        if self.lang == Lang::Glsl {
            if !func.params.is_empty() {
                self.unsupported("parameters of an entry point in GLSL");
            }
            return;
        }
        if self.lang == Lang::Hlsl {
            for (p, v) in func.params.iter().zip(func.body.params().iter()) {
                let name = self.namer.fresh(self.names.get(p.name));
                let ty = func.body.values[v];
                let whole = self.primitive_param(stage, p, ty, &name);
                if let Some(d) = whole.or_else(|| self.node_param(p, ty, &name)) {
                    params.push(d);
                    self.frame.values.insert(v, Expr::atom(name));
                    continue;
                }
                let (d, e) = self.parameter(p.mode, func.body.values[v], &name, true);
                let (before, after) = match &p.io {
                    Some(io) => {
                        let ty = func.body.values[v];
                        (self.varying_hlsl(&io.interp, ty), self.semantic(io))
                    }
                    None => Default::default(),
                };
                params.push(text!("{before}{d}{after}"));
                self.frame.values.insert(v, e);
            }
            return;
        }
        // What comes from the previous stage or from vertex buffers goes into one struct.
        let mut body = Text::new();
        let stage_in = self.namer.temp();
        let mut rebuilt: List<(ValueId, Text, List<Expr>)> = List::new();
        for (p, v) in func.params.iter().zip(func.body.params().iter()) {
            let ty = func.body.values[v];
            if self.is_mesh_part(ty) {
                continue;
            }
            if p.mode != Mode::In {
                self.unsupported(format_args!(
                    "output through a parameter of an entry point in {}",
                    self.lang.title()
                ));
                continue;
            }
            let hint = self.names.get(p.name);
            if let (Type::Struct(s), None) = (m.ty(ty), &p.io) {
                let mut parts: List<Expr> = List::new();
                for field in m.structs[s].fields.iter() {
                    let hint = self.names.get(field.name);
                    let e = match &field.io {
                        Some(io) => {
                            self.input(stage, io, field.ty, hint, &stage_in, &mut body, params)
                        }
                        None => {
                            self.unsupported("a field of an input without a semantic");
                            Expr::atom("0")
                        }
                    };
                    parts.push(e);
                }
                let whole = all_uses_are_fields(&func.body, v);
                for (k, e) in parts.iter().enumerate() {
                    self.frame.pieces.insert((v, k as u32), e.clone());
                }
                if !whole {
                    rebuilt.push((v, hint.into(), parts));
                }
            } else {
                match &p.io {
                    Some(io) => {
                        let e = self.input(stage, io, ty, hint, &stage_in, &mut body, params);
                        self.frame.values.insert(v, e);
                    }
                    None => self.unsupported("a parameter of an entry point without a semantic"),
                }
            }
        }
        if !body.is_empty() {
            let word = if stage == Stage::Vertex {
                "vertexInput"
            } else {
                "pixelInput"
            };
            let name = self.namer.fresh(word);
            self.decls
                .push_str(&text!("struct {name}\n{{\n{body}}};\n\n"));
            params.insert(
                0,
                match self.lang {
                    Lang::Metal => text!("{name} {stage_in} [[stage_in]]"),
                    _ => text!("{stage_in} : {name}"),
                },
            );
        }
        self.mesh_metal(func, stage, params);
        for (v, hint, parts) in rebuilt {
            let ty = func.body.values[v];
            let e = self.make(ty, &parts);
            let name = self.namer.fresh(&hint);
            let d = self.declare(ty, &name, Stored::default());
            let var = if self.lang == Lang::Wgsl { "var " } else { "" };
            self.put(text!("{var}{d} = {};", e.text));
            self.frame.values.insert(v, Expr::atom(name));
        }
    }
    /// One input: a field of the struct from the previous stage, or a parameter for something from the hardware.
    #[allow(clippy::too_many_arguments)]
    fn input(
        &mut self,
        stage: Stage,
        io: &Io,
        ty: TypeId,
        hint: &str,
        stage_in: &str,
        body: &mut Text,
        params: &mut List<Text>,
    ) -> Expr {
        let t = self.m.ty(ty);
        // It is a member of a struct for one stage, where the names of the structs around it in the source say nothing.
        let hint = last_name(hint);
        // Vertex buffers know nothing of system values, whatever the source calls the attributes.
        let system = io
            .system
            .filter(|&s| stage != Stage::Vertex || s != System::Position)
            .filter(|&s| s != System::Target);
        if let Some(s) = system {
            let name = self.namer.fresh(hint);
            let natural = self.system_type(s);
            let e = match self.frame.hidden.get(&Hidden::System(s)) {
                // The languages want each of them only once.
                Some(e) => e.clone(),
                None => {
                    params.push(self.system_param(s, &name));
                    let e = Expr::atom(name);
                    self.frame.hidden.insert(Hidden::System(s), e.clone());
                    e
                }
            };
            return self.adapt(e, natural, t);
        }
        let name = self.namer.fresh(hint);
        if stage == Stage::Fragment && io.system == Some(System::Target) {
            // What the render target holds before this shader writes to it.
            let d = self.declare(ty, &name, Stored::default());
            self.check_attachment(io.index);
            params.push(text!("{d} [[color({})]]", io.index));
            return Expr::atom(name);
        }
        let attribute = self.varying_attribute(stage, true, io, t);
        let how = self.interpolation(stage, true, io, t);
        let d = self.declare(ty, &name, Stored::default());
        body.push_str(&match self.lang {
            Lang::Metal => text!("    {how}{d}{attribute};\n"),
            _ => text!("    {how}{attribute} {d},\n"),
        });
        Expr::new(text!("{stage_in}.{name}"), Prec::Postfix)
    }
    /// A value of the type that the source gave to something that the hardware defines.
    pub fn adapt(&mut self, e: Expr, from: Type, to: Type) -> Expr {
        let mut e = e;
        let mut from = from;
        if let (Type::Vector(s, n), Some(k)) = (from, to.width())
            && k < n as u32
        {
            e = Expr::new(
                text!("{}.{}", e.primary(), &"xyzw"[..k as usize]),
                Prec::Postfix,
            );
            from = if k == 1 {
                Type::Scalar(s)
            } else {
                Type::Vector(s, k as u8)
            };
        }
        if from == to {
            e
        } else if from.width() == to.width() {
            self.cast(&e, from, to)
        } else {
            self.unsupported("a system value in a type with more components than it has");
            e
        }
    }
    /// The parameter of an entry point for something that the hardware defines.
    fn system_param(&mut self, s: System, name: &str) -> Text {
        let t = self.system_type(s);
        let ty = self.shape_name(t);
        let builtin = input(s);
        let known = match (&builtin, self.lang) {
            (Some(b), Lang::Metal) => b.metal,
            (Some(b), _) => b.wgsl,
            _ => "",
        };
        if known.is_empty() {
            self.lacks_system(s);
        }
        if self.lang == Lang::Wgsl
            && matches!(
                s,
                System::WaveLaneCount
                    | System::WaveLaneIndex
                    | System::WaveIndex
                    | System::WaveCount
            )
        {
            self.head("enable subgroups;");
        }
        let d = self.declare_text(&ty, name);
        match self.lang {
            Lang::Metal => text!("{d} [[{known}]]"),
            _ => text!("@builtin({known}) {d}"),
        }
    }
    /// The type in which a language gives a system value.
    pub fn system_type(&self, s: System) -> Type {
        input(s).or_else(|| output(s)).map_or(uint(1), |b| b.ty)
    }
    /// The name of the parameter for a system value, the same in all functions.
    pub fn system_name(&mut self, s: System) -> Text {
        if let Some(n) = self.systems.get(&s) {
            return n.clone();
        }
        let mut hint = Text::new();
        for (i, c) in s.name().trim_start_matches("SV_").chars().enumerate() {
            hint.push(if i == 0 { c.to_ascii_lowercase() } else { c });
        }
        let name = self.namer.fresh(&hint);
        self.systems.insert(s, name.clone());
        name
    }

    /// What the functions below need. The entry point gets it from the host or declares it.
    pub fn hidden_inputs(&mut self, f: FuncId, stage: Stage, params: &mut List<Text>) {
        let m = self.m;
        self.count_textures(f);
        self.check_numbers(f);
        for h in self.hidden.get(&f).cloned().unwrap_or_default() {
            match h {
                Hidden::System(s) => {
                    if self.frame.hidden.contains_key(&h) {
                        continue;
                    }
                    let name = self.system_name(s);
                    if self.lang == Lang::Hlsl {
                        let t = self.system_type(s);
                        let ty = self.shape_name(t);
                        self.check_semantic(s);
                        params.push(text!("{ty} {name} : {}", s.name()));
                    } else {
                        params.push(self.system_param(s, &name));
                    }
                    self.frame.hidden.insert(h, Expr::atom(name));
                }
                Hidden::Block(k) => {
                    let (param, e) = self.block_param(k);
                    params.push(text!("{param} [[buffer({})]]", self.block_buffer(k)));
                    self.frame.hidden.insert(h, e);
                }
                Hidden::Global(g) => {
                    let e = self.global_name(g);
                    let global = &m.globals[g];
                    match global.kind {
                        GlobalKind::Static | GlobalKind::Shared => {
                            let d = self.declare(global.ty, &e.text, Stored::default());
                            let line = match global.init {
                                _ if global.kind == GlobalKind::Shared => {
                                    let t = self.type_name(global.ty);
                                    match self.m.ty(global.ty) {
                                        // In front of the type, the word would be about the target.
                                        Type::Ptr { .. } => text!("{t} threadgroup {};", e.text),
                                        _ => text!("threadgroup {t} {};", e.text),
                                    }
                                }
                                Some(c) => {
                                    let e = self.constant(c);
                                    text!("{d} = {};", self.as_value(&e, global.ty))
                                }
                                None => text!("{d};"),
                            };
                            self.put(line);
                        }
                        _ => {
                            self.host_param_metal(g, stage, &e.text, params);
                        }
                    }
                    self.frame.hidden.insert(h, e);
                }
            }
        }
    }

    // Results.

    /// The type of the result of an entry point. Notes how `return` has to build it.
    fn result(&mut self, f: FuncId, stage: Stage) -> Text {
        let m = self.m;
        let func = &m.funcs[f];
        let ty = m.ty(func.result);
        if matches!(ty, Type::Void) {
            return Text::new();
        }
        if self.lang == Lang::Glsl {
            self.unsupported("a result of an entry point in GLSL");
            return Text::new();
        }
        if self.lang == Lang::Hlsl {
            return self.type_name(func.result);
        }
        let word = if stage == Stage::Vertex {
            "vertexOutput"
        } else {
            "pixelOutput"
        };
        let fields = match (ty, &func.result_io) {
            (Type::Struct(s), None) => {
                if self.returned.get(&s) == Some(&stage) {
                    return self.type_name(func.result);
                }
                self.output_fields(s)
            }
            (_, Some(io)) => List::from([("output".into(), *io, func.result)]),
            _ => {
                self.unsupported("a result of an entry point without a semantic");
                return self.type_name(func.result);
            }
        };
        let (name, output) = self.output_struct(word, stage, &fields);
        self.frame.output = output;
        name
    }
    /// The parts of a struct that a stage gives.
    pub fn output_fields(&mut self, s: StructId) -> List<(Text, Io, TypeId)> {
        let mut fields = List::new();
        for field in self.m.structs[s].fields.iter() {
            match field.io {
                Some(io) => fields.push((self.names.get(field.name).into(), io, field.ty)),
                None => self.unsupported("a field of an output without a semantic"),
            }
        }
        fields
    }
    /// Declares the struct that a stage gives, where the struct of the source cannot have the attributes.
    pub fn output_struct(
        &mut self,
        word: &str,
        stage: Stage,
        fields: &[(Text, Io, TypeId)],
    ) -> (Text, Output) {
        let m = self.m;
        let mut body = Text::new();
        let mut types = List::new();
        for (hint, io, ty) in fields {
            let t = m.ty(*ty);
            let natural = self.output_type(io, t);
            types.push(natural);
            let name = self.namer.fresh(hint);
            let ty = if natural == t {
                self.type_name(*ty)
            } else {
                self.shape_name(natural)
            };
            let d = self.declare_text(&ty, &name);
            let attribute = self.varying_attribute(stage, false, io, t);
            let blend = self.blend_source(io, fields.iter().map(|f| f.1));
            let how = self.interpolation(stage, false, io, t);
            body.push_str(&match (self.lang, t) {
                (Lang::Metal, Type::Array { elem, len, .. }) => {
                    let elem = self.type_name(elem);
                    text!("    {how}{elem} {name}{attribute}[{len}];\n")
                }
                (Lang::Metal, _) => text!("    {how}{d}{attribute};\n"),
                _ => text!("    {how}{attribute}{blend} {d},\n"),
            });
        }
        let name = self.namer.fresh(word);
        self.decls
            .push_str(&text!("struct {name}\n{{\n{body}}};\n\n"));
        let output = Output::Struct {
            name: name.clone(),
            types,
        };
        (name, output)
    }
    /// Whether Metal wants an array of the struct in the form of C as an output, which cannot be copied.
    pub fn has_c_array(&self, s: StructId) -> bool {
        let is_array = |f: &Field| matches!(self.m.ty(f.ty), Type::Array { .. });
        self.lang == Lang::Metal && self.m.structs[s].fields.iter().any(is_array)
    }
    /// The type that the language wants for an output that the source gives in the type `t`.
    pub fn output_type(&self, io: &Io, t: Type) -> Type {
        match io.system.and_then(output) {
            Some(b) if !matches!(t, Type::Array { .. }) => b.ty,
            _ => t,
        }
    }
    /// Finds the structs that can carry the attributes of an entry point themselves.
    pub fn find_returned(&mut self, entries: &[EntryId]) {
        let m = self.m;
        self.find_meshes(entries);
        for &e in entries {
            let func = &m.funcs[m.entries[e].func];
            let Type::Struct(s) = m.ty(func.result) else {
                continue;
            };
            if self.lang == Lang::Hlsl {
                let mut fields = m.structs[s].fields.iter();
                let plain = fields.any(|f| f.io.is_some_and(|io| io.system.is_none()));
                if m.entries[e].stage != Stage::Fragment || !plain {
                    continue;
                }
                // The fields get other semantics for this use, which would be wrong for all others.
                let shared = entries.iter().any(|&o| {
                    let g = &m.funcs[m.entries[o].func];
                    let mut inputs = g.body.params().iter().map(|v| m.ty(g.body.values[v]));
                    inputs.any(|t| t == Type::Struct(s))
                        || m.entries[o].stage != Stage::Fragment && g.result == func.result
                });
                if shared {
                    self.unsupported("a struct that is the result of a fragment shader and also something else, without SV_Target, in HLSL");
                }
                self.returned.insert(s, Stage::Fragment);
                continue;
            }
            let fits = m.structs[s].fields.iter().all(|f| {
                let t = m.ty(f.ty);
                f.io.is_some_and(|io| self.output_type(&io, t) == t)
            });
            if fits && !self.has_c_array(s) && !self.returned.contains_key(&s) {
                self.returned.insert(s, m.entries[e].stage);
            }
        }
    }

    /// Writes `return`.
    pub fn return_(&mut self, v: Option<Val>) {
        let Some(v) = v else {
            self.put("return;");
            return;
        };
        let e = self.val(v);
        let body = self.body();
        let from = self.val_type(body, v);
        let t = match (self.frame.output.clone(), from) {
            (Output::Struct { name, types }, _) => self.make_output(e, from, &name, &types),
            (Output::Plain, Type::Ptr { .. }) => self.address(&e),
            _ => e.text,
        };
        self.put(text!("return {t};"));
    }
    /// Makes the struct that [`Emitter::output_struct`] has declared.
    pub fn make_output(&mut self, e: Expr, from: Type, name: &str, types: &[Type]) -> Text {
        let mut parts: List<Text> = List::new();
        if let Type::Struct(s) = from {
            let mut e = e;
            if !e.is_word() && types.len() > 1 {
                // The text would stand once for each field.
                let copy = self.namer.temp();
                let ty = self.struct_name(s, Abi::Value);
                let d = self.declare_text(&ty, &copy);
                let var = if self.lang == Lang::Wgsl { "var " } else { "" };
                self.put(text!("{var}{d} = {};", e.text));
                e = Expr::atom(copy);
            }
            let m = self.m;
            for (k, &to) in types.iter().enumerate() {
                let part = self.field(&e, from, k as u32);
                let part = self.output_part(&part, m.ty(m.structs[s].fields[k].ty), to);
                parts.push(part);
            }
        } else {
            parts.push(self.output_part(&e, from, types[0]));
        }
        match self.lang {
            Lang::Metal => {
                let list = Expr::call("", &parts).text;
                text!("{name}{{ {} }}", &list[1..list.len() - 1])
            }
            _ => Expr::call(name, &parts).text,
        }
    }
    fn output_part(&mut self, e: &Expr, from: Type, to: Type) -> Text {
        if let (Lang::Metal, Type::Array { len, .. }) = (self.lang, from) {
            let e = e.at(Prec::Postfix);
            let elements: List<Text> = (0..len).map(|i| text!("{e}[{i}]")).collect();
            let list = Expr::call("", &elements).text;
            text!("{{ {} }}", &list[1..list.len() - 1])
        } else if from == to {
            e.arg(self.lang)
        } else {
            self.adapt(e.clone(), from, to).arg(self.lang)
        }
    }
    /// The text of a result that nobody reads, where the result is a struct of its own.
    pub fn empty_output(&self) -> Option<Text> {
        match &self.frame.output {
            Output::Plain => None,
            Output::Struct { name, .. } => Some(if self.lang == Lang::Metal {
                text!("{name}{{}}")
            } else {
                text!("{name}()")
            }),
        }
    }

    // Attributes.

    /// What stands before and after the field of a struct because of its semantic.
    pub fn field_io(&mut self, s: StructId, field: u32, io: &Io) -> (Text, Text) {
        let ty = self.m.structs[s].fields[field as usize].ty;
        match self.lang {
            Lang::Hlsl if self.returned.get(&s) == Some(&Stage::Fragment) => {
                let io = self.render_target(io);
                (self.order_of(ty).into(), self.semantic(&io))
            }
            Lang::Hlsl => (self.varying_hlsl(&io.interp, ty), self.semantic(io)),
            Lang::Metal | Lang::Wgsl => {
                let Some(&stage) = self.returned.get(&s) else {
                    return Default::default();
                };
                let t = self.m.ty(ty);
                let a = self.varying_attribute(stage, false, io, t);
                let how = self.interpolation(stage, false, io, t);
                if self.lang == Lang::Metal {
                    (how, a)
                } else {
                    let all = self.m.structs[s].fields.iter().filter_map(|f| f.io);
                    let blend = self.blend_source(io, all);
                    (text!("{how}{a}{blend} "), Text::new())
                }
            }
            _ => Default::default(),
        }
    }
    /// The words of HLSL before the type of a value that goes from one stage to the next.
    fn varying_hlsl(&self, i: &Interp, ty: TypeId) -> Text {
        let mut t = Text::new();
        // DXC refuses words about a place for a value that is the same everywhere, such as an integer.
        let is_flat = i.flat || i.per_vertex;
        for (wanted, word) in [
            (is_flat, "nointerpolation "),
            (i.centroid && !is_flat, "centroid "),
            (i.no_perspective && !is_flat, "noperspective "),
            (i.sample && !is_flat, "sample "),
        ] {
            if wanted {
                t.push_str(word);
            }
        }
        t.push_str(self.order_of(ty));
        t
    }
    /// An output of a fragment shader. One with a semantic of its own goes to the render target of its location, because nothing else receives it.
    fn render_target(&mut self, io: &Io) -> Io {
        if io.system.is_some() {
            return *io;
        }
        Io {
            system: Some(System::Target),
            index: self.location(io),
            ..*io
        }
    }
    /// Which of two colors that blend an output of a fragment shader is. WGSL wants to know it for both, as soon as there is a second one.
    fn blend_source(&mut self, io: &Io, mut all: impl Iterator<Item = Io>) -> &'static str {
        let is_color = matches!(io.system, None | Some(System::Target));
        if self.lang != Lang::Wgsl || !is_color || !all.any(|io| io.second) {
            return "";
        }
        self.head("enable dual_source_blending;");
        match io.second {
            true => " @blend_src(1)",
            false => " @blend_src(0)",
        }
    }
    fn check_attachment(&mut self, n: u32) {
        if n >= ATTACHMENTS {
            let what = text!(
                "this shader needs the render target {n}, and Metal has only {ATTACHMENTS}, whose numbers begin with 0"
            );
            self.lacks(55204, what, "choose a smaller number for the output".into());
        }
    }
    /// The attribute of something that passes between stages.
    fn varying_attribute(&mut self, stage: Stage, is_input: bool, io: &Io, t: Type) -> Text {
        let io = &if stage == Stage::Fragment && !is_input {
            self.render_target(io)
        } else {
            *io
        };
        if io.interp.per_vertex {
            self.unsupported(format_args!(
                "a value for each vertex as an input in {}",
                self.lang.title()
            ));
        }
        if let Some(s) = io.system
            && !is_input
        {
            if s == System::Target {
                if self.lang == Lang::Metal {
                    self.check_attachment(io.index);
                    let second = if io.second { ", index(1)" } else { "" };
                    return text!(" [[color({}){second}]]", io.index);
                }
                return text!("@location({})", io.index);
            }
            let known = match (output(s), self.lang) {
                (Some(b), Lang::Metal) => b.metal,
                (Some(b), _) => b.wgsl,
                _ => "",
            };
            if known.is_empty() {
                self.lacks_system(s);
            }
            if known == "clip_distances" {
                self.head("enable clip_distances;");
            }
            let is_same = io.invariant && s == System::Position;
            return match self.lang {
                Lang::Metal if is_same => text!(" [[{known}, invariant]]"),
                Lang::Metal => text!(" [[{known}]]"),
                _ if is_same => text!("@builtin({known}) @invariant"),
                _ => text!("@builtin({known})"),
            };
        }
        if matches!(t, Type::Array { .. }) {
            self.unsupported(format_args!(
                "an array between stages in {}",
                self.lang.title()
            ));
        }
        if self.lang == Lang::Metal {
            if stage == Stage::Vertex && is_input {
                let n = self.location(io);
                return text!(" [[attribute({n})]]");
            }
            // A value without a semantic is known by its place, which is the same in both stages.
            let (name, index) = match self.names.get(io.semantic) {
                "" => ("_SLANG_ATTR", self.location(io)),
                name => (name, io.index),
            };
            let index = if index > 0 {
                text!("_{index}")
            } else {
                Text::new()
            };
            return text!(" [[user({name}{index})]]");
        }
        let n = self.location(io);
        text!("@location({n})")
    }
    /// How a value between the stages is interpolated, in front of its declaration. Nothing when the language does it that way anyway.
    fn interpolation(&self, stage: Stage, is_input: bool, io: &Io, t: Type) -> Text {
        let is_metal = self.lang == Lang::Metal;
        let is_outside =
            stage == Stage::Vertex && is_input || stage == Stage::Fragment && !is_input;
        // In Metal only the stage that receives the value says how.
        if io.system.is_some() || is_outside || is_metal && !is_input {
            return Text::new();
        }
        let i = &io.interp;
        let place = match (i.centroid, i.sample) {
            (true, _) => "centroid",
            (_, true) => "sample",
            _ => "center",
        };
        let is_usual = place == "center" && !i.no_perspective;
        let integer = t.scalar().is_some_and(Scalar::is_int);
        match (is_metal, i.flat || integer && !is_metal) {
            (true, true) => "[[flat]] ".into(),
            (false, true) => "@interpolate(flat) ".into(),
            _ if is_usual => Text::new(),
            (true, _) => {
                let way = if i.no_perspective { "no_" } else { "" };
                text!("[[{place}_{way}perspective]] ")
            }
            _ => {
                let way = if i.no_perspective {
                    "linear"
                } else {
                    "perspective"
                };
                match place {
                    "center" => text!("@interpolate({way}) "),
                    _ => text!("@interpolate({way}, {place}) "),
                }
            }
        }
    }
    fn location(&mut self, io: &Io) -> u32 {
        if io.location.is_none() {
            self.unsupported("an input or output without a location");
        }
        io.location.unwrap_or(0)
    }
    /// Whether only other stages than that of the function have a system value.
    fn is_elsewhere(&self, s: System) -> bool {
        let stages = self.stages();
        let only = |all: &[Stage]| stages != 0 && all.iter().all(|&a| stages >> a as u32 & 1 == 0);
        match s {
            System::GsInstanceId => only(&[Stage::Geometry]),
            System::OutputControlPointId => only(&[Stage::Hull]),
            System::TessFactor | System::InsideTessFactor | System::DomainLocation => {
                only(&[Stage::Hull, Stage::Domain])
            }
            System::CullPrimitive => only(&[Stage::Mesh]),
            _ => false,
        }
    }
    /// Reports a system value that HLSL has no semantic for in this stage.
    fn check_semantic(&mut self, s: System) {
        let missing = match s {
            System::VulkanVertexId
            | System::VulkanInstanceId
            | System::DrawIndex
            | System::PointCoord
            | System::PointSize
            | System::WaveLaneCount
            | System::WaveLaneIndex
            | System::QuadLaneIndex
            | System::WaveIndex
            | System::DeviceIndex
            | System::FragSize
            | System::FragInvocationCount
            | System::SamplePosition => true,
            _ => self.is_elsewhere(s),
        };
        if missing {
            self.lacks_system(s);
        }
    }
    pub fn semantic(&mut self, io: &Io) -> Text {
        if let Some(s) = io.system {
            self.check_semantic(s);
        }
        let name = match io.system {
            Some(s) => s.name(),
            None => self.names.get(io.semantic),
        };
        if name.is_empty() {
            // The compiler for HLSL knows best where it needs one.
            Text::new()
        } else if io.index > 0 {
            text!(" : {name}{}", io.index)
        } else {
            text!(" : {name}")
        }
    }

    // GLSL.

    /// An input or output of the shader, which GLSL declares as a variable.
    pub fn varying(&mut self, global: &Global) -> Expr {
        let is_input = global.kind == GlobalKind::Input;
        let t = self.m.ty(global.ty);
        let fragment = self.stage == Some(Stage::Fragment);
        let Some(io) = &global.io else {
            self.unsupported("a global input or output without a semantic");
            return Expr::atom("0");
        };
        if let Some(e) = self.vertices_glsl(global, io) {
            return e;
        }
        let system = io.system.filter(|&s| {
            s != System::Target
                && !(is_input && self.stage == Some(Stage::Vertex) && s == System::Position)
        });
        if let Some(s) = system {
            if matches!(s, System::ClipDistance | System::CullDistance) {
                return self.distances(global, s);
            }
            if is_input {
                if s == System::Barycentrics && io.interp.no_perspective {
                    self.extension("GL_EXT_fragment_shader_barycentric");
                    return Expr::atom("gl_BaryCoordNoPerspEXT");
                }
                return self.system_glsl(s);
            }
            let (name, native) = match s {
                System::Position => ("gl_Position", Scalar::F32),
                System::PointSize => ("gl_PointSize", Scalar::F32),
                System::TessFactor => ("gl_TessLevelOuter", Scalar::F32),
                System::InsideTessFactor => ("gl_TessLevelInner", Scalar::F32),
                System::PrimitiveId => ("gl_PrimitiveID", Scalar::I32),
                System::RenderTargetArrayIndex | System::ViewportArrayIndex => {
                    if self.stage != Some(Stage::Geometry) {
                        self.extension("GL_ARB_shader_viewport_layer_array");
                    }
                    let name = if s == System::RenderTargetArrayIndex {
                        "gl_Layer"
                    } else {
                        "gl_ViewportIndex"
                    };
                    (name, Scalar::I32)
                }
                System::Depth => ("gl_FragDepth", Scalar::F32),
                System::DepthGreaterEqual | System::DepthLessEqual => {
                    let way = if s == System::DepthGreaterEqual {
                        "greater"
                    } else {
                        "less"
                    };
                    // It is a part of the language only from version 4.2 on.
                    self.extension("GL_ARB_conservative_depth");
                    self.decls
                        .push_str(&text!("layout(depth_{way}) out float gl_FragDepth;\n\n"));
                    ("gl_FragDepth", Scalar::F32)
                }
                System::Coverage => ("gl_SampleMask[0]", Scalar::I32),
                System::ShadingRate => {
                    self.extension(SHADING_RATE);
                    ("gl_PrimitiveShadingRateEXT", Scalar::I32)
                }
                System::StencilRef => {
                    self.extension("GL_ARB_shader_stencil_export");
                    ("gl_FragStencilRefARB", Scalar::I32)
                }
                _ => {
                    self.lacks_system(s);
                    ("gl_Position", Scalar::F32)
                }
            };
            if io.invariant {
                self.decls.push_str(&text!("invariant {name};\n\n"));
            }
            return Expr::atom(name).stored(Stored {
                native: (!is_factor(s)).then_some(native),
                ..Stored::default()
            });
        }
        let name = self.namer.fresh(self.names.get(global.name));
        let i = &io.interp;
        let mut words = Text::new();
        let patch = if i.per_patch { "patch " } else { "" };
        if i.per_primitive {
            self.extension("GL_EXT_mesh_shader");
            words.push_str("perprimitiveEXT ");
        }
        let between = fragment == is_input;
        if between && !i.per_patch {
            if i.per_vertex {
                self.extension("GL_EXT_fragment_shader_barycentric");
                words.push_str("pervertexEXT ");
            } else if i.flat || t.scalar().is_some_and(Scalar::is_int) {
                words.push_str("flat ");
            } else {
                for (wanted, word) in [
                    (i.no_perspective, "noperspective "),
                    (i.centroid, "centroid "),
                    (i.sample, "sample "),
                ] {
                    if wanted {
                        words.push_str(word);
                    }
                }
            }
        }
        let n = match io.system {
            Some(System::Target) => io.location.unwrap_or(io.index),
            _ => self.location(io),
        };
        let second = if io.second { ", index = 1" } else { "" };
        if io.invariant && !is_input {
            words.push_str("invariant ");
        }
        let way = if is_input { "in" } else { "out" };
        let mut d = self.declare(global.ty, &name, Stored::default());
        if is_input
            && !i.per_patch
            && matches!(self.stage, Some(Stage::Hull | Stage::Domain))
            && let Some(at) = d.find('[')
        {
            // The device decides how long these arrays are.
            let end = d[at..].find(']').map_or(d.len(), |k| at + k);
            d = text!("{}{}", &d[..at + 1], &d[end..]);
        }
        self.decls.push_str(&text!(
            "{patch}{words}layout(location = {n}{second})\n{way} {d};\n\n"
        ));
        Expr::atom(name)
    }
    /// The array with the distances of one kind. GLSL knows its name, but not its length.
    fn distances(&mut self, global: &Global, s: System) -> Expr {
        let name = match s {
            System::ClipDistance => "gl_ClipDistance",
            _ => "gl_CullDistance",
        };
        let len = self.length_of(global.ty);
        let way = match global.kind {
            GlobalKind::Input => "in",
            _ => "out",
        };
        self.decls
            .push_str(&text!("{way} float {name}[{len}];\n\n"));
        Expr::atom(name)
    }
    /// The number of distances in the array for all of them, or in a single number.
    pub fn length_of(&self, ty: TypeId) -> u32 {
        match self.m.ty(ty) {
            Type::Array { len, .. } => len,
            _ => 1,
        }
    }
    /// The variable of GLSL with a system value.
    pub fn system_glsl(&mut self, s: System) -> Expr {
        if self.is_elsewhere(s) {
            self.lacks_system(s);
            return Expr::atom("0");
        }
        let (text, native, extension) = match s {
            System::Position => ("gl_FragCoord", Scalar::F32, ""),
            System::IsFrontFace => ("gl_FrontFacing", Scalar::Bool, ""),
            System::SampleIndex => ("gl_SampleID", Scalar::I32, ""),
            System::Coverage => ("gl_SampleMaskIn[0]", Scalar::I32, ""),
            System::InnerCoverage => (
                "gl_FragFullyCoveredNV",
                Scalar::Bool,
                "GL_NV_conservative_raster_underestimation",
            ),
            System::PrimitiveId if self.stage == Some(Stage::Geometry) => {
                ("gl_PrimitiveIDIn", Scalar::I32, "")
            }
            System::PrimitiveId => ("gl_PrimitiveID", Scalar::I32, ""),
            System::GsInstanceId | System::OutputControlPointId => {
                ("gl_InvocationID", Scalar::I32, "")
            }
            System::DomainLocation => ("gl_TessCoord", Scalar::F32, ""),
            System::TessFactor => ("gl_TessLevelOuter", Scalar::F32, ""),
            System::InsideTessFactor => ("gl_TessLevelInner", Scalar::F32, ""),
            System::RenderTargetArrayIndex => ("gl_Layer", Scalar::I32, ""),
            System::ViewportArrayIndex => ("gl_ViewportIndex", Scalar::I32, ""),
            System::ViewId => ("gl_ViewIndex", Scalar::I32, "GL_EXT_multiview"),
            System::Barycentrics => (
                "gl_BaryCoordEXT",
                Scalar::F32,
                "GL_EXT_fragment_shader_barycentric",
            ),
            System::PointCoord => ("gl_PointCoord", Scalar::F32, ""),
            System::ShadingRate => ("gl_ShadingRateEXT", Scalar::I32, SHADING_RATE),
            // HLSL counts from the first vertex of the draw, Vulkan from the first vertex of the buffer.
            System::VertexId => (
                "gl_VertexIndex - gl_BaseVertexARB",
                Scalar::I32,
                "GL_ARB_shader_draw_parameters",
            ),
            System::InstanceId => (
                "gl_InstanceIndex - gl_BaseInstanceARB",
                Scalar::I32,
                "GL_ARB_shader_draw_parameters",
            ),
            System::VulkanVertexId => ("gl_VertexIndex", Scalar::I32, ""),
            System::VulkanInstanceId => ("gl_InstanceIndex", Scalar::I32, ""),
            System::StartVertex => (
                "gl_BaseVertexARB",
                Scalar::I32,
                "GL_ARB_shader_draw_parameters",
            ),
            System::StartInstance => (
                "gl_BaseInstanceARB",
                Scalar::I32,
                "GL_ARB_shader_draw_parameters",
            ),
            System::DrawIndex => ("gl_DrawIDARB", Scalar::I32, "GL_ARB_shader_draw_parameters"),
            System::DispatchThreadId => ("gl_GlobalInvocationID", Scalar::U32, ""),
            System::GroupId => ("gl_WorkGroupID", Scalar::U32, ""),
            System::GroupThreadId => ("gl_LocalInvocationID", Scalar::U32, ""),
            System::GroupIndex => ("gl_LocalInvocationIndex", Scalar::U32, ""),
            System::GroupCount => ("gl_NumWorkGroups", Scalar::U32, ""),
            System::WaveLaneCount => (
                "gl_SubgroupSize",
                Scalar::U32,
                "GL_KHR_shader_subgroup_basic",
            ),
            System::WaveLaneIndex => (
                "gl_SubgroupInvocationID",
                Scalar::U32,
                "GL_KHR_shader_subgroup_basic",
            ),
            System::WaveIndex => ("gl_SubgroupID", Scalar::U32, "GL_KHR_shader_subgroup_basic"),
            System::WaveCount => (
                "gl_NumSubgroups",
                Scalar::U32,
                "GL_KHR_shader_subgroup_basic",
            ),
            System::DeviceIndex => ("gl_DeviceIndex", Scalar::I32, "GL_EXT_device_group"),
            System::FragSize => (
                "gl_FragSizeEXT",
                Scalar::I32,
                "GL_EXT_fragment_invocation_density",
            ),
            System::FragInvocationCount => (
                "gl_FragInvocationCountEXT",
                Scalar::I32,
                "GL_EXT_fragment_invocation_density",
            ),
            System::SamplePosition => ("gl_SamplePosition", Scalar::F32, ""),
            System::QuadLaneIndex => (
                "gl_SubgroupInvocationID & 3U",
                Scalar::U32,
                "GL_KHR_shader_subgroup_basic",
            ),
            _ => {
                self.lacks_system(s);
                ("0", Scalar::I32, "")
            }
        };
        if !extension.is_empty() {
            self.extension(extension);
        }
        let prec = match text.find([' ', '[']) {
            None => Prec::Atom,
            Some(at) if text[at..].starts_with('[') => Prec::Postfix,
            Some(at) if text[at..].starts_with(" -") => Prec::Additive,
            _ => Prec::BitAnd,
        };
        Expr::new(text, prec).stored(Stored {
            // These are arrays, and their numbers have the type that the source gives them.
            native: (!is_factor(s)).then_some(native),
            ..Stored::default()
        })
    }
}

/// Whether the function only reads fields of a struct that it got as a parameter.
fn all_uses_are_fields(body: &Body<Target>, v: ValueId) -> bool {
    super::plan::all_insts(body).iter().all(|&i| {
        body.insts[i].op == Op::Field || body.args(i).iter().all(|a| a.as_value() != Some(v))
    })
}

/// Factors of tessellation are arrays, which have no other type to convert to.
fn is_factor(s: System) -> bool {
    matches!(s, System::TessFactor | System::InsideTessFactor)
}

/// The last name in a path such as `input.lights.0`, with the numbers behind it.
fn last_name(path: &str) -> &str {
    let mut at = path.len();
    while let Some(dot) = path[..at].rfind('.') {
        let part = &path[dot + 1..at];
        if !part.bytes().all(|b| b.is_ascii_digit()) {
            return &path[dot + 1..];
        }
        at = dot;
    }
    path
}
