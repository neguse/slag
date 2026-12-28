//! Resources that get their type where the program uses them.
//!
//! One place of the host then stands for several variables, one for each type, as Vulkan allows it.
//! A struct with a field for each type says just that, because whoever takes the struct apart makes a variable for each field.
//! Layout has seen the resource before this pass, so all fields have the place that it gave to the whole.

use crate::facts::{Facts, Tables, split};
use slag_base::{Diag, Diags, List, Name, Span, text};
use slag_ir::*;

/// Makes all untyped resources such structs.
pub fn settle(m: &mut Module<Mono>, lang: Lang, diags: &mut Diags) {
    let is_untyped = |(_, t): &(TypeId, Type)| matches!(t, Type::Untyped { .. });
    let all: List<(TypeId, Type)> = m.types.iter().filter(is_untyped).collect();
    if all.is_empty() {
        return;
    }
    let mut wanted = Wanted::default();
    let (mut t, funcs) = split(m);
    for (_, f) in funcs.iter_mut() {
        let mut edit = Choose {
            t: &mut t,
            wanted: &mut wanted,
            lang,
            diags,
        };
        f.body = Copier::run(&f.body, &mut edit);
    }
    for (id, t) in all {
        let types = match t {
            Type::Untyped { sampler: true } => &wanted.samplers,
            _ => &wanted.others,
        };
        // Nobody uses it, so it goes away like every other parameter without a use.
        if types.is_empty() {
            continue;
        }
        let s = m.structs.push(StructDef {
            name: Name::NONE,
            // They are all called like the parameter.
            fields: types.iter().map(|&t| Field::new(Name::NONE, t)).collect(),
            memory: None,
            outside: None,
            keeps: false,
            note: None,
            span: Span::NONE,
        });
        m.types.replace(&[(id, Type::Struct(s))]);
    }
}

/// The types that the program chooses, in the order of the fields.
#[derive(Default)]
struct Wanted {
    others: List<TypeId>,
    samplers: List<TypeId>,
}

struct Choose<'a, 'b> {
    t: &'a mut Tables<'b>,
    wanted: &'a mut Wanted,
    lang: Lang,
    diags: &'a mut Diags,
}

impl Edit<Mono, Mono> for Choose<'_, '_> {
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
        if i.op != Op::ResourceAs {
            return false;
        }
        if !matches!(self.lang, Lang::Spirv | Lang::Glsl) {
            let lang = self.lang.title();
            let what = text!("a descriptor whose type the program chooses in {lang}");
            let d = Diag::unsupported(Span::at(i.loc, 1), what);
            self.diags
                .push(d.help("declare a parameter with the type of the resource"));
        }
        let args = c.vals(c.src.args(id), self);
        let v = i.results.at(0);
        let ty = c.src.values[v];
        let from = Facts::<Mono>::ty_of(self.t, &c.out, args[0]);
        let types = match self.t.types.get(from) {
            Type::Untyped { sampler: true } => &mut self.wanted.samplers,
            _ => &mut self.wanted.others,
        };
        let k = types.iter().position(|t| *t == ty).unwrap_or_else(|| {
            types.push(ty);
            types.len() - 1
        });
        let field = c.out.val(Op::Field, k as u32, &args, ty);
        c.map(v, field);
        true
    }
}
