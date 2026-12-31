//! Subpass inputs of Metal, which are inputs of the fragment shader and not resources.
//!
//! What an earlier pass has written arrives as a parameter of the entry point.
//! A `static` variable carries it to the functions that read it.

use crate::entry::type_name;
use crate::facts::split;
use slag_base::{Code, Diag, Diags, List, Map, Names, Severity, Span, list, text};
use slag_ir::*;

pub(crate) const TWO_TYPES: Code = Code::own(501);

/// The global behind an operand, which is either its address or a value that was loaded from there.
fn global_of(m: &Module<Mono>, loads: &Map<ValueId, Val>, v: Val) -> Option<GlobalId> {
    let v = match v.as_value() {
        Some(v) => *loads.get(&v)?,
        None => v,
    };
    match m.consts.get(v.as_const()?) {
        Const::Global(g) => Some(*g),
        _ => None,
    }
}

/// Every resource must be a global of its own by now.
pub fn make_inputs(m: &mut Module<Mono>, platform: &Platform, names: &Names, diags: &mut Diags) {
    if platform.lang != Lang::Metal {
        return;
    }
    // Only what is read arrives, so there is nothing to declare for the others.
    for (_, g) in m.globals.iter_mut() {
        let texture = m.types.texture(g.ty);
        g.is_kept &= texture.is_none_or(|t| t.shape != TexShape::Subpass);
    }
    // The variable for each input, and the loads of each function that it takes the place of.
    let mut vars: Map<GlobalId, GlobalId> = Map::new();
    let mut found: List<(FuncId, Map<InstId, GlobalId>)> = List::new();
    let ids: List<FuncId> = m.funcs.ids().collect();
    for f in ids {
        let b = &m.funcs[f].body;
        let mut loads: Map<ValueId, Val> = Map::new();
        let mut reads: List<(InstId, Option<GlobalId>)> = List::new();
        for &i in b.order.as_slice() {
            let inst = &b.insts[i];
            match inst.op {
                Op::Load => {
                    if let (Some(r), Some(&a)) = (inst.results.first(), b.args(i).first()) {
                        loads.insert(r, a);
                    }
                }
                Op::SubpassLoad => reads.push((i, global_of(m, &loads, b.args(i)[0]))),
                _ => {}
            }
        }
        let mut here: Map<InstId, GlobalId> = Map::new();
        for (i, g) in reads {
            let Some(g) = g else {
                let d = Diag::absent(
                    Span::at(b.insts[i].loc, 1),
                    "Metal",
                    "arrays of subpass inputs",
                );
                diags.push(d.help("declare a parameter for each of them"));
                continue;
            };
            let global = m.globals[g].clone();
            let Type::Texture(t) = m.types.get(global.ty) else {
                continue;
            };
            let attachment = BindClass::InputAttachment;
            if !global.bindings.iter().any(|b| b.class == attachment) {
                let place = match m.funcs[f].inline.is_exported() {
                    true => "a parameter of an exported function",
                    false => "in a parameter block",
                };
                let what = text!(
                    "the subpass input '{}' is {place}, but on Metal it is an input of the shader",
                    names.get(global.name)
                );
                diags.push(Diag::error(56109, global.span, what).help(
                    "declare it at the outermost level or as a parameter of the entry point",
                ));
                continue;
            }
            let var = match vars.get(&g) {
                Some(&v) => v,
                None => {
                    if t.multisample {
                        let what = text!(
                            "'SubpassLoad' of '{}' always gives the sample for which the shader runs on Metal, whatever its argument says",
                            names.get(global.name)
                        );
                        let at = Span::at(m.funcs[f].body.insts[i].loc, 1);
                        diags.push(
                            Diag::warning(56107, at, what)
                                .note(global.span, "the input is declared here")
                                .help("pass 'SV_SampleIndex' if that is the sample that you want"),
                        );
                    }
                    let v = m.globals.push(Global {
                        ty: t.elem,
                        kind: GlobalKind::Static,
                        space: Space::Private,
                        bindings: List::new(),
                        note: None,
                        ..global
                    });
                    vars.insert(g, v);
                    v
                }
            };
            here.insert(i, var);
        }
        if !here.is_empty() {
            found.push((f, here));
        }
    }
    if vars.is_empty() {
        return;
    }
    for (f, reads) in &found {
        let addresses: Map<InstId, Val> =
            reads.iter().map(|(&i, &g)| (i, m.global_addr(g))).collect();
        let (_, funcs) = split(m);
        let body = Copier::run(&funcs[*f].body, &mut Reads { addresses });
        funcs[*f].body = body;
    }
    let mut done: List<FuncId> = List::new();
    let entries: List<FuncId> = m.entries.iter().map(|(_, e)| e.func).collect();
    for f in entries {
        if !done.contains(&f) {
            done.push(f);
            take_inputs(m, f, &vars, names, diags);
            check_outputs(m, f, names, diags);
        }
    }
}

/// Gives an entry point a parameter for each attachment that it or something it calls reads.
fn take_inputs(
    m: &mut Module<Mono>,
    f: FuncId,
    vars: &Map<GlobalId, GlobalId>,
    names: &Names,
    diags: &mut Diags,
) {
    let (_, used) = m.reached([f]);
    let old = m.funcs[f].body.clone();
    let mut types: List<TypeId> = old.params().iter().map(|v| old.values[v]).collect();
    // The variables, and which of the new parameters each of them gets.
    let mut given: List<(Val, usize)> = List::new();
    let mut taken: List<(u32, GlobalId)> = List::new();
    for (&from, &var) in vars.iter().filter(|(_, v)| used.contains(v)) {
        let g = &m.globals[from];
        let mut bindings = g.bindings.iter();
        let at = bindings.find(|b| b.class == BindClass::InputAttachment);
        let index = at.map_or(0, |b| b.index);
        // Several names for one attachment share its value.
        if let Some(k) = taken.iter().position(|(i, _)| *i == index) {
            let first = &m.globals[taken[k].1];
            let types = [first, g].map(|g| m.types.get(g.ty));
            let elems = types.map(|t| match t {
                Type::Texture(t) => m.types.get(t.elem),
                t => t,
            });
            if elems[0] != elems[1] {
                let [one, other] = elems.map(type_name);
                let what = text!(
                    "the subpass inputs '{}' and '{}' read attachment {index} as '{one}' and as '{other}', but Metal has one type for it",
                    names.get(first.name),
                    names.get(g.name)
                );
                diags.push(
                    Diag::new(Severity::Error, TWO_TYPES, g.span, what)
                        .note(first.span, "the first input is declared here")
                        .help(text!("declare it as '{one}', or read another attachment")),
                );
                continue;
            }
            let address = m.global_addr(var);
            given.push((address, k));
            continue;
        }
        taken.push((index, from));
        let io = Io {
            semantic: g.name,
            index,
            system: Some(System::Target),
            ..Io::default()
        };
        types.push(m.globals[var].ty);
        let param = Param {
            name: g.name,
            io: Some(io),
            ..Param::default()
        };
        m.funcs[f].params.push(param);
        let address = m.global_addr(var);
        given.push((address, taken.len() - 1));
    }
    if given.is_empty() {
        return;
    }
    let first = old.params().iter().count();
    let mut b = Builder::new(&types);
    for &(address, k) in &given {
        let v = b.param(first + k);
        b.emit(Op::Store, 0, &[address, v], &[]);
    }
    let mut c = Copier::new(&old, b);
    for (i, v) in old.params().iter().enumerate() {
        let new = c.out.param(i);
        c.map(v, new);
    }
    let mut same = Reads {
        addresses: Map::new(),
    };
    c.region_insts(old.root, &mut same);
    m.funcs[f].body = c.out.finish();
}

/// An attachment has one type in a shader of Metal, whether it is read or written.
fn check_outputs(m: &Module<Mono>, f: FuncId, names: &Names, diags: &mut Diags) {
    let f = &m.funcs[f];
    let target = |io: &Option<Io>| io.filter(|io| io.system == Some(System::Target));
    // An output with a semantic of its own goes to the attachment with the number of its location.
    let written = |io: &Option<Io>| match io.as_ref()?.system {
        Some(_) => target(io).map(|io| io.index),
        None => io.as_ref()?.location,
    };
    let outputs: List<(u32, TypeId)> = match (m.types.get(f.result), written(&f.result_io)) {
        (_, Some(n)) => list![(n, f.result)],
        (Type::Struct(s), None) => {
            let fields = m.structs[s].fields.iter();
            fields
                .filter_map(|p| Some((written(&p.io)?, p.ty)))
                .collect()
        }
        _ => List::new(),
    };
    for (p, v) in f.params.iter().zip(f.body.params().iter()) {
        let Some(io) = target(&p.io) else { continue };
        let read = f.body.values[v];
        let same = outputs.iter().find(|(n, _)| *n == io.index);
        if let Some(&(n, written)) = same.filter(|(_, t)| *t != read) {
            let [read, written] = [read, written].map(|t| type_name(m.types.get(t)));
            let name = names.get(p.name);
            diags.push(
                Diag::new(
                    Severity::Error,
                    TWO_TYPES,
                    f.span,
                    text!("the subpass input '{name}' reads attachment {n} as '{read}', and the shader writes it as '{written}', but Metal has one type for both"),
                )
                .help(text!("declare the output as '{read}', or read another attachment")),
            );
        }
    }
}

/// Reads variables instead of subpass inputs.
struct Reads {
    addresses: Map<InstId, Val>,
}

impl Edit<Mono, Mono> for Reads {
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
        let Some(&at) = self.addresses.get(&id) else {
            return false;
        };
        let result = c.src.insts[id].results.at(0);
        let v = c.out.val(Op::Load, 0, &[at], c.src.values[result]);
        c.map(result, v);
        true
    }
}
