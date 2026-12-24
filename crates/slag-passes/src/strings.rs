//! Replaces the hash of each text by a number, because shaders have no texts, and checks the texts that remain.

use slag_base::{Diag, Diags, List, Names, Span};
use slag_ir::*;

/// Whether a function takes or gives a text, or something with a text in it. Only the function that calls it can know which one.
pub fn has_text(m: &Module<Mono>, f: FuncId) -> bool {
    let f = &m.funcs[f];
    let has = |t| contains(&m.types, &m.structs, t, |t| t == Type::String);
    let is = |t: TypeId| match m.types.get(t) {
        Type::Ptr { to, .. } => has(to),
        _ => has(t),
    };
    is(f.result) || f.body.params().iter().any(|v| is(f.body.values[v]))
}

/// Computes all hashes in the functions that are used. Gives `None` when a text is not known, and says where.
pub fn hash_texts(
    m: &mut Module<Mono>,
    used: &[FuncId],
    names: &Names,
    diags: &mut Diags,
) -> Option<()> {
    let before = diags.errors();
    for &f in used {
        let body = &m.funcs[f].body;
        for &i in body.order.as_slice() {
            if body.insts[i].op == Op::Abort {
                check_message(m, body, i, diags);
            }
        }
        let is_hash = |i: &InstId| body.insts[*i].op == Op::StringHash;
        if !body.order.as_slice().iter().any(is_hash) {
            continue;
        }
        let mut edit = Hash {
            consts: &mut m.consts,
            names,
            diags,
        };
        m.funcs[f].body = Copier::run(body, &mut edit);
    }
    (diags.errors() == before).then_some(())
}

/// A message has a text that is known now, and numbers.
fn check_message(m: &Module<Mono>, b: &Body<Mono>, i: InstId, diags: &mut Diags) {
    let at = Span::at(b.insts[i].loc, 1);
    let Some((text, values)) = b.args(i).split_first() else {
        return;
    };
    let text = text.as_const().map(|c| m.consts.get(c));
    if !matches!(text, Some(Const::String(_))) {
        let what = "the format string passed to 'abort' must be a string literal.";
        diags.push(Diag::error(55210, at, what).help("write the text between quotes in the call"));
    }
    for v in values {
        let ty = match v.as_value() {
            Some(v) => m.types.get(b.values[v]),
            None => match m
                .consts
                .get(v.as_const().expect("an operand is a value or a constant"))
            {
                Const::Scalar(..) => continue,
                Const::Composite(t, _) | Const::Zero(t) | Const::Undef(t) => m.types.get(*t),
                Const::Calc { ty, .. } => m.types.get(*ty),
                Const::Global(_) | Const::String(_) => Type::String,
            },
        };
        if !matches!(ty, Type::Scalar(_) | Type::Vector(..)) {
            let what = "an argument of this type is not supported in an abort message; only scalar and vector arguments are allowed.";
            let help = "pass its members or elements one by one";
            diags.push(Diag::error(55211, at, what).help(help));
        }
    }
}

struct Hash<'a> {
    consts: &'a mut Consts,
    names: &'a Names,
    diags: &'a mut Diags,
}

impl Edit<Mono, Mono> for Hash<'_> {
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
        if i.op != Op::StringHash {
            return false;
        }
        let args: List<Val> = c.vals(c.src.args(id), self);
        let text = args[0].as_const().and_then(|k| match self.consts.get(k) {
            Const::String(n) => Some(*n),
            _ => None,
        });
        let hash = match text {
            Some(n) => string_hash(self.names.get(n)),
            None => {
                self.diags.push(
                    Diag::error(
                        41023,
                        Span::at(i.loc, 1),
                        "'getStringHash' needs a text that is known when the program is compiled",
                    )
                    .help("pass a string literal"),
                );
                0
            }
        };
        let hash = Scalar::I32.wrap(hash.into());
        let v = Val::constant(self.consts.add(Const::Scalar(Scalar::I32, hash)));
        c.map(i.results.at(0), v);
        true
    }
}
