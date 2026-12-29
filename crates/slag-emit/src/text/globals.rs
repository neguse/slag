//! Resources and other things outside of functions.
//!
//! MSL has no global variables. There a function gets everything it uses from its caller, and an entry point from the host.
//! The parameters for this are not in the IR. They are found here, and every function calls them by the same names.

use super::blocks::HOLE;
use super::expr::Expr;
use super::memory::{Abi, Stored};
use super::plan::all_insts;
use super::types::kind_name;
use super::{Emitter, Kind};
use crate::Length;
use crate::formats::named_format;
use crate::limits::BEYOND;
use slag_base::{Diag, List, Set, Table, Text, text};
use slag_ir::*;

/// Something that a function needs from the entry point, besides its parameters.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub enum Hidden {
    Global(GlobalId),
    /// An argument buffer of Metal, which has several globals.
    Block(u32),
    System(System),
}

/// How the functions of the output use a resource, as far as its declaration depends on it.
#[derive(Clone, Copy, Default)]
pub struct Traits {
    /// Compared with a reference value.
    pub compare: bool,
    pub reads: bool,
    pub writes: bool,
    /// The elements are used by atomic instructions.
    pub atomic: bool,
}

impl Traits {
    pub fn or(self, o: Traits) -> Traits {
        Traits {
            compare: self.compare || o.compare,
            reads: self.reads || o.reads,
            writes: self.writes || o.writes,
            atomic: self.atomic || o.atomic,
        }
    }
}

impl Emitter<'_> {
    /// The functions that the entry points need, each after those it calls.
    pub fn call_order(&mut self, entries: &[EntryId]) -> Option<List<FuncId>> {
        #[derive(Clone, Copy, PartialEq)]
        enum State {
            New,
            Open,
            Done,
        }
        let m = self.m;
        let mut state: Table<FuncId, State> = Table::new();
        state.resize(m.funcs.len(), State::New);
        let mut order = List::new();
        let entries = entries.iter().map(|&e| {
            let entry = &m.entries[e];
            [Some(entry.func), entry.setup.patch]
        });
        let exports = self.exports().map(|(f, _)| [Some(f), None]);
        for start in entries.chain(exports) {
            let mut open: List<(FuncId, List<FuncId>)> = List::new();
            let calls = |f: FuncId| -> List<FuncId> {
                let body = &m.funcs[f].body;
                let mut c: List<FuncId> = all_insts(body)
                    .iter()
                    .filter(|&&i| body.insts[i].op == Op::Call)
                    .map(|&i| FuncId(body.insts[i].data))
                    .collect();
                // The last one is taken first.
                c.reverse();
                c
            };
            for first in start.into_iter().flatten() {
                if state[first] == State::New {
                    state[first] = State::Open;
                    open.push((first, calls(first)));
                }
            }
            while let Some((f, rest)) = open.last_mut() {
                match rest.pop() {
                    Some(next) => match state[next] {
                        State::Done => {}
                        State::New => {
                            state[next] = State::Open;
                            open.push((next, calls(next)));
                        }
                        State::Open => {
                            self.span = m.funcs[next].span;
                            let name = self.names.get(m.funcs[next].name);
                            let message = text!("recursion detected in call to '{name}'");
                            self.lacks(55201, message, "use a loop instead".into());
                            return None;
                        }
                    },
                    None => {
                        state[*f] = State::Done;
                        order.push(*f);
                        open.pop();
                    }
                }
            }
        }
        Some(order)
    }

    /// Reads all functions once and notes what declarations depend on.
    pub fn survey(&mut self, order: &[FuncId], entries: &[EntryId]) {
        let m = self.m;
        // Callers come after what they call, so going backwards the stages of a function are complete.
        for &f in order.iter().rev() {
            let mask = self.stages.get(&f).copied().unwrap_or(0);
            let body = &m.funcs[f].body;
            let defs = body.definitions();
            for i in all_insts(body) {
                if body.insts[i].op == Op::Call {
                    let callee = FuncId(body.insts[i].data);
                    *self.stages.get_or_insert_with(callee, || 0) |= mask;
                    for (k, &a) in body.args(i).iter().enumerate() {
                        self.note_lent(f, body, &defs, a, (callee, k as u32));
                    }
                }
            }
        }
        for &f in order {
            let body = &m.funcs[f].body;
            let defs = body.definitions();
            let mut hidden: Set<Hidden> = Set::new();
            let mut effect = Effect::Pure;
            for g in self.kept_params(f, entries) {
                self.used.insert(g);
                if self.is_hidden(g) {
                    let root = self.roots.get(&g);
                    hidden.insert(root.map_or(Hidden::Global(g), |&k| Hidden::Block(k)));
                }
            }
            for i in all_insts(body) {
                let inst = &body.insts[i];
                for a in body.args(i) {
                    if let Some(c) = a.as_const::<ConstId>()
                        && let Const::Global(g) = *m.consts.get(c)
                    {
                        self.used.insert(g);
                        if self.is_hidden(g) {
                            let root = self.roots.get(&g);
                            hidden.insert(root.map_or(Hidden::Global(g), |&k| Hidden::Block(k)));
                        }
                    }
                }
                match inst.op {
                    Op::SystemValue => {
                        let s = System::ALL[inst.data as usize % System::ALL.len()];
                        self.note_system(s, &mut hidden);
                    }
                    Op::Wave => {
                        match Wave::from_bits(inst.data) {
                            Wave::LaneCount => self.note_system(System::WaveLaneCount, &mut hidden),
                            Wave::LaneIndex => self.note_system(System::WaveLaneIndex, &mut hidden),
                            Wave::QuadReadX | Wave::QuadReadY | Wave::QuadReadDiagonal
                                if self.lang == Lang::Metal =>
                            {
                                self.note_system(System::QuadLaneIndex, &mut hidden);
                            }
                            _ => {}
                        };
                    }
                    Op::Call => {
                        let callee = FuncId(inst.data);
                        for &h in self.hidden.get(&callee).into_iter().flatten() {
                            hidden.insert(h);
                        }
                    }
                    Op::Native | Op::NativeRead | Op::Header => {
                        self.survey_native(body, &defs, i);
                    }
                    Op::Atomic if self.lang == Lang::Wgsl => {
                        self.note_atomic(body, &defs, body.args(i)[0]);
                    }
                    Op::Ddx | Op::Ddy | Op::Fwidth | Op::TexSample | Op::TexLod
                        if self.lang == Lang::Wgsl =>
                    {
                        let s = Sample::from_bits(inst.data);
                        if inst.op != Op::TexSample
                            || matches!(s.level, Level::Implicit | Level::Bias)
                        {
                            // HLSL allows these where only some pixels of a quad arrive. WGSL does so on request.
                            self.head("diagnostic(off, derivative_uniformity);");
                        }
                    }
                    _ => {}
                }
                if self.lang == Lang::Metal && inst.is_precise() {
                    self.head("#pragma METAL fp contract(off)");
                }
                self.note_texture(body, &defs, i);
                effect = strongest(effect, self.outer_effect(body, &defs, i));
            }
            let mut hidden: List<Hidden> = hidden.iter().copied().collect();
            // What the hardware provides, then resources in the order of the source.
            hidden.sort_by_key(|h| match h {
                Hidden::System(s) => (0, *s as u32),
                Hidden::Global(g) => (1, g.0),
                Hidden::Block(k) => (1, self.blocks[*k as usize].first.0),
            });
            self.hidden.insert(f, hidden);
            self.effects.insert(f, effect);
        }
        self.find_atomic_structs();
        self.share_traits();
        // Declarations keep the order of the source, whatever order the functions use them in.
        for (g, _) in m.globals.iter() {
            if self.used.contains(&g) && !self.is_hidden(g) && !self.taken.contains(&g) {
                self.global_name(g);
            }
        }
    }
    /// Notes what kind of buffer a call gives a function to read or write.
    fn note_lent(
        &mut self,
        f: FuncId,
        body: &Body<Target>,
        defs: &Table<ValueId, Option<InstId>>,
        arg: Val,
        to: (FuncId, u32),
    ) {
        if !matches!(
            self.val_type(body, arg),
            Type::Ptr {
                space: Space::Storage,
                ..
            }
        ) {
            return;
        }
        let mut v = arg;
        let writes = loop {
            let Some(id) = v.as_value() else { return };
            let Some(d) = defs[id] else {
                let k = body.params().iter().position(|p| p == id).unwrap_or(0);
                break self.lent.get(&(f, k as u32)).copied().unwrap_or(true);
            };
            let Some(&a) = body.args(d).first() else {
                return;
            };
            match self.val_type(body, a) {
                Type::StructuredBuffer { access, .. } | Type::ByteBuffer { access } => {
                    break access.writes();
                }
                _ => v = a,
            }
        };
        if self.lent.insert(to, writes).is_some_and(|w| w != writes) {
            self.unsupported("a function that gets places in buffers of both kinds, those that can be written and those that cannot,");
        }
    }
    fn note_system(&self, s: System, hidden: &mut Set<Hidden>) {
        let known = match self.lang {
            Lang::Glsl => true,
            Lang::Hlsl => matches!(s, System::WaveLaneCount | System::WaveLaneIndex),
            _ => false,
        };
        if !known {
            hidden.insert(Hidden::System(s));
        }
    }
    /// What an instruction does that the caller of the function can notice.
    fn outer_effect(
        &self,
        body: &Body<Target>,
        defs: &Table<ValueId, Option<InstId>>,
        i: InstId,
    ) -> Effect {
        let local = |v: Val| {
            let mut v = v;
            while let Some(d) = v.as_value().and_then(|v| defs[v]) {
                match body.insts[d].op {
                    Op::Var => return true,
                    Op::FieldPtr | Op::ElemPtr => v = body.args(d)[0],
                    _ => return false,
                }
            }
            false
        };
        match body.insts[i].op {
            Op::Var => Effect::Pure,
            Op::Load | Op::Store | Op::StoreSwizzle if local(body.args(i)[0]) => Effect::Pure,
            op if op.effect() == Effect::Control => Effect::Pure,
            _ => self.effect(body, i),
        }
    }
    /// Marks what an atomic instruction changes. WGSL has a type of its own for that.
    pub fn note_atomic(
        &mut self,
        body: &Body<Target>,
        defs: &Table<ValueId, Option<InstId>>,
        place: Val,
    ) {
        let mut v = place;
        loop {
            if let Some(c) = v.as_const::<ConstId>() {
                if let Const::Global(g) = *self.m.consts.get(c) {
                    self.traits.get_or_insert_with(g, Traits::default).atomic = true;
                }
                return;
            }
            let Some(d) = v.as_value().and_then(|v| defs[v]) else {
                // The place belongs to the caller, whose declaration would have to be atomic as well.
                self.unsupported("atomic instructions on a parameter in WGSL");
                return;
            };
            let arg = body.args(d).first().copied();
            match (body.insts[d].op, arg) {
                (Op::ElemPtr, Some(a)) => {
                    if let Type::Ptr { to, .. } = self.val_type(body, a)
                        && matches!(self.m.ty(to), Type::Vector(..))
                    {
                        let help = "declare the components as an array of numbers";
                        self.absent("atomic instructions on a component of a vector", help);
                        return;
                    }
                    v = a;
                }
                (Op::FieldPtr, Some(a)) => {
                    if let Type::Ptr { to, .. } = self.val_type(body, a)
                        && let Type::Struct(s) = self.m.ty(to)
                    {
                        self.atomic_fields.insert((s, body.insts[d].data));
                    }
                    return;
                }
                (Op::BufPtr | Op::BytePtr, Some(a)) => {
                    if let Some(g) = self.resource_of(body, defs, a) {
                        self.traits.get_or_insert_with(g, Traits::default).atomic = true;
                    }
                    return;
                }
                _ => return,
            }
        }
    }
    fn note_texture(
        &mut self,
        body: &Body<Target>,
        defs: &Table<ValueId, Option<InstId>>,
        i: InstId,
    ) {
        let op = body.insts[i].op;
        if !matches!(
            op,
            Op::TexSample | Op::TexGather | Op::TexLoad | Op::TexStore | Op::TexAtomic
        ) {
            return;
        }
        let Some(g) = self.resource_of(body, defs, body.args(i)[0]) else {
            return;
        };
        let t = self.traits.get_or_insert_with(g, Traits::default);
        t.compare |= matches!(op, Op::TexSample | Op::TexGather)
            && Sample::from_bits(body.insts[i].data).compare;
        t.reads |= matches!(op, Op::TexLoad | Op::TexAtomic);
        t.writes |= matches!(op, Op::TexStore | Op::TexAtomic);
        t.atomic |= op == Op::TexAtomic;
    }
    /// The global that a resource was loaded from.
    pub fn resource_of(
        &self,
        body: &Body<Target>,
        defs: &Table<ValueId, Option<InstId>>,
        v: Val,
    ) -> Option<GlobalId> {
        let mut v = v;
        loop {
            if let Some(c) = v.as_const::<ConstId>() {
                return match *self.m.consts.get(c) {
                    Const::Global(g) => Some(g),
                    _ => None,
                };
            }
            let d = defs[v.as_value()?]?;
            if !matches!(body.insts[d].op, Op::Load | Op::ElemPtr) {
                return None;
            }
            v = body.args(d)[0];
        }
    }
    pub fn traits_of(&self, body: &Body<Target>, v: Val) -> Traits {
        self.resource_of(body, &self.frame.plan.defs, v)
            .and_then(|g| self.traits.get(&g).copied())
            .unwrap_or_default()
    }

    /// Whether functions get the global as a parameter.
    pub fn is_hidden(&self, g: GlobalId) -> bool {
        self.lang == Lang::Metal
            && !matches!(
                self.m.globals[g].kind,
                GlobalKind::Const | GlobalKind::Specialization(_)
            )
    }

    /// The place of a global, which is declared when it is first asked for.
    pub fn global(&mut self, g: GlobalId) -> Expr {
        if let Some(e) = self.frame.hidden.get(&Hidden::Global(g)) {
            return e.clone();
        }
        self.global_name(g)
    }
    pub fn global_name(&mut self, g: GlobalId) -> Expr {
        if let Some(e) = self.globals.get(&g) {
            return e.clone();
        }
        let m = self.m;
        let global = &m.globals[g];
        let span = core::mem::replace(&mut self.span, global.span);
        let e = match global.kind {
            GlobalKind::Input | GlobalKind::Output => self.varying(global),
            GlobalKind::Heap if self.lang == Lang::Hlsl => self.heap_hlsl(global.ty),
            GlobalKind::Param | GlobalKind::Heap => self.param(g),
            _ => self.variable(g),
        };
        self.span = span;
        self.globals.insert(g, e.clone());
        e
    }
    fn name_of(&mut self, g: GlobalId) -> Text {
        if let Some(name) = self.kept.get(&g) {
            return name.clone();
        }
        let global = &self.m.globals[g];
        let hint = self.names.get(global.name);
        // Those of the parts of a struct are no names of the source.
        let is_awaited = self.options.keeps_names && global.kind == GlobalKind::Param;
        match is_awaited && !hint.contains('.') {
            true => self.rename(Kind::Param, global.span, hint),
            false => self.namer.fresh(hint),
        }
    }

    /// Variables and constants that the host does not provide.
    fn variable(&mut self, g: GlobalId) -> Expr {
        let m = self.m;
        let global = &m.globals[g];
        let name = self.name_of(g);
        let e = Expr::atom(name.clone());
        if self.is_hidden(g) {
            return e;
        }
        let is_late = self.lang == Lang::Glsl && self.is_late(global.ty);
        let init = match global.init {
            Some(c) if is_late || self.is_many_zeros(c) => self.late_init(c),
            init => init.map(|c| {
                let e = self.constant(c);
                let text = self.as_value(&e, global.ty);
                Expr { text, ..e }
            }),
        };
        let traits = self.traits.get(&g).copied().unwrap_or_default();
        let how = Stored {
            abi: if global.kind == GlobalKind::Shared && self.lang == Lang::Wgsl {
                Abi::Shared
            } else {
                Abi::Value
            },
            atomic: traits.atomic,
            ..Stored::default()
        };
        // Compilers of GLSL crash on a constant struct whose array has a length that the host sets.
        if let (GlobalKind::Const, Some(c), Some(init), false) =
            (global.kind, global.init, &init, is_late)
        {
            self.declare_constant(c, global.ty, &name, init);
            return e;
        }
        let d = self.declare(global.ty, &name, how);
        let init = init.map(|i| text!(" = {}", i.text)).unwrap_or_default();
        let exchanged = match self.lang {
            Lang::Glsl => self.exchanged(g),
            _ => None,
        };
        let line = match (global.kind, self.lang) {
            _ if exchanged.is_some() => text!("{}{d};", exchanged.unwrap_or_default()),
            (GlobalKind::Shared, Lang::Wgsl) => text!("var<workgroup> {d};"),
            (GlobalKind::Shared, Lang::Hlsl) => text!("groupshared {d};"),
            (GlobalKind::Shared, _) => text!("shared {d};"),
            (GlobalKind::Specialization(n), Lang::Metal) => {
                // MSL gives such a constant no value of its own. A second one chooses between the two.
                let asked = self
                    .namer
                    .fresh(&text!("fc_{}", self.names.get(global.name)));
                let ty = self.type_name(global.ty);
                text!(
                    "constant {ty} {asked} [[function_constant({n})]];\nconstant {ty} {name} = is_function_constant_defined({asked}) ? {asked} : {};",
                    init.strip_prefix(" = ").unwrap_or("0")
                )
            }
            (GlobalKind::Specialization(n), Lang::Wgsl) => text!("@id({n}) override {d}{init};"),
            (GlobalKind::Specialization(n), Lang::Hlsl) => {
                text!("[[vk::constant_id({n})]] const {d}{init};")
            }
            (GlobalKind::Specialization(n), _) => {
                text!("layout(constant_id = {n})\nconst {d}{init};")
            }
            (_, Lang::Wgsl) => text!("var<private> {d}{init};"),
            (_, Lang::Hlsl) => text!("static {d}{init};"),
            _ => text!("{d}{init};"),
        };
        self.decls.push_str(&text!("{line}\n\n"));
        e.stored(how)
    }

    fn binding(&mut self, g: GlobalId, class: BindClass) -> Option<Binding> {
        let global = &self.m.globals[g];
        let found = global.bindings.iter().find(|b| b.class == class).copied();
        if found.is_none() {
            self.unsupported(format_args!(
                "a parameter without a {} binding in {}",
                class.name(),
                self.lang.title()
            ));
        }
        found
    }
    fn is_push(&self, g: GlobalId) -> bool {
        self.m.globals[g]
            .bindings
            .iter()
            .any(|b| b.class == BindClass::PushConstant)
    }

    /// A parameter that the host provides. In MSL this only finds its name.
    fn param(&mut self, g: GlobalId) -> Expr {
        let m = self.m;
        let name = self.name_of(g);
        let (one, len) = self.resource_array(m.globals[g].ty);
        if !one.is_resource() {
            self.unsupported("a parameter that is neither a resource nor in a buffer");
            return Expr::atom(name);
        }
        let e = Expr::atom(name.clone());
        match self.lang {
            Lang::Metal if len == Some(Length::Open) => self.lacks_length(g),
            Lang::Metal => {}
            Lang::Wgsl => self.param_wgsl(g, one, len, &name),
            Lang::Hlsl => self.param_hlsl(g, one, len, &name),
            _ => self.param_glsl(g, one, len, &name),
        }
        e
    }

    /// `type name` for a parameter of an exported function that is a resource.
    ///
    /// The code of the function names the global, and gets this parameter for it.
    pub fn taken_param(&mut self, g: GlobalId) -> Text {
        let global = &self.m.globals[g];
        let span = core::mem::replace(&mut self.span, global.span);
        let name = self.name_of(g);
        let (one, len) = self.resource_array(global.ty);
        let mut place = Expr::atom(name.clone());
        let text = match self.lang {
            Lang::Metal => text!("{} {name}", self.param_type_metal(g)),
            Lang::Wgsl => match self.stored_wgsl(g, one) {
                ("", ty) => text!("{name} : {ty}"),
                (space, ty) => {
                    self.head("requires unrestricted_pointer_parameters;");
                    place = Expr::deref(&place);
                    let (space, access) = space.split_at(space.find(',').unwrap_or(space.len()));
                    text!("{name} : ptr<{space}, {ty}{access}>")
                }
            },
            _ => {
                let dims = match len {
                    Some(Length::Known(n)) => text!("[{}]", self.array_len(n)),
                    _ => Text::new(),
                };
                let ty = match one {
                    Type::ConstantBuffer { elem, .. } | Type::ParameterBlock { elem, .. } => {
                        let how = self.target_stored(one, Traits::default());
                        text!("ConstantBuffer<{}>", self.content_hlsl(elem, how))
                    }
                    t => self.resource_type(t, Some(g)),
                };
                if self.lang == Lang::Hlsl && len.is_some() && matches!(one, Type::Sampler { .. }) {
                    // DXC knows the size of this type only after one use of it that is no array.
                    let line = text!("struct {ty}_known\n{{\n    {ty} one;\n}};\n\n");
                    if !self.decls.contains(&*line) {
                        self.decls.push_str(&line);
                    }
                }
                text!("{}{ty} {name}{dims}", self.memory_of_taken(g, one))
            }
        };
        self.span = span;
        self.globals.insert(g, place);
        text
    }
    /// The words about the memory of such a parameter, which a caller has to have as well.
    fn memory_of_taken(&mut self, g: GlobalId, t: Type) -> Text {
        let global = &self.m.globals[g];
        match (self.lang, t) {
            (Lang::Hlsl, _) if global.coherent => "globallycoherent ".into(),
            (Lang::Glsl, Type::Texture(tex)) if tex.is_storage() => {
                let traits = self.traits.get(&g).copied().unwrap_or_default();
                if traits.atomic {
                    let name = self.names.get(global.name);
                    let what = text!(
                        "a function in GLSL cannot do atomic operations on the image '{name}' that it takes"
                    );
                    let why = "only a declaration outside of functions can say the format, which these need";
                    let help = text!("declare '{name}' outside of the function");
                    let d = Diag::error(BEYOND, global.span, what).here(why).help(help);
                    self.diags.push(d);
                }
                if traits.reads {
                    // No parameter has a format. So the image of a caller must not have one either, and that needs this.
                    self.extension("GL_EXT_shader_image_load_formatted");
                }
                let access = match (traits.reads, traits.writes) {
                    (false, true) => Access::Write,
                    (true, false) => Access::Read,
                    _ => Access::ReadWrite,
                };
                let (shared, q) = self.memory_glsl(g, access);
                text!("{shared}{q}")
            }
            _ => Text::new(),
        }
    }

    /// Reports an array of resources without a length. An argument buffer could hold one, but the host has been told that there is none.
    fn lacks_length(&mut self, g: GlobalId) {
        let global = &self.m.globals[g];
        let name = self.names.get(global.name);
        let what = text!("Metal needs to know how many resources there are in '{name}'");
        let help = "write a length between the brackets, or let the program find the resources by 'DescriptorHandle'";
        self.diags
            .push(Diag::error(56019, global.span, what).help(help));
    }

    /// A resource, and the length if it is an array of resources, which is declared like one resource.
    fn resource_array(&self, t: TypeId) -> (Type, Option<Length>) {
        let t = self.m.ty(t);
        match Length::of(t) {
            Some((elem, len)) => (self.m.ty(elem), Some(len)),
            None => (t, None),
        }
    }

    /// How the target of a buffer is stored.
    pub fn target_stored(&mut self, t: Type, traits: Traits) -> Stored {
        let mut how = match t {
            Type::ConstantBuffer { elem, rules } | Type::ParameterBlock { elem, rules } => {
                self.buffer_element(elem, rules, true)
            }
            Type::StructuredBuffer { elem, rules, .. } => self.buffer_element(elem, rules, false),
            _ => Stored::default(),
        };
        how.atomic = traits.atomic && self.lang == Lang::Wgsl;
        how
    }

    /// Where a resource lies in WGSL, which is nothing for textures and samplers, and the type of what is there.
    fn stored_wgsl(&mut self, g: GlobalId, t: Type) -> (&'static str, Text) {
        let traits = self.traits.get(&g).copied().unwrap_or_default();
        let how = self.target_stored(t, traits);
        match t {
            Type::ConstantBuffer { elem, .. } | Type::ParameterBlock { elem, .. } => {
                ("uniform", self.type_as(elem, how))
            }
            Type::StructuredBuffer { elem, access, .. } => {
                if matches!(access, Access::Append | Access::Consume) {
                    self.unsupported(format_args!("{} buffers in WGSL", access.name()));
                }
                let ty = self.type_as(elem, how);
                (storage_space(access), text!("array<{ty}>"))
            }
            Type::ByteBuffer { access } => {
                let elem = if traits.atomic { "atomic<u32>" } else { "u32" };
                (storage_space(access), text!("array<{elem}>"))
            }
            t => ("", self.resource_type(t, Some(g))),
        }
    }
    fn param_wgsl(&mut self, g: GlobalId, t: Type, len: Option<Length>, name: &str) {
        let (space, ty) = self.stored_wgsl(g, t);
        if self.is_push(g) {
            self.head("requires immediate_address_space;");
            self.decls
                .push_str(&text!("var<immediate> {name} : {ty};\n\n"));
            return;
        }
        let space = match space {
            "" => Text::new(),
            _ => text!("<{space}>"),
        };
        let ty = match (t, len) {
            (_, None) => ty,
            // An array takes one binding, so the host gives one buffer in which the blocks follow each other.
            (Type::ConstantBuffer { elem, .. }, Some(Length::Known(n)))
                if self.starts_rows(elem) =>
            {
                text!("array<{ty}, i32({n})>")
            }
            (Type::Texture(_) | Type::Sampler { .. }, Some(Length::Known(n))) => {
                text!("binding_array<{ty}, i32({n})>")
            }
            (Type::Texture(_) | Type::Sampler { .. }, Some(Length::Open)) => {
                text!("binding_array<{ty}>")
            }
            _ => {
                let message = "array of resource types not supported in WGSL";
                let help = "use one buffer, and choose a part of it by an index";
                self.span = self.m.globals[g].span;
                self.lacks(56105, message.into(), help.into());
                return;
            }
        };
        if let Some(b) = self.binding(g, BindClass::Descriptor) {
            self.decls.push_str(&text!(
                "@binding({}) @group({}) var{space} {name} : {ty};\n\n",
                b.index,
                b.set
            ));
        }
    }

    /// Whether the elements of an array of this type begin at multiples of 16 bytes, as WGSL wants it in constant buffers.
    fn starts_rows(&self, t: TypeId) -> bool {
        match self.m.ty(t) {
            // The first field of such a struct says so.
            Type::Struct(_) => true,
            Type::Vector(s, n) => s.bits() * n as u32 > 64,
            _ => false,
        }
    }

    /// A heap of Direct3D, whose elements get their type where they are used. Nothing declares it.
    fn heap_hlsl(&mut self, t: TypeId) -> Expr {
        let (one, _) = self.resource_array(t);
        let ty = self.resource_type(one, None);
        let heap = match one {
            Type::Sampler { .. } => "SamplerDescriptorHeap",
            _ => "ResourceDescriptorHeap",
        };
        Expr::atom(text!("{ty}({heap}[{HOLE}])"))
    }

    /// Whether HLSL declares a constant buffer by the type of its content, and not by a block around it.
    pub fn names_content(&self, g: GlobalId) -> bool {
        let global = &self.m.globals[g];
        self.lang == Lang::Hlsl
            && (self.resource_array(global.ty).1.is_some()
                || self.is_push(g)
                || global.kind == GlobalKind::Heap
                || self.taken.contains(&g))
    }
    /// The type of the content of such a buffer, which has to be a struct.
    fn content_hlsl(&mut self, elem: TypeId, how: Stored) -> Text {
        if let Type::Struct(_) = self.m.ty(elem) {
            return self.type_as(elem, how);
        }
        if let Some(name) = self.contents.get(&(elem, how)) {
            return name.clone();
        }
        let d = self.declare(elem, "_data", how);
        let name = self.block_name("Content", elem);
        self.decls
            .push_str(&text!("struct {name}\n{{\n    {d};\n}};\n\n"));
        self.contents.insert((elem, how), name.clone());
        name
    }

    /// A name for the type of an array.
    fn named_array(&mut self, ty: TypeId, how: Stored) -> Text {
        if let Some(name) = self.contents.get(&(ty, how)) {
            return name.clone();
        }
        let name = self.block_name("Elements", ty);
        let d = self.declare(ty, &name, how);
        self.decls.push_str(&text!("typedef {d};\n\n"));
        self.contents.insert((ty, how), name.clone());
        name
    }

    fn param_hlsl(&mut self, g: GlobalId, t: Type, len: Option<Length>, name: &str) {
        let dims = match len {
            None => Text::new(),
            Some(Length::Known(n)) => text!("[{}]", self.array_len(n)),
            Some(Length::Late(n)) => text!("[{}]", self.late_length(n)),
            Some(Length::Open) => "[]".into(),
        };
        // Both kinds of buffer have one type in the IR, and only the numbers of a texture buffer are those of textures.
        let is_texture_buffer = m_has(self.m, g, BindClass::ResourceRegister);
        let class = match t {
            Type::ConstantBuffer { .. } if is_texture_buffer => BindClass::ResourceRegister,
            Type::ConstantBuffer { .. } | Type::ParameterBlock { .. } => {
                BindClass::ConstantRegister
            }
            Type::Sampler { .. } => BindClass::SamplerRegister,
            Type::Texture(t) if t.is_storage() => BindClass::UnorderedRegister,
            Type::StructuredBuffer { access, .. } | Type::ByteBuffer { access }
                if access.writes() =>
            {
                BindClass::UnorderedRegister
            }
            _ => BindClass::ResourceRegister,
        };
        let has_register = m_has(self.m, g, class);
        let register = if self.is_push(g) && !has_register {
            Text::new()
        } else {
            match self.binding(g, class) {
                Some(b) if b.is_open => Text::new(),
                Some(b) if b.set != 0 => {
                    text!(" : register({}{}, space{})", class.name(), b.index, b.set)
                }
                Some(b) => text!(" : register({}{})", class.name(), b.index),
                None => Text::new(),
            }
        };
        let push = if self.is_push(g) {
            "[[vk::push_constant]]\n"
        } else {
            ""
        };
        let how = self.target_stored(t, Traits::default());
        let line = match t {
            Type::ConstantBuffer { elem, .. } | Type::ParameterBlock { elem, .. } => {
                let (word, kind) = match class {
                    BindClass::ResourceRegister => ("tbuffer", "TextureBuffer"),
                    _ => ("cbuffer", "ConstantBuffer"),
                };
                if self.names_content(g) {
                    let ty = self.content_hlsl(elem, how);
                    text!("{push}{kind}<{ty}> {name}{dims}{register};")
                } else if self.spread.contains(&g)
                    && let Some(members) = self.spread_members(name, elem, how)
                {
                    text!("{word} {name}{register}\n{{\n{members}}}")
                } else {
                    let d = self.declare(elem, name, how);
                    text!("{word} {name}{register}\n{{\n    {d};\n}}")
                }
            }
            t => {
                let ty = self.resource_type(t, Some(g));
                let attachment = match self.attachment(g) {
                    Some(n) => text!("[[vk::input_attachment_index({n})]]\n"),
                    None => Text::new(),
                };
                let seen = match self.m.globals[g].coherent {
                    true => "globallycoherent ",
                    false => "",
                };
                text!("{attachment}{seen}{ty} {name}{dims}{register};")
            }
        };
        self.decls.push_str(&text!("{line}\n\n"));
    }

    /// A raw buffer of GLSL as an array of vectors with `n` components, or of scalars for one.
    ///
    /// GLSL has no casts of memory. The buffer is declared once more, at the same place and with other elements.
    pub fn view_glsl(&mut self, g: GlobalId, buffer: &Expr, s: Scalar, n: u32) -> Expr {
        let own = self.global(g).text;
        if !self.views.contains_key(&(g, s, n)) {
            let global = &self.m.globals[g];
            let name = self.namer.fresh(self.names.get(global.name));
            self.views.insert((g, s, n), name.clone());
            let (t, len) = self.resource_array(global.ty);
            let elem = self.shape_name(match n {
                1 => Type::Scalar(s),
                n => Type::Vector(s, n as u8),
            });
            match t {
                Type::ByteBuffer { access } => self.raw_glsl(g, access, len, &elem, &name),
                _ => self.counter_glsl(g, len, &name),
            }
        }
        let index = buffer.text.strip_prefix(&*own).unwrap_or_default();
        Expr::new(text!("{}{index}", self.views[&(g, s, n)]), buffer.prec)
    }
    fn raw_glsl(
        &mut self,
        g: GlobalId,
        access: Access,
        len: Option<Length>,
        elem: &str,
        name: &str,
    ) {
        let (place, dims) = self.place_glsl(g, len, 0);
        let block = self.namer.fresh("ByteAddressBuffer");
        let (shared, q) = self.memory_glsl(g, access);
        self.decls.push_str(&text!(
            "{shared}layout(std430, {place}) {q}buffer {block}\n{{\n    {elem} _data[];\n}} {name}{dims};\n\n"
        ));
    }
    /// The counter of an append or consume buffer is a buffer at the binding after it.
    fn counter_glsl(&mut self, g: GlobalId, len: Option<Length>, name: &str) {
        let (place, dims) = self.place_glsl(g, len, 1);
        let block = self.namer.fresh("Counter");
        self.decls.push_str(&text!(
            "layout(std430, {place}) buffer {block}\n{{\n    uint _data[];\n}} {name}{dims};\n\n"
        ));
    }
    /// The number of a subpass input among the attachments that the pass reads.
    fn attachment(&self, g: GlobalId) -> Option<u32> {
        let mut all = self.m.globals[g].bindings.iter();
        all.find(|b| b.class == BindClass::InputAttachment)
            .map(|b| b.index)
    }
    /// Where a resource is bound, or something that belongs to it and is bound `behind` it, and how many of them there are.
    fn place_glsl(&mut self, g: GlobalId, len: Option<Length>, behind: u32) -> (Text, Text) {
        let dims = match len {
            None => Text::new(),
            Some(Length::Known(n)) => text!("[{n}]"),
            Some(Length::Late(n)) => text!("[{}]", self.late_length(n)),
            Some(Length::Open) => {
                self.extension("GL_EXT_nonuniform_qualifier");
                "[]".into()
            }
        };
        let place = if self.is_push(g) {
            "push_constant".into()
        } else if m_has(self.m, g, BindClass::ShaderRecord) {
            self.need_rays("GL_EXT_ray_tracing");
            "shaderRecordEXT".into()
        } else {
            match self.binding(g, BindClass::Descriptor) {
                Some(b) if b.set != 0 => {
                    text!("binding = {}, set = {}", b.index + behind, b.set)
                }
                Some(b) => text!("binding = {}", b.index + behind),
                None => Text::new(),
            }
        };
        (place, dims)
    }
    fn param_glsl(&mut self, g: GlobalId, t: Type, len: Option<Length>, name: &str) {
        if let Type::ByteBuffer { access } = t {
            self.raw_glsl(g, access, len, "uint", name);
            return;
        }
        let (place, dims) = self.place_glsl(g, len, 0);
        let how = self.target_stored(t, Traits::default());
        let rules = match how.abi {
            Abi::Std140 => "std140",
            Abi::Std430 => "std430",
            _ => {
                if matches!(
                    t,
                    Type::ConstantBuffer { .. }
                        | Type::ParameterBlock { .. }
                        | Type::StructuredBuffer { .. }
                ) {
                    self.extension("GL_EXT_scalar_block_layout");
                }
                "scalar"
            }
        };
        let line = match t {
            Type::ConstantBuffer { elem, .. } | Type::ParameterBlock { elem, .. } => {
                let is_record = m_has(self.m, g, BindClass::ShaderRecord);
                let kind = if is_record { "buffer" } else { "uniform" };
                if rules == "std430" && !self.is_push(g) && !is_record {
                    // By itself, GLSL has these rules only for storage buffers and push constants.
                    self.extension("GL_EXT_scalar_block_layout");
                }
                let block = self.block_name("block", elem);
                let body = self.block_body(elem, how);
                // The place says more about the block than its rules, so it stands on a line of its own.
                text!("layout({place})\nlayout({rules}) {kind} {block}\n{{\n{body}}} {name}{dims};")
            }
            Type::StructuredBuffer {
                elem,
                access,
                single: true,
                ..
            } => {
                let block = self.block_name("block", elem);
                let body = self.block_body(elem, how);
                let (shared, q) = self.memory_glsl(g, access);
                text!(
                    "{shared}layout({rules}, {place}) {q}buffer {block}\n{{\n{body}}} {name}{dims};"
                )
            }
            Type::StructuredBuffer { elem, access, .. } => {
                let block = self.block_name("StructuredBuffer", elem);
                let d = self.declare(elem, "_data", how);
                // The length is that of the outermost array: `T _data[][2]`.
                let d = match d.find('[') {
                    Some(at) => text!("{}[]{}", &d[..at], &d[at..]),
                    None => text!("{d}[]"),
                };
                let (shared, q) = self.memory_glsl(g, access);
                text!(
                    "{shared}layout({rules}, {place}) {q}buffer {block}\n{{\n    {d};\n}} {name}{dims};"
                )
            }
            Type::Texture(tex) if tex.is_storage() => {
                let ty = self.resource_type(t, Some(g));
                let named = named_format(self.m, g, tex);
                let traits = self.traits.get(&g).copied().unwrap_or_default();
                // Atomic instructions need to know the format.
                let format = match named.format == Format::OPEN && !traits.atomic {
                    true => {
                        self.extension("GL_EXT_shader_image_load_formatted");
                        None
                    }
                    false => self.format_glsl(&named),
                };
                let access = match (traits.reads, traits.writes) {
                    (false, true) => Access::Write,
                    (true, false) => Access::Read,
                    _ => Access::ReadWrite,
                };
                let (shared, q) = self.memory_glsl(g, access);
                let format = match format {
                    Some(f) => text!("layout({f})\n"),
                    None => Text::new(),
                };
                text!("{format}layout({place})\nuniform {shared}{q}{ty} {name}{dims};")
            }
            t => {
                let ty = self.resource_type(t, Some(g));
                let attachment = match self.attachment(g) {
                    Some(n) => text!("layout(input_attachment_index = {n})\n"),
                    None => Text::new(),
                };
                text!("{attachment}layout({place})\nuniform {ty} {name}{dims};")
            }
        };
        self.decls.push_str(&text!("{line}\n\n"));
    }
    /// The words about the memory of a resource whose accesses are known, with a space behind each.
    /// First that others see what is written, and then the rest.
    fn memory_glsl(&self, g: GlobalId, access: Access) -> (&'static str, Text) {
        let g = &self.m.globals[g];
        let mut words = g.memory_words;
        // The two functions around the accesses keep the order of an ordered buffer.
        words.is_read_only |= access == Access::Read;
        words.is_write_only |= access == Access::Write;
        let shared = if g.coherent { "coherent " } else { "" };
        (shared, memory_words_glsl(false, words))
    }
    pub fn block_name(&mut self, kind: &str, elem: TypeId) -> Text {
        let hint = match self.m.ty(elem) {
            Type::Struct(s) => self.names.get(self.m.structs[s].name).into(),
            _ => self.type_name(elem),
        };
        let end = if kind == "StructuredBuffer" { "_t" } else { "" };
        self.namer.fresh(&text!("{kind}_{hint}{end}"))
    }
    /// The members of a uniform block. A struct gives its fields, so that they are reached without a detour.
    pub fn block_body(&mut self, elem: TypeId, how: Stored) -> Text {
        if let Type::Struct(s) = self.m.ty(elem) {
            // The block has the text that the struct has. Declaring the struct gives it, and other uses may need it.
            let name = self.struct_name(s, how.abi);
            let head = text!("struct {name}\n{{\n");
            if let Some(at) = self.decls.find(&*head) {
                let rest = &self.decls[at + head.len()..];
                let end = rest.find("};").unwrap_or(rest.len());
                let mut body: Text = rest[..end].into();
                let fields = &self.m.structs[s].fields;
                let last = fields.last();
                if last.is_some_and(|f| matches!(self.m.ty(f.ty), Type::RuntimeArray { .. })) {
                    // GLSL allows such an array only in a block, and nothing can use the struct as a value.
                    let after = Text::from(rest[end..].trim_start_matches("};").trim_start());
                    self.decls.truncate(at);
                    self.decls.push_str(&after);
                }
                // Only the block can say something about the memory of its members, and the struct cannot.
                let says = |f: &Field| f.coherent || f.memory_words != MemoryWords::default();
                if fields.iter().any(says) {
                    body = self.telling_fields(s, how.abi);
                }
                return body;
            }
        }
        let d = self.declare(elem, "_data", how);
        text!("    {d};\n")
    }

    /// The type of a resource itself. What the global is used for decides between some types.
    pub fn resource_type(&mut self, t: Type, g: Option<GlobalId>) -> Text {
        let t = match (t, g) {
            (Type::Texture(t), Some(g)) => Type::Texture(named_format(self.m, g, t)),
            _ => t,
        };
        let traits = g
            .and_then(|g| self.traits.get(&g).copied())
            .unwrap_or_default();
        match (self.lang, t) {
            (Lang::Metal, Type::Sampler { .. }) => "sampler".into(),
            (Lang::Wgsl, Type::Sampler { compare: false }) => "sampler".into(),
            (Lang::Wgsl, Type::Sampler { compare: true }) => "sampler_comparison".into(),
            (Lang::Hlsl, Type::Sampler { compare: false }) => "SamplerState".into(),
            (Lang::Hlsl, Type::Sampler { compare: true }) => "SamplerComparisonState".into(),
            (_, Type::Sampler { compare: false }) => "sampler".into(),
            (_, Type::Sampler { compare: true }) => "samplerShadow".into(),
            (_, Type::Texture(tex)) => {
                let ty = self.texture_type(&tex, traits);
                match self.coherent_metal(g) {
                    word if word.is_empty() || self.lang != Lang::Metal => ty,
                    // It is another argument of the template.
                    _ => text!("{}, memory_coherence_device>", ty.trim_end_matches('>')),
                }
            }
            (
                Lang::Metal,
                Type::ConstantBuffer { elem, .. } | Type::ParameterBlock { elem, .. },
            ) => {
                let how = self.target_stored(t, traits);
                let ty = self.type_as(elem, how);
                text!("{ty} constant*")
            }
            (Lang::Metal, Type::StructuredBuffer { elem, access, .. }) => {
                if matches!(access, Access::Append | Access::Consume) {
                    self.unsupported(format_args!("{} buffers in Metal", access.name()));
                }
                let how = self.target_stored(t, traits);
                let ty = self.type_as(elem, how);
                let read = if access == Access::Read { "const " } else { "" };
                let seen = self.coherent_metal(g);
                text!("{read}{ty} {seen}device*")
            }
            (Lang::Metal, Type::ByteBuffer { access }) => {
                let read = if access == Access::Read { "const " } else { "" };
                let seen = self.coherent_metal(g);
                text!("{read}uint {seen}device*")
            }
            (Lang::Metal, Type::AccelerationStructure) => {
                "raytracing::instance_acceleration_structure".into()
            }
            (
                Lang::Hlsl,
                Type::StructuredBuffer {
                    elem,
                    access,
                    rules,
                    ..
                },
            ) => {
                let how = self.buffer_element(elem, rules, false);
                let mut ty = self.type_as(elem, how);
                if matches!(self.m.ty(elem), Type::Array { .. }) && self.platform.is_old_hlsl() {
                    // Its compiler takes no array between `<` and `>`, unless it has a name.
                    ty = self.named_array(elem, how);
                }
                let kind = match access {
                    Access::Read => "StructuredBuffer",
                    Access::Ordered => "RasterizerOrderedStructuredBuffer",
                    Access::Append => "AppendStructuredBuffer",
                    Access::Consume => "ConsumeStructuredBuffer",
                    _ => "RWStructuredBuffer",
                };
                text!("{kind}<{ty}>")
            }
            (Lang::Hlsl, Type::ConstantBuffer { elem, .. } | Type::ParameterBlock { elem, .. }) => {
                let how = self.target_stored(t, traits);
                text!("ConstantBuffer<{}>", self.content_hlsl(elem, how))
            }
            (Lang::Hlsl, Type::ByteBuffer { access }) => match access {
                Access::Read => "ByteAddressBuffer".into(),
                Access::Ordered => "RasterizerOrderedByteAddressBuffer".into(),
                _ => "RWByteAddressBuffer".into(),
            },
            (Lang::Hlsl, Type::AccelerationStructure) => "RaytracingAccelerationStructure".into(),
            (Lang::Glsl, Type::AccelerationStructure) => {
                let has_stages = self.m.entries.iter().any(|(_, e)| e.stage.is_of_rays());
                self.need_rays(match has_stages {
                    true => "GL_EXT_ray_tracing",
                    false => "GL_EXT_ray_query",
                });
                "accelerationStructureEXT".into()
            }
            (lang, t) => {
                let help = text!("leave this shader out for {}", lang.title());
                self.absent(kind_name(t), &help);
                "int".into()
            }
        }
    }

    /// The word before `device` for memory that threads of other groups see at once.
    pub fn coherent_metal(&self, g: Option<GlobalId>) -> &'static str {
        let is_coherent = g.is_some_and(|g| self.m.globals[g].coherent);
        match is_coherent && self.platform.has_coherent_memory() {
            true => "coherent(device) ",
            false => "",
        }
    }

    // What functions in MSL and WGSL get from their caller.

    /// `type name` for a hidden parameter, and the place that it gives to the function.
    pub fn hidden_param(&mut self, h: Hidden) -> (Text, Expr) {
        match h {
            Hidden::System(s) => {
                let name = self.system_name(s);
                let t = self.system_type(s);
                let ty = self.shape_name(t);
                (self.declare_text(&ty, &name), Expr::atom(name))
            }
            Hidden::Block(k) => self.block_param(k),
            Hidden::Global(g) => {
                let name = self.global_name(g).text;
                let global = &self.m.globals[g];
                let ty = global.ty;
                let space = match global.kind {
                    GlobalKind::Static => "thread",
                    GlobalKind::Shared => "threadgroup",
                    _ => {
                        let t = self.param_type_metal(g);
                        return (text!("{t} {name}"), Expr::atom(name));
                    }
                };
                let t = self.type_name(ty);
                let e = Expr::deref(&Expr::atom(name.clone()));
                (text!("{t} {space}* {name}"), e)
            }
        }
    }
    /// The type of a parameter of an entry point in MSL.
    pub fn param_type_metal(&mut self, g: GlobalId) -> Text {
        let m = self.m;
        match m.ty(m.globals[g].ty) {
            Type::Array { elem, len, .. } => {
                let t = self.resource_type(m.ty(elem), Some(g));
                text!("array<{t}, int({len})>")
            }
            // This has been reported where the parameter is declared.
            Type::RuntimeArray { elem, .. } => self.resource_type(m.ty(elem), Some(g)),
            t => self.resource_type(t, Some(g)),
        }
    }
    /// What a call passes for a hidden parameter.
    pub fn hidden_argument(&mut self, h: Hidden) -> Text {
        let place = match self.frame.hidden.get(&h) {
            Some(e) => e.clone(),
            None => self.hidden_param(h).1,
        };
        match h {
            Hidden::Global(g)
                if matches!(
                    self.m.globals[g].kind,
                    GlobalKind::Static | GlobalKind::Shared
                ) =>
            {
                self.address(&place)
            }
            _ => place.text,
        }
    }
    /// Reports an entry point with more textures that it reads and writes than MSL allows. Metal would refuse the whole program.
    pub fn count_textures(&mut self, f: FuncId) {
        const MOST: u32 = 8;
        let m = self.m;
        if self.lang != Lang::Metal {
            return;
        }
        let mut count = 0u32;
        for h in self.hidden.get(&f).into_iter().flatten() {
            let Hidden::Global(g) = *h else { continue };
            let (one, len) = match m.ty(m.globals[g].ty) {
                Type::Array { elem, len, .. } => (m.ty(elem), len),
                t => (t, 1),
            };
            let traits = self.traits.get(&g).copied().unwrap_or_default();
            if matches!(one, Type::Texture(t) if t.is_storage()) && traits.reads && traits.writes {
                count = count.saturating_add(len);
            }
        }
        if count > MOST {
            let message =
                text!("this shader reads and writes {count} textures, and Metal allows {MOST}");
            let help = "only read or only write the others, or use buffers instead of them";
            self.lacks(BEYOND, message, help.into());
        }
    }
    /// For a parameter that the host provides in MSL: the class of its number, how many numbers it takes, and the last one that there is.
    fn numbers_metal(&self, g: GlobalId) -> Option<(BindClass, u32, u32)> {
        let m = self.m;
        let (one, len) = match m.ty(m.globals[g].ty) {
            Type::Array { elem, len, .. } => (m.ty(elem), len),
            Type::RuntimeArray { .. } => return None,
            t => (t, 1),
        };
        // The last numbers are those of the MSL specification.
        Some(match one {
            Type::Texture(_) => (BindClass::MetalTexture, len, 127),
            Type::Sampler { .. } => (BindClass::MetalSampler, len, 15),
            _ => (BindClass::MetalBuffer, len, 30),
        })
    }
    /// Reports parameters of an entry point that have the same number. Metal would refuse the whole program.
    ///
    /// Direct3D counts the numbers of each register space alone, so a source can have the same one twice without a mistake.
    pub fn check_numbers(&mut self, f: FuncId) {
        let m = self.m;
        if self.lang != Lang::Metal {
            return;
        }
        let mut taken: List<(BindClass, u32, u32, GlobalId)> = List::new();
        for h in self.hidden.get(&f).cloned().unwrap_or_default() {
            let found = match h {
                Hidden::Block(k) => {
                    let first = self.blocks[k as usize].first;
                    Some((BindClass::MetalBuffer, self.block_buffer(k), 1, first))
                }
                Hidden::Global(g)
                    if !matches!(m.globals[g].kind, GlobalKind::Static | GlobalKind::Shared) =>
                {
                    self.numbers_metal(g).and_then(|(class, len, _)| {
                        let mut all = m.globals[g].bindings.iter();
                        let b = all.find(|b| b.class == class)?;
                        Some((class, b.index, len, g))
                    })
                }
                _ => None,
            };
            let Some(new @ (class, at, len, g)) = found else {
                continue;
            };
            let meets = |o: &&(BindClass, u32, u32, GlobalId)| {
                o.0 == class
                    && (o.1 as u64) < at as u64 + len as u64
                    && (at as u64) < o.1 as u64 + o.2 as u64
            };
            if let Some(&(_, other, _, o)) = taken.iter().find(meets) {
                let [a, b] = [g, o].map(|g| &m.globals[g]);
                let [name, old] = [a, b].map(|g| self.names.get(g.name));
                let what = text!(
                    "'{name}' and '{old}' both have the {} number {}, and an entry point in Metal can use only one of them",
                    class.name(),
                    at.max(other)
                );
                let help = match class {
                    BindClass::MetalBuffer => {
                        "give one of them another number, because Metal counts all buffers together, whatever the letters and spaces of their registers are"
                    }
                    _ => "give one of them another number, because Metal has no register spaces",
                };
                self.diags.push(
                    Diag::error(39001, a.span, what)
                        .label(b.span, text!("'{old}' is here"))
                        .help(help),
                );
            }
            taken.push(new);
        }
    }
    /// Adds what the host provides to the parameters of an entry point in MSL.
    pub fn host_param_metal(
        &mut self,
        g: GlobalId,
        stage: Stage,
        name: &str,
        params: &mut List<Text>,
    ) {
        let m = self.m;
        let Some((class, len, last)) = self.numbers_metal(g) else {
            return;
        };
        let one = match m.ty(m.globals[g].ty) {
            Type::Array { elem, .. } => m.ty(elem),
            t => t,
        };
        let Some(b) = self.binding(g, class) else {
            return;
        };
        let class = class.name();
        let end = b.index as u64 + len as u64;
        if end > last as u64 + 1 {
            let global = &m.globals[g];
            let what = text!(
                "'{}' has the {class} number {}, and the last one in Metal is {last}",
                self.names.get(global.name),
                end - 1
            );
            self.diags.push(Diag::error(BEYOND, global.span, what).help(
                "give it a smaller number, or put it into a 'ParameterBlock', whose members have numbers of their own",
            ));
            return;
        }
        let t = self.param_type_metal(g);
        let is_array = matches!(m.ty(m.globals[g].ty), Type::Array { .. });
        // Only pixels have an order. Metal refuses the word in a kernel.
        let order = if is_ordered(one) && stage == Stage::Fragment {
            " [[raster_order_group(0)]]"
        } else {
            ""
        };
        if !is_array || class != "buffer" {
            params.push(text!("{t} {name}{order} [[{class}({})]]", b.index));
            return;
        }
        // The host cannot provide an array of buffers, so it is put together here.
        let one = self.resource_type(one, Some(g));
        let mut all = Text::new();
        for k in 0..len {
            let part = self.namer.fresh(self.names.get(m.globals[g].name));
            params.push(text!("{one} {part}{order} [[buffer({})]]", b.index + k));
            all.push_str(if k > 0 { ", " } else { "" });
            all.push_str(&part);
        }
        self.put(text!("{t} {name} = {{ {all} }};"));
    }
}

fn m_has(m: &Module<Target>, g: GlobalId, class: BindClass) -> bool {
    m.globals[g].bindings.iter().any(|b| b.class == class)
}

fn storage_space(access: Access) -> &'static str {
    if access == Access::Read {
        "storage, read"
    } else {
        "storage, read_write"
    }
}

fn strongest(a: Effect, b: Effect) -> Effect {
    let rank = |e| match e {
        Effect::Pure => 0,
        Effect::Reads => 1,
        Effect::Cross => 2,
        Effect::Writes | Effect::Control => 3,
    };
    if rank(a) >= rank(b) { a } else { b }
}

/// Whether the accesses to a resource follow the order in which the primitives were drawn.
fn is_ordered(t: Type) -> bool {
    let access = match t {
        Type::Texture(t) => t.access,
        Type::StructuredBuffer { access, .. } | Type::ByteBuffer { access } => access,
        _ => return false,
    };
    access == Access::Ordered
}

impl Emitter<'_> {
    /// Reports the resources whose accesses would lose their order.
    pub fn check_order(&mut self) {
        if !matches!(self.lang, Lang::Metal | Lang::Wgsl) {
            return;
        }
        let m = self.m;
        for g in self.used.clone().iter() {
            let global = &m.globals[*g];
            let ordered = contains(&m.types, &m.structs, global.ty, is_ordered);
            if ordered && (self.lang == Lang::Wgsl || self.roots.contains_key(g)) {
                self.span = global.span;
                match self.lang {
                    Lang::Metal => self.unsupported(
                        "resources that are accessed in the order of primitives in a block in Metal",
                    ),
                    _ => self.lacks(
                        41400,
                        "WGSL has no resources that are accessed in the order of primitives".into(),
                        "use blending, or leave the shader out when compiling for WGSL".into(),
                    ),
                }
            }
        }
    }
}

/// The words in front of a declaration in GLSL, with a space behind each.
pub(super) fn memory_words_glsl(coherent: bool, words: MemoryWords) -> Text {
    let mut out = Text::new();
    if coherent && !words.is_volatile {
        out.push_str("coherent ");
    }
    for w in words.names() {
        out.push_str(w);
        out.push(' ');
    }
    out
}
