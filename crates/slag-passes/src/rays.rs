//! What ray tracing stages exchange with each other.
//!
//! Vulkan has a memory of its own for each of these values, and an instruction names a variable there.
//! Direct3D passes them as arguments and parameters, which have to be structs with something in them.
//! So a value moves to such a variable before the instruction and back after it, and entry points work on the memory that they receive.

use crate::calls::step_in_other_memory;
use crate::facts::{Facts, Tables, split};
use slag_base::{Code, Diag, Diags, List, Map, Name, Names, Set, Severity, Span};
use slag_ir::*;

const TWO_ATTRIBUTES: Code = Code::own(504);

/// Changes the instructions that start other shaders or report a hit, and the entry points of these stages.
pub fn legalize_stages(
    m: &mut Module<Mono>,
    platform: &Platform,
    names: &mut Names,
    diags: &mut Diags,
) -> Option<()> {
    let is_stage = |m: &Module<Mono>| m.entries.iter().any(|(_, e)| e.stage.is_of_rays());
    if !platform.lang.is_khronos() && !platform.lang.is_d3d() {
        // There the entry points are reported, and nothing else can have these instructions.
        return Some(());
    }
    let has_access = platform.lang.is_d3d() && platform.allows((6, 7));
    if !has_access {
        for (_, s) in m.structs.iter_mut() {
            s.fields.iter_mut().for_each(|f| f.access = None);
        }
    }
    let ids: List<FuncId> = m.funcs.ids().collect();
    let users: List<FuncId> = ids.into_iter().filter(|f| uses_places(m, *f)).collect();
    if users.is_empty() && !is_stage(m) {
        return Some(());
    }
    let mut places = Places {
        khronos: platform.lang.is_khronos(),
        globals: Map::new(),
        wraps: Map::new(),
        payloads: Set::new(),
    };
    for &f in &users {
        places.move_values(m, names, f);
    }
    let before = diags.errors();
    let entries: List<EntryId> = m.entries.ids().collect();
    for e in entries {
        if m.entries[e].stage.is_of_rays() {
            places.entry(m, names, diags, e);
        }
        if places.khronos && m.entries[e].stage == Stage::Intersection {
            check_attributes(m, diags, m.entries[e].func);
        }
    }
    if has_access {
        describe(m, &places.payloads);
    }
    (diags.errors() == before).then_some(())
}

/// Says of all fields of payloads who uses them, because Direct3D wants to know it of every one.
fn describe(m: &mut Module<Mono>, payloads: &Set<TypeId>) {
    for (id, s) in m.structs.iter_mut() {
        let is_said = s.fields.iter().any(|f| f.access.is_some());
        if !is_said && !payloads.contains(&m.types.add(Type::Struct(id))) {
            continue;
        }
        for f in s.fields.iter_mut() {
            let (read, write) = f.access.map_or((None, None), |a| (a.read, a.write));
            // A side that the source leaves out is everybody for whom the other side has a use.
            f.access = Some(PayloadAccess {
                read: Some(read.unwrap_or(partners(write, |stage, writer| {
                    FOLLOWS[writer] >> stage & 1 != 0
                }))),
                write: Some(write.unwrap_or(partners(read, |stage, reader| {
                    FOLLOWS[stage] >> reader & 1 != 0
                }))),
            });
        }
    }
}

/// For each of [`PayloadAccess::STAGES`] those that can see what it writes. The caller sees also what it wrote before.
const FOLLOWS: [u8; 4] = [0b1111, 0b1111, 0b0001, 0b0001];

/// The stages that match any of the other side, or all of them if it is not known either.
fn partners(other: Option<u8>, is_match: impl Fn(usize, usize) -> bool) -> u8 {
    let Some(other) = other else {
        return PayloadAccess::ALL;
    };
    let stages = 0..PayloadAccess::STAGES.len();
    let is_partner = |s: &usize| {
        stages
            .clone()
            .any(|o| other >> o & 1 != 0 && is_match(*s, o))
    };
    stages
        .clone()
        .filter(is_partner)
        .fold(0, |set, s| set | 1 << s)
}

fn uses_places(m: &Module<Mono>, f: FuncId) -> bool {
    let b = &m.funcs[f].body;
    let mut all = b.order.as_slice().iter().map(|&i| b.insts[i].op);
    all.any(|op| {
        matches!(
            op,
            Op::TraceRay | Op::CallShader | Op::ReportHit | Op::HitObject
        )
    })
}

/// Reports a shader that needs more than one variable for the attributes of its hits, because Vulkan lets it have only one.
fn check_attributes(m: &Module<Mono>, diags: &mut Diags, entry: FuncId) {
    let mut seen = Set::new();
    let mut open = List::from([entry]);
    let mut first = None;
    while let Some(f) = open.pop() {
        if !seen.insert(f) {
            continue;
        }
        let b = &m.funcs[f].body;
        for i in b.walk() {
            let inst = &b.insts[i];
            if inst.op.names_function() {
                open.push(FuncId(inst.data));
            }
            for v in b.args(i) {
                let Some(Const::Global(g)) = v.as_const().map(|c| m.consts.get(c)) else {
                    continue;
                };
                if m.globals[*g].space != Space::HitAttribute {
                    continue;
                }
                let (g, at) = (*g, inst.loc);
                match first {
                    None => first = Some((g, at)),
                    Some((other, _)) if other == g => {}
                    Some((_, before)) => {
                        let what = "an intersection shader for Vulkan can report hits with only one type of attributes";
                        let d = Diag::new(Severity::Error, TWO_ATTRIBUTES, Span::at(at, 1), what)
                            .label(Span::at(before, 1), "another type is reported here")
                            .help("put all attributes into one struct, and use it for every hit");
                        diags.push(d);
                        return;
                    }
                }
            }
        }
    }
}

/// Whether values of the type have no content, which these languages do not allow here.
fn is_empty(m: &Module<Mono>, t: TypeId) -> bool {
    match m.types.get(t) {
        Type::Struct(s) => m.structs[s].fields.iter().all(|f| is_empty(m, f.ty)),
        Type::Array { elem, len, .. } => len == 0 || is_empty(m, elem),
        Type::LateArray { elem, .. } => is_empty(m, elem),
        _ => false,
    }
}

/// Whether an operand is a variable of the source that other shaders can work on.
fn is_placed(m: &Module<Mono>, v: Val) -> bool {
    match v.as_const().map(|c| m.consts.get(c)) {
        Some(Const::Global(g)) => {
            let g = &m.globals[*g];
            crate::exchange::is_exchanged(g) && !is_empty(m, g.ty)
        }
        _ => false,
    }
}

/// How a value of the source is passed.
#[derive(Clone, Copy)]
enum Form {
    /// As it is.
    Whole,
    /// As the only member of this struct.
    Inside(TypeId),
    /// It has nothing in it, and this struct with a member that nobody reads takes its place.
    Dummy(TypeId),
}

impl Form {
    fn ty(self, whole: TypeId) -> TypeId {
        match self {
            Form::Whole => whole,
            Form::Inside(t) | Form::Dummy(t) => t,
        }
    }
}

struct Places {
    khronos: bool,
    /// The variables through which values go, one for each type and memory.
    globals: Map<(TypeId, Space), GlobalId>,
    /// The structs around values of other types. The one for `None` holds nothing that anybody reads.
    wraps: Map<(Role, Option<TypeId>), TypeId>,
    /// The types that rays carry.
    payloads: Set<TypeId>,
}

/// What passes an operand of an instruction to or from other shaders: its role, its number, and whether it is an address.
fn passed(i: &Inst) -> Option<(Role, usize, bool)> {
    Some(match i.op {
        Op::TraceRay => (Role::Payload, 10, true),
        Op::CallShader => (Role::Callable, 1, true),
        Op::ReportHit => (Role::Attributes, 2, false),
        Op::HitObject => match HitStep::from_bits(i.data) {
            HitStep::Trace => (Role::Payload, 11, true),
            HitStep::Invoke => (Role::Payload, 1, true),
            HitStep::Make => (Role::OfObject, 12, false),
            HitStep::MakeAt => (Role::OfObject, 11, false),
            HitStep::FromQuery => (Role::OfObject, 3, false),
            HitStep::Attributes => (Role::OfObject, 1, true),
            HitStep::Miss | HitStep::Empty | HitStep::SetRecord => return None,
        },
        _ => return None,
    })
}

/// What a value is for.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
enum Role {
    Payload,
    Callable,
    Attributes,
    /// The attributes in a hit object, which a shader can have of several types.
    OfObject,
}

impl Role {
    /// The names that upstream gives to the structs around values without and with content.
    fn names(self) -> [&'static str; 2] {
        match self {
            Role::Payload => ["DummyRayPayload", "RayPayload_t"],
            Role::Callable => ["DummyCallablePayload", "ForceVarIntoStructTemporarily_t"],
            Role::Attributes | Role::OfObject => ["DummyHitAttributes", "HitAttributes_t"],
        }
    }
    /// The name of a variable or parameter that has none in the source.
    fn word(self) -> &'static str {
        match self {
            Role::Payload => "payload",
            Role::Callable => "data",
            Role::Attributes | Role::OfObject => "attributes",
        }
    }
}

impl Places {
    fn form(&mut self, m: &mut Module<Mono>, names: &mut Names, role: Role, t: TypeId) -> Form {
        let form = match m.types.get(t) {
            _ if is_empty(m, t) => Form::Dummy(self.wrap(m, names, role, None)),
            Type::Struct(_) => Form::Whole,
            _ if self.khronos => Form::Whole,
            _ => Form::Inside(self.wrap(m, names, role, Some(t))),
        };
        if role == Role::Payload {
            self.payloads.insert(form.ty(t));
        }
        form
    }
    fn wrap(
        &mut self,
        m: &mut Module<Mono>,
        names: &mut Names,
        role: Role,
        of: Option<TypeId>,
    ) -> TypeId {
        if let Some(&t) = self.wraps.get(&(role, of)) {
            return t;
        }
        let name = role.names()[of.is_some() as usize];
        let member = match of {
            None => "_slang_dummy",
            Some(_) => "data",
        };
        let ty = of.unwrap_or_else(|| m.types.scalar(Scalar::U32));
        let s = m.structs.push(StructDef {
            name: names.add(name),
            fields: List::from([Field::new(names.add(member), ty)]),
            memory: None,
            outside: None,
            keeps: false,
            span: Span::NONE,
            note: None,
        });
        let t = m.types.add(Type::Struct(s));
        self.wraps.insert((role, of), t);
        t
    }
    fn global(&mut self, m: &mut Module<Mono>, name: Name, ty: TypeId, space: Space) -> GlobalId {
        m.globals.push(Global {
            format: Format::UNKNOWN,
            coherent: false,
            memory_words: MemoryWords::default(),
            exchange: None,
            is_kept: false,
            called: None,
            semantic: None,
            name,
            ty,
            kind: GlobalKind::Static,
            space,
            init: None,
            bindings: List::new(),
            io: None,
            entry: None,
            span: Span::NONE,
            note: None,
        })
    }
    /// The variable for values of a type that other shaders get from this one, and the type of the variable.
    fn outgoing(
        &mut self,
        m: &mut Module<Mono>,
        names: &mut Names,
        ty: TypeId,
        role: Role,
    ) -> (Val, Form) {
        let form = self.form(m, names, role, ty);
        let space = match role {
            Role::Payload => Space::RayPayload,
            Role::Callable => Space::CallableData,
            Role::Attributes => Space::HitAttribute,
            Role::OfObject => Space::HitObjectAttribute,
        };
        let ty = form.ty(ty);
        let g = match self.globals.get(&(ty, space)) {
            Some(&g) => g,
            None => {
                let g = self.global(m, names.add(role.word()), ty, space);
                self.globals.insert((ty, space), g);
                g
            }
        };
        (Val::constant(m.consts.add(Const::Global(g))), form)
    }

    /// Changes the instructions in one function.
    fn move_values(&mut self, m: &mut Module<Mono>, names: &mut Names, f: FuncId) {
        // The types first, because the variables need the whole module.
        let mut plans: Map<InstId, Plan> = Map::new();
        for i in m.funcs[f].body.walk() {
            let b = &m.funcs[f].body;
            let Some((role, at, is_address)) = passed(&b.insts[i]) else {
                continue;
            };
            let Some(&v) = b.args(i).get(at) else {
                continue;
            };
            let given = match v.as_value() {
                Some(v) => b.values[v],
                None => m.const_type(v.as_const().expect("an operand is a value or a constant")),
            };
            let ty = match m.types.get(given) {
                Type::Ptr { to, .. } if is_address => to,
                _ => given,
            };
            if self.khronos && is_placed(m, v) {
                continue;
            }
            let (place, form) = match self.khronos {
                true => {
                    let (g, form) = self.outgoing(m, names, ty, role);
                    (Some(g), form)
                }
                false => (None, self.form(m, names, role, ty)),
            };
            plans.insert(
                i,
                Plan {
                    at,
                    is_address,
                    place,
                    form,
                    ty,
                },
            );
        }
        let (mut t, funcs) = split(m);
        let new = Copier::run(
            &funcs[f].body,
            &mut Move {
                t: &mut t,
                plans: &plans,
            },
        );
        funcs[f].body = new;
    }

    /// Makes an entry point that receives its values as the target gives them.
    fn entry(&mut self, m: &mut Module<Mono>, names: &mut Names, diags: &mut Diags, e: EntryId) {
        let (func, stage) = (m.entries[e].func, m.entries[e].stage);
        let f = m.funcs[func].clone();
        if m.types.get(f.result) != Type::Void {
            diags.push(Diag::unsupported(
                f.span,
                format_args!("a result of a {} shader", stage.name()),
            ));
            return;
        }
        let mut outer: List<Outer> = List::new();
        let received = match stage {
            Stage::Callable => Role::Callable,
            _ => Role::Payload,
        };
        let mut inner: List<Inner> = List::new();
        for (k, (p, v)) in f.params.iter().zip(f.body.params().iter()).enumerate() {
            let given = f.body.values[v];
            let is_address = p.mode != Mode::In;
            let ty = match m.types.get(given) {
                Type::Ptr { to, .. } if is_address => to,
                _ => given,
            };
            inner.push(Inner {
                param: k,
                role: match p.mode {
                    Mode::Out | Mode::InOut => received,
                    _ => Role::Attributes,
                },
                name: p.name,
                ty,
                is_address,
                is_empty: is_empty(m, ty),
            });
        }
        // Direct3D wants the payload first.
        for role in [received, Role::Attributes] {
            outer.extend(self.outer(m, names, stage, role, &inner));
        }
        let mut places: List<Val> = List::new();
        let mut tys: List<TypeId> = List::new();
        let mut params: List<Param> = List::new();
        for o in &outer {
            if self.khronos {
                let space = match o.role {
                    Role::Attributes | Role::OfObject => Space::HitAttribute,
                    Role::Callable => Space::CallableDataIn,
                    Role::Payload => Space::RayPayloadIn,
                };
                let g = self.global(m, o.name, o.ty, space);
                m.globals[g].entry = Some(e);
                if o.is_group {
                    // Nobody can choose a place for a variable that is not in the source, so it has the first.
                    m.globals[g].io = Some(Io {
                        location: Some(0),
                        ..Io::default()
                    });
                }
                places.push(Val::constant(m.consts.add(Const::Global(g))));
                continue;
            }
            let is_written = o.role == received;
            tys.push(match is_written {
                true => m.types.ptr(o.ty, Space::Local),
                false => o.ty,
            });
            params.push(Param {
                name: o.name,
                // A target copies the value in and out, so nothing else can see it in between.
                mode: if is_written { Mode::InOut } else { Mode::In },
                ..Param::default()
            });
        }
        let (mut t, funcs) = split(m);
        let mut c = Copier::new(&f.body, Builder::new(&tys));
        c.out.loc = f.span.start;
        for (k, p) in params.iter().enumerate() {
            let v = c.out.param(k);
            c.out.name(v, p.name);
            places.push(v);
        }
        for i in inner.iter().filter(|i| i.is_empty) {
            let new = i.nothing(&mut t, &mut c.out);
            c.map(f.body.params().at(i.param), new);
        }
        for (o, place) in outer.iter().zip(places) {
            let is_loaded = self.khronos || o.role == received;
            let some = inner.iter().filter(|i| i.role == o.role && !i.is_empty);
            for (k, i) in some.enumerate() {
                let field = o.is_group.then_some(k as u32);
                let new = i.received(&mut t, &mut c.out, place, field, is_loaded);
                c.map(f.body.params().at(i.param), new);
            }
        }
        let mut edit = Receive { t: &mut t };
        c.region_insts(f.body.root, &mut edit);
        let body = c.out.finish();
        m.entries[e].func = funcs.push(Func { params, body, ..f });
    }
    /// The one parameter or variable that a target has for all parameters with the same role.
    fn outer(
        &mut self,
        m: &mut Module<Mono>,
        names: &mut Names,
        stage: Stage,
        role: Role,
        inner: &[Inner],
    ) -> Option<Outer> {
        let mine = inner.iter().filter(|i| i.role == role);
        let full: List<&Inner> = mine.clone().filter(|i| !i.is_empty).collect();
        let mut is_group = false;
        let (name, ty) = match &full[..] {
            [] => {
                // Direct3D wants these parameters also where the source has none.
                let is_wanted = match role {
                    Role::Attributes => matches!(stage, Stage::ClosestHit | Stage::AnyHit),
                    _ => !matches!(stage, Stage::RayGeneration | Stage::Intersection),
                };
                let is_wanted = match self.khronos {
                    true => role != Role::Attributes && mine.clone().count() > 0,
                    false => is_wanted,
                };
                if !is_wanted {
                    return None;
                }
                let ty = match role {
                    // This is what a triangle gives. For other shapes the type is unknown here, and nobody reads it.
                    Role::Attributes => {
                        let of_triangle = m.types.vector(Scalar::F32, 2);
                        self.wrap(m, names, role, Some(of_triangle))
                    }
                    _ => self.wrap(m, names, role, None),
                };
                let own = mine.clone().next().map(|i| i.name);
                (own.unwrap_or_else(|| names.add(role.word())), ty)
            }
            [one] => {
                let form = self.form(m, names, role, one.ty);
                is_group = matches!(form, Form::Inside(_));
                (one.name, form.ty(one.ty))
            }
            many => {
                is_group = true;
                let fields = many.iter().map(|i| Field::new(i.name, i.ty)).collect();
                let s = m.structs.push(StructDef {
                    name: names.add(role.names()[1]),
                    fields,
                    memory: None,
                    outside: None,
                    keeps: false,
                    span: Span::NONE,
                    note: None,
                });
                (names.add(role.word()), m.types.add(Type::Struct(s)))
            }
        };
        if role == Role::Payload {
            self.payloads.insert(ty);
        }
        Some(Outer {
            role,
            name,
            ty,
            is_group,
        })
    }
}

/// The parameter or variable of a target.
struct Outer {
    role: Role,
    name: Name,
    ty: TypeId,
    /// Whether it is a struct around the parameters of the source that have content.
    is_group: bool,
}

/// A parameter of an entry point in the source.
#[derive(Clone, Copy)]
struct Inner {
    /// Its number.
    param: usize,
    role: Role,
    name: Name,
    ty: TypeId,
    /// Whether the function works on the address of the value.
    is_address: bool,
    is_empty: bool,
}

impl Inner {
    /// What stands for the parameter, which is the field with this number if the target has a struct around it.
    fn received(
        &self,
        t: &mut Tables,
        out: &mut Builder<Mono>,
        mut at: Val,
        field: Option<u32>,
        is_loaded: bool,
    ) -> Val {
        if let Some(field) = field {
            at = match is_loaded {
                true => step_into(t, out, at, field, self.ty),
                false => out.val(Op::Field, field, &[at], self.ty),
            };
        }
        match (is_loaded, self.is_address) {
            (true, false) => out.val(Op::Load, 0, &[at], self.ty),
            (false, true) => {
                let var = self.variable(t, out);
                out.emit(Op::Store, 0, &[var, at], &[]);
                var
            }
            _ => at,
        }
    }
    /// What stands for a parameter without content.
    fn nothing(&self, t: &mut Tables, out: &mut Builder<Mono>) -> Val {
        match self.is_address {
            true => self.variable(t, out),
            false => Facts::<Mono>::undef(t, self.ty),
        }
    }
    fn variable(&self, t: &mut Tables, out: &mut Builder<Mono>) -> Val {
        out.val(Op::Var, 0, &[], t.types.ptr(self.ty, Space::Local))
    }
}

/// The address of a field.
fn step_into(t: &mut Tables, out: &mut Builder<Mono>, at: Val, field: u32, ty: TypeId) -> Val {
    let whole = Facts::<Mono>::ty_of(t, out, at);
    let space = match t.types.get(whole) {
        Type::Ptr { space, .. } => space,
        _ => Space::Local,
    };
    out.val(Op::FieldPtr, field, &[at], t.types.ptr(ty, space))
}

/// How one instruction passes its value.
struct Plan {
    /// The number of the operand.
    at: usize,
    /// Whether the operand is where the value is, and not the value itself.
    is_address: bool,
    /// The variable for it, where the target has one.
    place: Option<Val>,
    form: Form,
    /// The type of the value in the source.
    ty: TypeId,
}

struct Move<'a, 'b> {
    t: &'a mut Tables<'b>,
    plans: &'a Map<InstId, Plan>,
}

impl Edit<Mono, Mono> for Move<'_, '_> {
    fn ty(&mut self, ty: TypeId) -> TypeId {
        ty
    }
    fn constant(&mut self, c: ConstId) -> Val {
        Val::constant(c)
    }
    fn callee(&mut self, f: FuncId) -> FuncId {
        f
    }
    fn inst(&mut self, c: &mut Copier<'_, Mono, Mono>, id: InstId) -> bool {
        let Some(plan) = self.plans.get(&id) else {
            return false;
        };
        let i = c.src.insts[id];
        let mut args = c.vals(c.src.args(id), self);
        let given = args[plan.at];
        if !plan.is_address {
            self.give(c, plan, i.op, &mut args);
            let tys: List<TypeId> = i.results.iter().map(|v| c.src.values[v]).collect();
            let new = c.out.emit(i.op, i.data, &args, &tys);
            c.out.set_flags(new, i.flags);
            for (k, v) in i.results.iter().enumerate() {
                let new = Val::value(c.out.body().insts[new].results.at(k));
                c.map(v, new);
            }
            return true;
        }
        // The other shaders give these attributes and do not take them.
        let is_taken = i.op == Op::HitObject && i.data == HitStep::Attributes as u32;
        if is_taken && matches!(plan.form, Form::Dummy(_)) {
            return true;
        }
        if plan.place.is_none() && matches!(plan.form, Form::Whole) && self.is_variable(c, given) {
            return false;
        }
        let place = plan.place.unwrap_or_else(|| {
            let ty = self.t.types.ptr(plan.form.ty(plan.ty), Space::Local);
            c.out.val(Op::Var, 0, &[], ty)
        });
        let inside = match plan.form {
            Form::Whole => Some(place),
            Form::Inside(_) => Some(step_into(self.t, &mut c.out, place, 0, plan.ty)),
            Form::Dummy(_) => None,
        };
        if let Some(inside) = inside.filter(|_| !is_taken) {
            let v = c.out.val(Op::Load, 0, &[given], plan.ty);
            c.out.emit(Op::Store, 0, &[inside, v], &[]);
        }
        args[plan.at] = place;
        let new = c.out.emit(i.op, i.data, &args, &[]);
        c.out.set_flags(new, i.flags);
        if let Some(inside) = inside {
            let v = c.out.val(Op::Load, 0, &[inside], plan.ty);
            c.out.emit(Op::Store, 0, &[given, v], &[]);
        }
        true
    }
}

impl Move<'_, '_> {
    /// Whether a call can work on the variable itself.
    fn is_variable(&mut self, c: &Copier<'_, Mono, Mono>, v: Val) -> bool {
        let ty = Facts::<Mono>::ty_of(self.t, &c.out, v);
        match self.t.types.get(ty) {
            Type::Ptr { space, .. } => matches!(space, Space::Local | Space::Private),
            _ => false,
        }
    }
    /// Puts the attributes of a hit where the target wants them.
    fn give(&mut self, c: &mut Copier<'_, Mono, Mono>, plan: &Plan, op: Op, args: &mut List<Val>) {
        let given = args[plan.at];
        if let Some(place) = plan.place {
            // A shader reports hits with one variable only, so there the instruction does not name it.
            match op {
                Op::ReportHit => args.truncate(plan.at),
                _ => args[plan.at] = place,
            }
            if !matches!(plan.form, Form::Dummy(_)) {
                c.out.emit(Op::Store, 0, &[place, given], &[]);
            }
            return;
        }
        args[plan.at] = match plan.form {
            Form::Whole => given,
            Form::Inside(t) => c.out.val(Op::Make, 0, &[given], t),
            Form::Dummy(t) => {
                let zero = Facts::<Mono>::uint(self.t, 0);
                c.out.val(Op::Make, 0, &[zero], t)
            }
        };
    }
}

/// Copies a function whose parameters now point into other memory.
struct Receive<'a, 'b> {
    t: &'a mut Tables<'b>,
}

impl Edit<Mono, Mono> for Receive<'_, '_> {
    fn ty(&mut self, ty: TypeId) -> TypeId {
        ty
    }
    fn constant(&mut self, c: ConstId) -> Val {
        Val::constant(c)
    }
    fn callee(&mut self, f: FuncId) -> FuncId {
        f
    }
    fn inst(&mut self, c: &mut Copier<'_, Mono, Mono>, id: InstId) -> bool {
        if !matches!(c.src.insts[id].op, Op::FieldPtr | Op::ElemPtr) {
            return false;
        }
        let args = c.vals(c.src.args(id), self);
        step_in_other_memory(self.t, c, id, &args)
    }
}
