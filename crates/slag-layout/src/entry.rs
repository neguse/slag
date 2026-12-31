//! The parameters and results of entry points.
//!
//! Values between stages have locations, which count from the start of each entry point.
//! Uniform parameters are collected in one struct, which is then bound like a parameter of the module.

use crate::bind::{Binder, EntryParams, Ranges};
use crate::rules::{Resource, RuleSet, Values};
use crate::size::Size;
use crate::types::{Fields, MAX_DEPTH, add_use, count_of, offset_mut};
use crate::{
    Class, EntryLayout, LayoutId, Offset, Options, Scope, Semantic, Shape, TypeLayout, Use, Var,
    VarLayout,
};
use slag_base::{Code, Diag, List, Map, Name, Severity, Span, Table, text};
use slag_ir::*;

/// How many values one entry point may exchange.
///
/// Structs that contain the same struct twice double the values at each level, so a short program can have too many.
const MAX_VALUES: u32 = 1 << 16;
/// `[[vk::index]]` says what no hardware has. Upstream writes it out, and Vulkan refuses the shader.
const BAD_INDEX: Code = Code::own(701);

/// A location behind the last one that there can be.
const BAD_LOCATION: Code = Code::own(703);

/// What is known on the way from a parameter to the values in it.
#[derive(Clone, Copy)]
struct State {
    stage: Stage,
    input: bool,
    output: bool,
    /// The outermost semantic counts, and its index goes up with every value.
    semantic: Option<Semantic>,
    sample: bool,
    is_result: bool,
    span: Span,
}

/// What a value with a location is.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Way {
    Input,
    /// What a stage gives to the next one.
    Output,
    /// An output of a fragment shader, whose semantic can say the render target.
    Color {
        has_target: bool,
    },
}

/// The values of one entry point.
struct Exchange<'b, 'a, P: Expanded> {
    b: &'b mut Binder<'a, P>,
    sample_rate: bool,
    has_locations: bool,
    /// How many of the values so far have a semantic that says their render target.
    targets: u32,
    depth: u32,
    count: u32,
}

/// Classes that no other entry point has to know about.
fn is_private(class: Class) -> bool {
    matches!(
        class,
        Class::Input | Class::Output | Class::HitAttribute | Class::Bind(BindClass::ShaderRecord)
    )
}

/// The type of a parameter as the source has it. Here a parameter with `out` is a pointer.
/// Where a stage puts vertices or primitives, it is the type of what is put there.
pub fn varying_type<P: Expanded>(module: &Module<P>, func: &Func<P>, i: usize) -> TypeId {
    let ty = func.body.values[func.body.params().at(i)];
    let ty = match module.types.get(ty) {
        Type::Ptr { to, .. } if func.params[i].mode != Mode::In => to,
        _ => ty,
    };
    match module.types.get(ty) {
        Type::Outlet { of, .. } => of,
        _ => ty,
    }
}

/// The parameters of one entry point, with places that count from its start.
pub fn collect<P: Expanded>(b: &mut Binder<P>, id: EntryId) -> EntryParams {
    let module = b.types.module;
    let options = b.types.options;
    let entry = &module.entries[id];
    let func = &module.funcs[entry.func];
    let is_ray = entry.stage.is_of_rays();
    let family = b.types.family();
    let set = match (options.platform.lang.is_khronos(), is_ray) {
        (true, true) => family.record(options),
        (true, false) => family.push(options),
        (false, _) => family.entry_scope(options),
    };
    let start = State {
        stage: entry.stage,
        input: true,
        output: false,
        semantic: None,
        sample: false,
        is_result: false,
        span: func.span,
    };
    let mut fields = Fields::new(set.values);
    let mut values = Exchange {
        b,
        sample_rate: false,
        has_locations: knows_locations(options),
        targets: 0,
        depth: 0,
        count: 0,
    };
    let mut order = entry.params.clone();
    if order.is_empty() {
        order.extend((0..func.params.len() as u32).map(EntryParam::Varying));
        let own = module
            .globals
            .iter()
            .filter(|(_, g)| g.entry == Some(id) && matches!(g.kind, GlobalKind::Param));
        order.extend(own.map(|(g, _)| EntryParam::Uniform(g)));
    }
    for p in &order {
        match *p {
            EntryParam::Uniform(g) => {
                let made = values.b.entry_type(g);
                let t = &values.b.types.out.types[made.id];
                let mut offsets = List::new();
                if !t.size().is_zero() {
                    let at = fields.place(crate::rules::Info::bytes(t.size(), t.align));
                    offset_mut(&mut offsets, Class::Bytes).index = at;
                }
                fields.push(VarLayout {
                    var: Var::Global(g),
                    layout: made.id,
                    offsets,
                    semantic: None,
                    is_placed: false,
                });
            }
            EntryParam::Varying(i) => {
                let p = &func.params[i as usize];
                let shared = |g: &GlobalId| module.globals[*g].exchange.is_some();
                if let Some(g) = p.variable.filter(shared) {
                    values.sample_rate |= values.b.sampled.contains(&g);
                    fields.push(VarLayout {
                        var: Var::Param(id, i),
                        ..values.b.types.out.globals[g].clone()
                    });
                    continue;
                }
                let ty = varying_type(module, func, i as usize);
                let origin = p.note.map_or(Origin::Same, |n| module.notes[n].origin);
                let is_mesh = matches!(origin, Origin::Vertices | Origin::Indices);
                let mut state = State {
                    input: p.mode != Mode::Out && !is_mesh,
                    output: matches!(p.mode, Mode::Out | Mode::InOut) || is_mesh,
                    span: p
                        .note
                        .map(|n| module.notes[n].span)
                        .filter(|s| *s != Span::NONE)
                        .unwrap_or(func.span),
                    ..start
                };
                let var = Var::Param(id, i);
                let v = values.declared(var, ty, origin, p.io.as_ref(), p.note, &mut state);
                match v {
                    Some(v) => {
                        fields.push(v);
                    }
                    None => values.invalid(p.name, state.span),
                }
            }
        }
    }

    let types = &values.b.types.out.types;
    // The hull shader gives the control points their places before those of what the patch has once.
    // The domain shader has to agree, whatever the order of its parameters.
    let of_patch = |v: &VarLayout| {
        entry.stage == Stage::Domain && types[v.layout].origin == Origin::OutputPatch
    };
    let mut order: List<usize> = (0..fields.vars.len()).collect();
    order.sort_by_key(|&k| !of_patch(&fields.vars[k]));
    let mut total = fill_gaps(&values.b.types.out.types, &mut fields.vars, &order);

    let mut result = None;
    if module.types.get(func.result) != Type::Void {
        let origin = entry.note.map_or(Origin::Same, |n| module.notes[n].origin);
        let mut state = State {
            input: false,
            output: true,
            is_result: true,
            ..start
        };
        let io = func.result_io.as_ref();
        match values.declared(
            Var::Result(id),
            func.result,
            origin,
            io,
            entry.note,
            &mut state,
        ) {
            Some(mut v) => {
                for u in &values.b.types.out.types[v.layout].uses {
                    let o = offset_mut(&mut v.offsets, u.class);
                    o.index = count_of(&total, u.class);
                    add_use(&mut total, u.class, u.count);
                }
                result = Some(v);
            }
            None => values.invalid(func.name, func.span),
        }
    }
    let sample_rate = values.sample_rate;

    total.retain(|u| !is_private(u.class));
    fields.uses = total;
    let (t, _) = fields.finish(None, Origin::Same, set);
    // Kernels on a CPU take a pointer to this struct even when it is empty.
    let has_data = !t.size().is_zero() || options.platform.lang == Lang::Interp;
    let fields = b.types.out.types.push(TypeLayout { align: 1, ..t });
    let scope = match has_data {
        true => {
            let mut t = b.types.wrap(None, fields, set, Resource::ConstantBuffer);
            t.uses.retain(|u| !is_private(u.class));
            b.types.out.types.push(t)
        }
        false => fields,
    };
    let contents = match b.types.out.types[scope].shape {
        Shape::Container { shifted, .. } => shifted,
        _ => fields,
    };
    EntryParams {
        fields,
        contents,
        scope,
        result,
        sample_rate,
    }
}

/// Gives places to what the source has not placed, in the gaps between the others. Gives what all of them take together.
fn fill_gaps(
    types: &Table<LayoutId, TypeLayout>,
    vars: &mut [VarLayout],
    order: &[usize],
) -> List<Use> {
    let mut used: Map<Class, Ranges> = Map::new();
    for v in vars.iter() {
        for u in uses_of(types, v) {
            if let Some(o) = v.offset(u.class) {
                used.get_or_insert_with(u.class, Ranges::default).add(
                    None,
                    o.index,
                    o.index + u.count,
                );
            }
        }
    }
    let mut total: List<Use> = List::new();
    for &k in order {
        let v = &mut vars[k];
        for u in uses_of(types, v) {
            let at = match v.offset(u.class) {
                Some(o) => o.index,
                None => {
                    let at = used
                        .get_or_insert_with(u.class, Ranges::default)
                        .allocate(None, u.count);
                    offset_mut(&mut v.offsets, u.class).index = at;
                    at
                }
            };
            let end = at + u.count;
            let old = count_of(&total, u.class);
            if old.is_zero() {
                add_use(&mut total, u.class, end);
            } else if let Some(t) = total.iter_mut().find(|t| t.class == u.class) {
                t.count = old.max(end);
            }
        }
    }
    total
}
/// What a variable takes, apart from bytes.
fn uses_of(types: &Table<LayoutId, TypeLayout>, v: &VarLayout) -> List<Use> {
    let uses = types[v.layout].uses.iter().copied();
    uses.filter(|u| u.class != Class::Bytes).collect()
}

/// Gives places to the variables that entry points exchange, as if one entry point had all of them as parameters.
///
/// Each keeps its place when an entry point does not use some of them, because the stage on the other side cannot know which.
pub fn variables<P: Expanded>(b: &mut Binder<P>) {
    let module = b.types.module;
    let exchanged = module.globals.iter().filter(|(_, g)| g.exchange.is_some());
    let all: List<GlobalId> = exchanged.map(|(g, _)| g).collect();
    if all.is_empty() {
        return;
    }
    let options = b.types.options;
    let places = place_variables(b, &all, knows_locations(options));
    // Direct3D counts without the locations of the source. A stage can still find the values of another one, whose names say the locations.
    let named = match options.platform.lang.is_d3d() {
        true => place_variables(b, &all, true),
        false => List::new(),
    };
    let out = &mut *b.types.out;
    for v in places {
        if let Var::Global(g) = v.var {
            out.globals[g] = v;
        }
    }
    for v in named {
        if let Var::Global(g) = v.var {
            out.named.insert(g, v);
        }
    }
}
fn place_variables<P: Expanded>(
    b: &mut Binder<P>,
    all: &[GlobalId],
    has_locations: bool,
) -> List<VarLayout> {
    let module = b.types.module;
    let mut vars = List::new();
    for &g in all {
        let global = &module.globals[g];
        let takes = |e: &&EntryPoint| {
            let params = &module.funcs[e.func].params;
            params.iter().any(|p| p.variable == Some(g))
        };
        let entries = module.entries.as_slice();
        let entry = entries.iter().find(takes).or(entries.first());
        let is_input = global.exchange == Some(Mode::In);
        let mut state = State {
            stage: entry.map_or(Stage::Vertex, |e| e.stage),
            input: is_input,
            output: !is_input,
            semantic: None,
            sample: false,
            is_result: false,
            span: global.span,
        };
        let mut values = Exchange {
            b: &mut *b,
            sample_rate: false,
            has_locations,
            targets: 0,
            depth: 0,
            count: 0,
        };
        let (io, note) = (global.io.as_ref(), global.note);
        let origin = note.map_or(Origin::Same, |n| module.notes[n].origin);
        let v = values.declared(Var::Global(g), global.ty, origin, io, note, &mut state);
        let is_sampled = values.sample_rate;
        match v {
            Some(v) => vars.push(v),
            None if has_locations == knows_locations(values.b.types.options) => {
                values.invalid(global.name, global.span);
            }
            None => {}
        }
        if is_sampled {
            b.sampled.insert(g);
        }
    }
    let order: List<usize> = (0..vars.len()).collect();
    fill_gaps(&b.types.out.types, &mut vars, &order);
    vars
}
/// Whether the numbers that the source gives to values between stages mean something for the target.
fn knows_locations(options: &Options) -> bool {
    options.has_descriptors() || options.platform.lang == Lang::Metal
}

/// Where the parameters of an entry point are.
pub enum Bound {
    /// All of them follow the buffer for their data.
    Together(List<Offset>),
    /// Each has numbers of its own, and so does the buffer.
    OneByOne(List<Offset>),
}

/// Stores the layout of an entry point.
pub fn finish<P: Expanded>(b: &mut Binder<P>, id: EntryId, e: EntryParams, bound: Bound) {
    let (offsets, are_together) = match bound {
        Bound::Together(offsets) => (offsets, true),
        Bound::OneByOne(offsets) => (offsets, false),
    };
    let types = &b.types.out.types;
    let buffer = (e.scope != e.fields).then_some(e.scope);
    let params = match &types[e.contents].shape {
        Shape::Struct(fields) => fields.clone(),
        _ => List::new(),
    };
    for p in &params {
        let Var::Global(g) = p.var else {
            continue;
        };
        let mut absolute = p.clone();
        for o in absolute.offsets.iter_mut() {
            if are_together && let Some(base) = offsets.iter().find(|b| b.class == o.class) {
                o.index += base.index;
                o.set += base.set;
            }
        }
        b.types.out.globals[g] = absolute;
    }
    let module = b.types.module;
    let own = module.funcs[module.entries[id].func].params.iter();
    let variables = own.enumerate();
    let variables = variables.filter_map(|(i, p)| Some((i as u32, p.variable?)));
    let new = b.types.out.entries.push(EntryLayout {
        variables: variables.collect(),
        scope: Scope {
            fields: e.fields,
            buffer,
            offsets,
        },
        params,
        result: e.result,
        sample_rate: e.sample_rate,
    });
    debug_assert_eq!(new, id);
}

impl<P: Expanded> Exchange<'_, '_, P> {
    fn invalid(&mut self, name: Name, span: Span) {
        let name = self.b.names.get(name);
        self.b.types.diags.push(
            Diag::error(
                39028,
                span,
                text!("'{name}' has a type that cannot be passed between stages"),
            )
            .help("add 'uniform' if the host sets it, or pass numbers, vectors, matrices and structs of them"),
        );
    }
    fn add(
        &mut self,
        ty: TypeId,
        origin: Origin,
        uses: List<crate::Use>,
        shape: Shape,
    ) -> LayoutId {
        self.b.types.out.has_handles |= origin == Origin::Handle;
        self.b.types.out.types.push(TypeLayout {
            ty: Some(ty),
            origin,
            rules: Rules::Scalar,
            uses,
            align: 1,
            shape,
        })
    }
    /// A parameter, a member or a result, with what its declaration says. `None` when the type is not allowed.
    fn declared(
        &mut self,
        var: Var,
        ty: TypeId,
        origin: Origin,
        io: Option<&Io>,
        note: Option<NoteId>,
        outer: &mut State,
    ) -> Option<VarLayout> {
        let mut state = *outer;
        if let Some(io) = io {
            if state.semantic.is_none() && !self.b.names.get(io.semantic).is_empty() {
                state.semantic = Some(Semantic {
                    name: io.semantic,
                    index: io.index,
                });
            }
            state.sample |= io.interp.sample;
        }
        let mut v = VarLayout {
            var,
            layout: self.b.types.out.scope.fields,
            offsets: List::new(),
            semantic: None,
            is_placed: false,
        };
        let targets = self.targets;
        let layout = self.value(ty, origin, &mut state, Some(&mut v.semantic));
        if outer.semantic.is_some() {
            outer.semantic = state.semantic;
        }
        v.layout = layout?;
        let has_target = self.targets != targets;
        let way = match (state.output, state.stage) {
            (false, _) => Way::Input,
            (true, Stage::Fragment) => Way::Color { has_target },
            (true, _) => Way::Output,
        };
        // Nothing but the location says the render target of a color without such a semantic, so it counts for Direct3D, too.
        let is_d3d = self.b.types.options.platform.lang.is_d3d();
        if self.has_locations || is_d3d && way == (Way::Color { has_target: false }) {
            self.chosen_location(&mut v, note, way);
        }
        Some(v)
    }
    fn chosen_location(&mut self, v: &mut VarLayout, note: Option<NoteId>, way: Way) {
        let is_color = matches!(way, Way::Color { .. });
        let Some(note) = note.map(|n| &self.b.types.module.notes[n]) else {
            return;
        };
        let location = note.place(|at| match at {
            At::Location(n) => Some(n),
            _ => None,
        });
        let index = note.place(|at| match at {
            At::Index(n) => Some(n),
            _ => None,
        });
        let word = note.word_of(|at| matches!(at, At::Index(_)));
        if let Some((_, span)) = index.filter(|_| !is_color && location.is_some()) {
            let what =
                "only the outputs of a fragment shader have a second color at their location";
            // Upstream forgets the number at an input, but writes it out at an output of another stage, which Vulkan refuses.
            let severity = match way {
                Way::Input => Severity::Warning,
                _ => Severity::Error,
            };
            let d = Diag::new(severity, BAD_INDEX, span, what);
            self.b.types.diags.push(d.help("remove the index"));
        } else if let Some((n, span)) = index.filter(|&(n, _)| n > 1) {
            let d = Diag::new(
                Severity::Error,
                BAD_INDEX,
                span,
                text!(
                    "there is no output {n} at a location, because the hardware blends with two colors at most"
                ),
            );
            let help =
                "write '[[vk::index(0)]]' for the color and '[[vk::index(1)]]' for its factor";
            self.b.types.diags.push(d.help(help));
        }
        match (location, index.filter(|_| is_color || location.is_none())) {
            (Some((at, span)), index) => {
                let mut at = Size::from(at);
                let uses = self.b.types.out.types[v.layout].uses.iter();
                let used = uses.filter(|u| matches!(u.class, Class::Input | Class::Output));
                // Two values behind the last number would get the same one. A negative number lies there, too.
                if used.into_iter().any(|u| (at + u.count).small().is_none()) {
                    let d = Diag::new(
                        Severity::Error,
                        BAD_LOCATION,
                        span,
                        "there is no such location",
                    );
                    self.b
                        .types
                        .diags
                        .push(d.help("write the number of a location, the first of which is 0"));
                    return;
                }
                let mut second = index.map_or(0, |i| i.0);
                let lang = self.b.types.options.platform.lang;
                // Outside of Vulkan a semantic comes before the location.
                let decides = way == (Way::Color { has_target: false }) && !lang.is_khronos();
                if decides && second == 1 && !at.is_zero() {
                    let what = text!(
                        "{} blends with a second color only at render target 0",
                        lang.title()
                    );
                    let place = index.map_or(Span::NONE, |i| i.1);
                    let d = Diag::error(55204, place, what);
                    self.b.types.diags.push(
                        d.help("give both colors the location 0, or write them to two targets"),
                    );
                }
                if lang.is_d3d() && is_color {
                    // It takes the second color from the next render target.
                    at += Size::from(second);
                    second = 0;
                }
                v.is_placed = true;
                for u in &self.b.types.out.types[v.layout].uses {
                    if matches!(u.class, Class::Input | Class::Output) {
                        let o = offset_mut(&mut v.offsets, u.class);
                        o.index = at;
                        o.set = second;
                    }
                }
            }
            (None, Some((_, span))) => self.b.types.diags.push(
                Diag::warning(
                    39022,
                    span,
                    "'vk::index' has no effect without 'vk::location'",
                )
                .token(word)
                .help("add '[[vk::location(...)]]' to say which location the index belongs to"),
            ),
            (None, None) => {}
        }
    }
    /// The layout of a value, whose semantic goes to `out`.
    fn value(
        &mut self,
        ty: TypeId,
        origin: Origin,
        state: &mut State,
        out: Option<&mut Option<Semantic>>,
    ) -> Option<LayoutId> {
        self.count += 1;
        if self.count > MAX_VALUES || self.depth >= MAX_DEPTH {
            if self.count <= MAX_VALUES || self.count == MAX_VALUES + 1 {
                let what = text!(
                    "an entry point that passes more than {MAX_VALUES} values, or structs nested more than {MAX_DEPTH} deep"
                );
                let help = "pass fewer values, for example an index into a buffer";
                let d = Diag::unsupported(state.span, what, help);
                self.b.types.diags.push(d);
            }
            // The rest would only repeat the message.
            self.count = MAX_VALUES + 1;
            return Some(self.add(ty, origin, List::new(), Shape::Leaf));
        }
        self.depth += 1;
        let layout = self.shaped(ty, origin, state, out);
        self.depth -= 1;
        layout
    }
    fn shaped(
        &mut self,
        ty: TypeId,
        origin: Origin,
        state: &mut State,
        mut out: Option<&mut Option<Semantic>>,
    ) -> Option<LayoutId> {
        let module = self.b.types.module;
        if origin == Origin::Stream {
            let mut inner = State {
                input: false,
                output: true,
                semantic: None,
                sample: false,
                ..*state
            };
            let vertex = self.value(ty, Origin::Same, &mut inner, None)?;
            let uses = self.b.types.out.types[vertex].uses.clone();
            return Some(self.add(ty, origin, uses, Shape::Stream { vertex }));
        }
        if let Some(layout) = self.ray(ty, origin, state) {
            return Some(layout);
        }
        if let Some(s) = &mut out
            && state.semantic.is_some()
        {
            **s = state.semantic;
        }
        match module.types.get(ty) {
            Type::Scalar(_) => {
                let shape = match origin {
                    Origin::Vector1 => Shape::Vector { stride: 0 },
                    _ => Shape::Leaf,
                };
                Some(self.simple(ty, origin, state, 1, shape))
            }
            Type::Vector(..) => {
                let locations = module.types.locations(ty);
                Some(self.simple(ty, origin, state, locations, Shape::Vector { stride: 0 }))
            }
            Type::Matrix {
                rows, cols, major, ..
            } => {
                let lines = match major {
                    Major::Row => rows,
                    Major::Column => cols,
                } as u32;
                let shape = Shape::Matrix { stride: 0, lines };
                Some(self.simple(ty, origin, state, module.types.locations(ty), shape))
            }
            Type::Ptr { to, space } => {
                let layout = self.simple(ty, origin, state, 1, Shape::Pointer(to, space));
                let set = self.b.types.family().pointee(space, self.b.types.options);
                self.b.types.span = state.span;
                self.b.types.layout(to, origin, set);
                Some(layout)
            }
            Type::Array { elem, len, .. } => self.array(ty, elem, len, origin, state, out),
            Type::LateArray { elem, .. } | Type::RuntimeArray { elem, .. } => {
                self.array(ty, elem, 0, origin, state, out)
            }
            Type::Struct(id) => Some(self.structure(ty, id, state)),
            // The graph hands them over, so they have no place among the values of the stage.
            Type::Node { .. } => Some(self.add(ty, origin, List::new(), Shape::Leaf)),
            _ => None,
        }
    }
    /// Payloads and attributes of ray tracing, which have classes of their own.
    fn ray(&mut self, ty: TypeId, origin: Origin, state: &State) -> Option<LayoutId> {
        let class = match (state.stage, state.output) {
            (Stage::AnyHit | Stage::ClosestHit | Stage::Miss, true) => Some(Class::RayPayload),
            (Stage::Callable, true) => Some(Class::CallablePayload),
            (Stage::AnyHit | Stage::ClosestHit, false) => Some(Class::HitAttribute),
            (Stage::Intersection | Stage::RayGeneration, _)
            | (Stage::Miss | Stage::Callable, _) => None,
            _ => return None,
        };
        let stage = state.stage.name();
        let Some(class) = class else {
            let d = if state.is_result {
                let what = text!("{} cannot return a value", state.stage.title());
                Diag::error(39017, state.span, what)
                    .here("no stage receives its result")
                    .help("write it into a buffer, such as an 'RWStructuredBuffer'")
            } else {
                let (code, word) = match state.output {
                    true => (39017, "out"),
                    false => (39018, "in"),
                };
                let what = text!("the {stage} stage has no '{word}' parameters");
                Diag::error(code, state.span, what)
                    .help("remove the parameter, or add 'uniform' if the host sets it")
            };
            self.b.types.diags.push(d);
            return None;
        };
        if self.b.types.module.has_resource(ty) {
            // The caller reports what no stage can pass on.
            return None;
        }
        let options = self.b.types.options;
        if matches!(options.platform.lang, Lang::Metal | Lang::Interp) {
            self.b.types.diags.push(
                Diag::error(
                    39032,
                    state.span,
                    text!("the target has no parameters for the {stage} stage"),
                )
                .help("compile this entry point for SPIR-V or Direct3D"),
            );
            return None;
        }
        let set = RuleSet {
            values: Values::Slots(class),
            ..self.b.types.family().constant(Rules::Target, options)
        };
        self.b.types.span = state.span;
        Some(self.b.types.layout(ty, origin, set).id)
    }
    /// One value that is not taken apart.
    fn simple(
        &mut self,
        ty: TypeId,
        origin: Origin,
        state: &mut State,
        locations: u32,
        shape: Shape,
    ) -> LayoutId {
        let (mut input, mut output) = (state.input, state.output);
        let mut sample = state.sample;
        let lang = self.b.types.options.platform.lang;
        if let Some(semantic) = state.semantic {
            let name = self.b.names.get(semantic.name);
            let is = |s: &str| name.eq_ignore_ascii_case(s);
            let is_system = name
                .get(..3)
                .is_some_and(|p| p.eq_ignore_ascii_case("sv_") || p.eq_ignore_ascii_case("nv_"));
            if is_system {
                let is_fragment = state.stage == Stage::Fragment;
                // Upstream knows this only for SPIR-V, and writes a place in GLSL and WGSL that the hardware has not got.
                let is_instance = matches!(lang, Lang::Spirv | Lang::Glsl | Lang::Wgsl)
                    && is("sv_instanceid")
                    && (state.input && is_fragment || state.output && state.stage == Stage::Vertex);
                if state.output && is_fragment && is("sv_target") {
                    input = false;
                    self.targets += 1;
                    self.take_target(state, !matches!(shape, Shape::Matrix { .. }) as u32);
                } else if !is_instance {
                    // The hardware has its own place for these.
                    (input, output) = (false, false);
                    sample |= is("sv_sampleindex") || is("sv_vulkansampleposition");
                }
            }
        }
        if sample && state.input && state.stage == Stage::Fragment {
            self.sample_rate = true;
        }
        // Upstream gives every row of a matrix the same semantic index, so what follows does not move either.
        if !matches!(shape, Shape::Matrix { .. })
            && let Some(s) = &mut state.semantic
        {
            s.index = s.index.saturating_add(1);
        }
        let mut uses = List::new();
        for (class, is_used) in [(Class::Input, input), (Class::Output, output)] {
            if is_used {
                add_use(&mut uses, class, Size::from(locations));
            }
        }
        self.add(ty, origin, uses, shape)
    }
    /// Render targets and writable resources share their numbers up to shader model 5.0.
    fn take_target(&mut self, state: &State, count: u32) {
        let p = self.b.types.options.platform;
        if !p.lang.is_d3d() || p.version > (5, 0) {
            return;
        }
        if let Some(s) = state.semantic {
            let at = Size::from(s.index);
            self.b.take(
                Class::Bind(BindClass::UnorderedRegister),
                at,
                at + Size::from(count),
            );
        }
    }
    fn array(
        &mut self,
        ty: TypeId,
        elem: TypeId,
        len: u32,
        origin: Origin,
        state: &mut State,
        out: Option<&mut Option<Semantic>>,
    ) -> Option<LayoutId> {
        // The containers of the stages count as one value, because the stage decides how many there are.
        let (inside, count) = match origin {
            Origin::InputPatch | Origin::OutputPatch | Origin::Vertices | Origin::Indices => {
                (Origin::Same, 1)
            }
            _ => (origin, len),
        };
        let first = state.semantic;
        let elem = self.value(elem, inside, state, out)?;
        if let (Some(a), Some(b)) = (first, &mut state.semantic)
            && count > 1
        {
            let step = b.index - a.index;
            let rest = step.saturating_mul(count - 1);
            let is_target = state.output
                && state.stage == Stage::Fragment
                && self.b.names.get(b.name).eq_ignore_ascii_case("sv_target");
            b.index = b.index.saturating_add(rest);
            if is_target && rest > 0 {
                let mut from = *state;
                from.semantic = Some(Semantic {
                    index: a.index.saturating_add(step),
                    ..a
                });
                self.take_target(&from, rest);
            }
        }
        let has_places =
            !(origin == Origin::Indices && self.b.types.options.platform.lang.is_khronos());
        let mut uses = List::new();
        if has_places {
            for u in &self.b.types.out.types[elem].uses {
                add_use(&mut uses, u.class, u.count * Size::from(count));
            }
        }
        Some(self.add(ty, origin, uses, Shape::Array { elem, stride: 0 }))
    }
    fn structure(&mut self, ty: TypeId, id: StructId, state: &mut State) -> LayoutId {
        let module = self.b.types.module;
        let mut fields = List::new();
        let mut uses = List::new();
        let (mut chosen, mut counted) = (None, None);
        for (i, f) in module.structs[id].fields.iter().enumerate() {
            let note = f.note.map(|n| &module.notes[n]);
            let origin = note.map_or(Origin::Same, |n| n.origin);
            let span = note.map(|n| n.span).filter(|s| *s != Span::NONE);
            let var = Var::Field(id, i as u32);
            let Some(mut v) = self.declared(var, f.ty, origin, f.io.as_ref(), f.note, state) else {
                self.invalid(f.name, span.unwrap_or(state.span));
                let layout = self.add(f.ty, origin, List::new(), Shape::Leaf);
                fields.push(VarLayout {
                    var,
                    layout,
                    offsets: List::new(),
                    semantic: None,
                    is_placed: false,
                });
                continue;
            };
            for u in &self.b.types.out.types[v.layout].uses {
                let at = count_of(&uses, u.class);
                let end = match v.offset(u.class) {
                    Some(o) => {
                        chosen = chosen.or(Some((f.name, span)));
                        at.max(o.index + u.count)
                    }
                    None => {
                        counted = counted.or(Some((f.name, span)));
                        offset_mut(&mut v.offsets, u.class).index = at;
                        at + u.count
                    }
                };
                match uses
                    .iter_mut()
                    .find(|t: &&mut crate::Use| t.class == u.class)
                {
                    Some(t) => t.count = end,
                    None => add_use(&mut uses, u.class, end),
                }
            }
            fields.push(v);
        }
        if let (Some((chosen, at)), Some((counted, span))) = (chosen, counted) {
            let (a, b) = (self.b.names.get(counted), self.b.names.get(chosen));
            let mut d = Diag::error(
                39023,
                span.unwrap_or(state.span),
                text!("'{a}' has no location, but '{b}' in the same struct has one"),
            )
            .help("give a location to all members or to none");
            if let Some(at) = at {
                d = d.label(at, text!("'{b}' has a location"));
            }
            self.b.types.diags.push(d);
        }
        self.add(ty, Origin::Same, uses, Shape::Struct(fields))
    }
}
