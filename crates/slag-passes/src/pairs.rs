//! Takes textures that carry their own samplers apart.
//!
//! Only the languages of Khronos have such a type.
//! For the others it becomes a struct of a texture and a sampler.
//! The pass for resources then gives each of them a declaration of its own, as it does for every struct with resources.

use crate::facts::{Facts, split};
use crate::resources::Shrunk;
use crate::taken;
use slag_base::{Diag, Diags, List, Map, Name, Names, Set, Span, Text, list};
use slag_ir::*;

const TEXTURE: u32 = 0;
/// For reading without a comparison.
const SAMPLER: u32 = 1;
/// For comparing with a reference value.
/// The two are different types in most languages, and only the uses of a parameter tell which one the host binds there.
/// So the struct has both, and the one that nobody uses goes away with everything else that nobody uses.
const COMPARISON: u32 = 2;

/// What does the same in the languages where the types of samplers differ.
pub const TWO_SAMPLERS: &str =
    "declare a 'Texture2D' with a 'SamplerState' and a 'SamplerComparisonState'";

/// The types of the three fields, and whether the texture is meant for comparing.
type Parts = ([TypeId; 3], bool);

/// Whether a type is what [`separate`] makes of a texture with its own sampler.
pub fn is_pair(types: &Types, structs: &Structs, ty: TypeId) -> bool {
    let Type::Struct(s) = types.get(ty) else {
        return false;
    };
    let is = |k: u32, f: &Field| match types.get(f.ty) {
        Type::Texture(_) => k == TEXTURE,
        Type::Sampler { compare } => k == if compare { COMPARISON } else { SAMPLER },
        _ => false,
    };
    let fields = &structs[s].fields;
    // No struct of a program can get both kinds of samplers from one place of the host.
    fields.len() == 3 && structs[s].declared.is_none() && (0..).zip(fields).all(|(k, f)| is(k, f))
}

/// Which of the two bindings that layout gives to the whole belongs to a field of the struct.
pub fn binding_of(field: u32) -> usize {
    (field != TEXTURE) as usize
}

/// Replaces the types of textures with samplers by structs, and gives both parts to the instructions that need them.
pub fn separate(m: &mut Module<Mono>, lang: Lang, names: &mut Names) {
    let pairs = m.types.iter().filter_map(|(id, t)| match t {
        Type::Texture(t) if t.combined => Some((id, t)),
        _ => None,
    });
    let pairs: List<(TypeId, Texture)> = pairs.collect();
    if pairs.is_empty() {
        return;
    }
    let mut parts: Map<TypeId, Parts> = Map::new();
    let mut new = List::new();
    for (id, t) in pairs {
        let types = [
            m.types.add(Type::Texture(Texture {
                combined: false,
                ..t
            })),
            m.types.add(Type::Sampler { compare: false }),
            m.types.add(Type::Sampler { compare: true }),
        ];
        let fields = ["texture", "sampler", "sampler"];
        let fields = fields.iter().zip(types);
        let s = m.structs.push(StructDef {
            name: names.add("CombinedTexture"),
            fields: fields.map(|(n, ty)| Field::new(names.add(n), ty)).collect(),
            memory: None,
            outside: None,
            keeps: false,
            declared: None,
            span: Span::NONE,
            note: None,
        });
        parts.insert(id, (types, t.depth));
        new.push((id, Type::Struct(s)));
    }
    m.types.replace(&new);
    let (mut t, funcs) = split(m);
    for (_, f) in funcs.iter_mut() {
        f.body = Copier::run(
            &f.body,
            &mut Separate {
                t: &mut t,
                lang,
                parts: &parts,
                names,
            },
        );
    }
}

struct Separate<'a, 'b> {
    t: &'a mut crate::Tables<'b>,
    lang: Lang,
    parts: &'a Map<TypeId, Parts>,
    names: &'a mut Names,
}

/// Which field has this type.
fn part_of(t: Type) -> u32 {
    match t {
        Type::Sampler { compare: true } => COMPARISON,
        Type::Sampler { compare: false } => SAMPLER,
        _ => TEXTURE,
    }
}

impl Separate<'_, '_> {
    /// Fills both fields with the sampler that there is, although it is of only one of the two kinds.
    ///
    /// The pass for resources reports a use of the other one, and otherwise removes it.
    /// An undefined value there would make it leave out what reads with this sampler, without a word.
    fn combine(&mut self, c: &mut Copier<'_, Mono, Mono>, args: &[Val], ty: TypeId) -> Val {
        let from = Facts::<Mono>::ty_of(self.t, &c.out, args[1]);
        let [ordinary, comparing] = [false, true].map(|compare| {
            let to = self.t.types.add(Type::Sampler { compare });
            match to == from {
                true => args[1],
                false => c.out.val(Op::Cast, 0, &[args[1]], to),
            }
        });
        c.out.val(Op::Make, 0, &[args[0], ordinary, comparing], ty)
    }
    /// Text of the target gets the texture and the sampler as two arguments, so all that follow have other numbers.
    fn native(&mut self, c: &mut Copier<'_, Mono, Mono>, id: InstId) -> bool {
        let i = c.src.insts[id];
        let data = Text::from(self.names.get(Name(i.data)));
        let Some(mut code) = Native::read(&data) else {
            return false;
        };
        let count = code.count() as usize;
        let mut params = Text::new();
        let mut args = List::new();
        for (n, &old) in c.src.args(id).iter().enumerate() {
            let v = c.val(old, self);
            let ty = Facts::<Mono>::ty_of(self.t, &c.out, v);
            let Some((types, depth)) = self.parts.get(&ty).filter(|_| n < count) else {
                params.extend(code.params.chars().nth(n));
                args.push(v);
                continue;
            };
            let k = if *depth { COMPARISON } else { SAMPLER };
            args.push(c.out.val(Op::Field, TEXTURE, &[v], types[0]));
            args.push(c.out.val(Op::Field, k, &[v], types[k as usize]));
            params.push_str("vv");
        }
        if params.len() == count {
            return false;
        }
        code.params = &params;
        let data = self.names.add(&code.write()).0;
        let results: List<TypeId> = i.results.iter().map(|v| c.src.values[v]).collect();
        let new = c.out.emit(i.op, data, &args, &results);
        let made: List<Val> = c.out.results(new).iter().map(Val::value).collect();
        for (old, new) in i.results.iter().zip(made) {
            c.map(old, new);
        }
        true
    }
}

impl Edit<Mono, Mono> for Separate<'_, '_> {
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
        let i = c.src.insts[id];
        if i.op.is_native() {
            return self.native(c, id);
        }
        if matches!(i.op, Op::TexCombine | Op::TexPart) {
            let args = c.vals(c.src.args(id), self);
            let result = i.results.at(0);
            let ty = c.src.values[result];
            let new = match i.op {
                Op::TexCombine => self.combine(c, &args, ty),
                _ => {
                    let part = part_of(self.t.types.get(ty));
                    c.out.val(Op::Field, part, &args, ty)
                }
            };
            c.map(result, new);
            return true;
        }
        // Metal has one type for all samplers, and Direct3D asks for the level with either.
        // So these follow what the texture is meant for, because the host binds one sampler for all uses.
        let either = |depth| if depth { COMPARISON } else { SAMPLER };
        let second: Option<fn(bool) -> u32> = match i.op {
            Op::TexSample | Op::TexGather if self.lang == Lang::Metal => Some(either),
            Op::TexSample | Op::TexGather => match Sample::from_bits(i.data).compare {
                true => Some(|_| COMPARISON),
                false => Some(|_| SAMPLER),
            },
            Op::TexLod => Some(either),
            Op::TexLoad
            | Op::TexStore
            | Op::TexSize
            | Op::TexLevels
            | Op::TexSamples
            | Op::TexAtomic => None,
            _ => return false,
        };
        let mut args = c.vals(c.src.args(id), self);
        let pair = args.remove(0);
        let ty = Facts::<Mono>::ty_of(self.t, &c.out, pair);
        let Some((types, depth)) = self.parts.get(&ty) else {
            return false;
        };
        let second = second.map(|k| k(*depth));
        let mut all = list![c.out.val(Op::Field, TEXTURE, &[pair], types[0])];
        if let Some(k) = second {
            all.push(c.out.val(Op::Field, k, &[pair], types[k as usize]));
        }
        all.extend(args);
        let results: List<TypeId> = i.results.iter().map(|v| c.src.values[v]).collect();
        let new = c.out.emit(i.op, i.data, &all, &results);
        c.out.set_flags(new, i.flags);
        let made: List<Val> = c.out.results(new).iter().map(Val::value).collect();
        for (old, new) in i.results.iter().zip(made) {
            c.map(old, new);
        }
        true
    }
}

/// Leaves out one of the two samplers that an exported function takes for each pair.
///
/// A caller has only one. It is the one that the function uses, or that of the kind for which the texture is meant.
pub fn choose_samplers(m: &mut Module<Mono>, shrunk: &Shrunk) {
    let mut gone = Set::new();
    for (_, f) in m.funcs.iter() {
        let held: List<GlobalId> = f.params.iter().filter_map(|p| p.holds).collect();
        if held.is_empty() {
            continue;
        }
        let used = named(m, &f.body);
        for &g in &held {
            let (whole, path) = &shrunk.globals[&g];
            let Some((&k, outer)) = path.split_last() else {
                continue;
            };
            let around = outer
                .iter()
                .fold(m.globals[*whole].ty, |ty, &k| field_of(m, ty, k));
            if k == TEXTURE
                || used.contains(&g)
                || !is_pair(&m.types, &m.structs, inside(m, around))
            {
                continue;
            }
            let part = |k: u32| {
                let is_it = |h: &&GlobalId| {
                    let (w, p) = &shrunk.globals[*h];
                    w == whole && p.split_last() == Some((&k, outer))
                };
                held.iter().find(is_it)
            };
            let meant = part(TEXTURE).map(|t| m.types.get(m.globals[*t].ty));
            let is_meant = matches!(meant, Some(Type::Texture(t)) if t.depth) == (k == COMPARISON);
            let other = part(SAMPLER + COMPARISON - k);
            if !is_meant || other.is_some_and(|h| used.contains(h)) {
                gone.insert(g);
            }
        }
    }
    taken::leave_out(m, &gone);
}

/// The type of a member of a struct, which may lie in a buffer.
fn field_of(m: &Module<Mono>, ty: TypeId, k: u32) -> TypeId {
    match m.types.get(inside(m, ty)) {
        Type::Struct(s) => m.structs[s].fields[k as usize].ty,
        _ => ty,
    }
}

/// What is in the arrays and the constant buffers around a type.
fn inside(m: &Module<Mono>, mut ty: TypeId) -> TypeId {
    while let Type::ConstantBuffer { elem, .. }
    | Type::ParameterBlock { elem, .. }
    | Type::Array { elem, .. } = m.types.get(ty)
    {
        ty = elem;
    }
    ty
}

/// The globals that a body names.
fn named(m: &Module<Mono>, b: &Body<Mono>) -> Set<GlobalId> {
    let all = b.args.as_slice().iter().filter_map(|a| a.as_const());
    let all = all.filter_map(|c| match m.consts.get(c) {
        Const::Global(g) => Some(*g),
        _ => None,
    });
    all.collect()
}

/// Reports samplers that a function uses in both ways, because a declaration has one type.
pub fn check(m: &Module<Mono>, shrunk: &Shrunk, lang: Lang, diags: &mut Diags) {
    let mut reported = Set::new();
    for f in m.roots() {
        let (_, used) = m.reached([f]);
        for (&g, (old, path)) in shrunk.globals.iter() {
            let Some((&SAMPLER, outer)) = path.split_last() else {
                continue;
            };
            let twin = shrunk.globals.iter().find(|(h, (o, p))| {
                // A struct of the program can have two samplers at these places, too, but the host binds them at two places.
                o == old
                    && p.split_last() == Some((&COMPARISON, outer))
                    && m.globals[**h].bindings == m.globals[g].bindings
            });
            let is_mixed = used.contains(&g) && twin.is_some_and(|(h, _)| used.contains(h));
            if is_mixed && reported.insert(*old) {
                let what =
                    "texture with its own sampler that is read both with and without a comparison";
                let d = Diag::absent(m.globals[g].span, lang.device(), what);
                diags.push(d.help(TWO_SAMPLERS));
            }
        }
    }
}
