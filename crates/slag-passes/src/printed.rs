//! Texts that a shader prints for whoever debugs it.
//!
//! Whoever writes the text reads the bits of each value as the format says.
//! So a format that does not fit makes nonsense of that value and of those behind it, and the compiler of Metal refuses it.

use slag_base::{Code, Diag, Diags, List, Map, Names, OncePerPlace, Severity, Span, Text, text};
use slag_ir::printf::{Conversion, Piece, pieces};
use slag_ir::*;

/// The format does not fit the values.
const UNFIT: Code = Code::own(513);

/// Writes each format in the words of the target, and reports those that do not fit their values.
///
/// This comes after the pass that brings every text to the place where it is used.
pub(crate) fn settle(
    m: &mut Module<Mono>,
    used: &[FuncId],
    lang: Lang,
    names: &mut Names,
    diags: &mut Diags,
) -> Option<()> {
    let before = diags.errors();
    check(m, used.iter().copied(), lang, names, diags);
    if diags.errors() != before {
        return None;
    }
    for &f in used {
        let mut new: Map<InstId, Call> = Map::new();
        for id in printed(&m.funcs[f].body) {
            if let Some(call) = written(m, f, id, lang, names) {
                new.insert(id, call);
            }
        }
        if !new.is_empty() {
            m.funcs[f].body = Copier::run(&m.funcs[f].body, &mut Rewrite { new });
        }
    }
    Some(())
}

/// Reports formats that do not fit their values. A format that is not known here is left out.
pub fn check(
    m: &Module<Mono>,
    used: impl Iterator<Item = FuncId>,
    lang: Lang,
    names: &Names,
    diags: &mut Diags,
) {
    // A function that stands in the place of several calls is one mistake.
    let mut once = OncePerPlace::new();
    for f in used {
        let body = &m.funcs[f].body;
        for id in printed(body) {
            let at = body.insts[id].loc;
            let Some(format) = format_of(m, body, id, names) else {
                continue;
            };
            let args = &body.args(id)[1..];
            let types: List<Type> = args.iter().map(|&v| type_of(m, body, v)).collect();
            let mut lost = args.iter().zip(&types);
            let lost = lost.find_map(|(&v, &t)| without_bits(m, v, t));
            let is_lost = lost.is_some();
            let Some(found) = lost.or_else(|| mistake(m, names, format, &types)) else {
                continue;
            };
            if once.is_first(at, ()) {
                let severity = match lang == Lang::Metal || is_lost {
                    true => Severity::Error,
                    false => Severity::Warning,
                };
                let d = Diag::new(severity, UNFIT, Span::at(at, 1), found.what);
                diags.push(d.help(found.help));
            }
        }
    }
}

fn printed(body: &Body<Mono>) -> List<InstId> {
    let all = body.order.as_slice().iter().copied();
    all.filter(|&i| body.insts[i].op == Op::Printf).collect()
}

fn format_of<'a>(
    m: &Module<Mono>,
    body: &Body<Mono>,
    id: InstId,
    names: &'a Names,
) -> Option<&'a str> {
    match m.consts.get(body.args(id)[0].as_const()?) {
        Const::String(n) => Some(names.get(*n)),
        _ => None,
    }
}

/// The type of an operand, where a vector with one component is a number.
fn type_of(m: &Module<Mono>, body: &Body<Mono>, v: Val) -> Type {
    let ty = match v.operand::<ConstId>() {
        Operand::Value(v) => m.ty(body.values[v]),
        Operand::Const(c) => match *m.consts.get(c) {
            Const::Scalar(s, _) => Type::Scalar(s),
            Const::Zero(t)
            | Const::Undef(t)
            | Const::Composite(t, _)
            | Const::Calc { ty: t, .. } => m.ty(t),
            Const::String(_) => Type::String,
            Const::Global(g) => Type::Ptr {
                to: m.globals[g].ty,
                space: m.globals[g].space,
            },
        },
    };
    match ty {
        Type::Vector(s, 1) => Type::Scalar(s),
        t => t,
    }
}

struct Mistake {
    what: Text,
    help: Text,
}

/// What is wrong with a value that has no bits, wherever the format has a place for it. No target can print one or leave it out.
fn without_bits(m: &Module<Mono>, v: Val, t: Type) -> Option<Mistake> {
    let known = v.as_const().map(|c| m.consts.get(c));
    let (what, help) = match (t.without_bytes()?, known) {
        ("a text", Some(Const::Undef(_) | Const::Zero(_))) => {
            ("a text that nothing has set", "give the text a value first")
        }
        ("a text", _) => return None,
        ("a resource", _) => ("a resource", "print a value that is loaded from it"),
        (what, _) => (what, "print a number or a text instead"),
    };
    Some(Mistake {
        what: text!("'printf' cannot print {what}"),
        help: help.into(),
    })
}

/// The first thing that is wrong, and what helps.
fn mistake(m: &Module<Mono>, names: &Names, format: &str, types: &[Type]) -> Option<Mistake> {
    let new = |what: Text, help: Text| Some(Mistake { what, help });
    let mut rest = types.iter();
    let mut wanted = 0;
    for p in pieces(format) {
        let Piece::Value(c) = p else { continue };
        if kind(&c).is_none() {
            let what = match c.letter {
                Some(_) => text!("'{}' in the format stands for nothing", c.word),
                None => text!("the format ends in the middle of '{}'", c.word),
            };
            let help = "write '%%' for the character itself, or a letter such as 'd', 'u', 'x', 'f' or 'g' for a value";
            return new(what, help.into());
        }
        wanted += c.stars as usize + 1;
        for _ in 0..c.stars {
            match rest.next() {
                Some(Type::Scalar(Scalar::I32 | Scalar::U32)) | None => {}
                Some(_) => {
                    let what = text!("a '*' in '{}' stands for a value of type 'int'", c.word);
                    let help = "convert the value to 'int', or write the number into the format";
                    return new(what, help.into());
                }
            }
        }
        // A value that is missing is counted below.
        let Some(&t) = rest.next() else { continue };
        let name = match shown(m, names, t) {
            Some(name) => text!("a value of type '{name}'"),
            None => "a value of this type".into(),
        };
        let Some(own) = usual(t) else {
            let what = text!("'printf' cannot print {name}");
            return new(what, "print its parts one by one".into());
        };
        if !fits(&c, t) {
            let what = text!("'{}' in the format does not fit {name}", c.word);
            return new(what, text!("write '{own}'"));
        }
    }
    if wanted == types.len() {
        return None;
    }
    let places = match wanted {
        0 => "no place for a value".into(),
        1 => "a place for 1 value".into(),
        n => text!("places for {n} values"),
    };
    let what = text!(
        "the format has {places}, but the call gives {}",
        types.len()
    );
    let help = match wanted > types.len() {
        true => "give a value for each '%', or write '%%' for the character itself",
        false => "add a place for each value, for example '%d' or '%f'",
    };
    new(what, help.into())
}

/// What prints a value of a type, if anything does.
fn usual(t: Type) -> Option<Text> {
    let of = |s: Scalar| match (s.is_float(), s.is_signed() || s == Scalar::Bool, s.bits()) {
        (true, ..) => "f",
        (_, true, 64) => "ld",
        (_, false, 64) => "lu",
        (_, true, _) => "d",
        _ => "u",
    };
    Some(match t {
        Type::Scalar(s) => text!("%{}", of(s)),
        Type::Vector(s, n @ 2..=4) => text!("%v{n}{}", of(s)),
        Type::String => "%s".into(),
        Type::Ptr { space, .. } if space.is_device() => "%p".into(),
        _ => return None,
    })
}

/// What a letter prints.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Kind {
    Integer,
    Character,
    Float,
    Text,
    Address,
}

fn kind(c: &Conversion<'_>) -> Option<Kind> {
    Some(match c.letter? {
        'd' | 'i' | 'u' | 'x' | 'X' | 'o' => Kind::Integer,
        'c' => Kind::Character,
        'f' | 'F' | 'e' | 'E' | 'g' | 'G' | 'a' | 'A' => Kind::Float,
        's' => Kind::Text,
        'p' => Kind::Address,
        _ => return None,
    })
}

/// Whether the format prints the type. The size of a number may be wrong, because [`written`] corrects it.
fn fits(c: &Conversion<'_>, t: Type) -> bool {
    let (own, lanes) = match t {
        Type::Scalar(s) if s.is_float() => (Kind::Float, None),
        Type::Scalar(s) if kind(c) == Some(Kind::Character) && s.bits() <= 32 => {
            (Kind::Character, None)
        }
        Type::Scalar(_) => (Kind::Integer, None),
        Type::Vector(s, n) if s.is_float() => (Kind::Float, Some(n.into())),
        Type::Vector(_, n) => (Kind::Integer, Some(n.into())),
        Type::String => (Kind::Text, None),
        _ => (Kind::Address, None),
    };
    kind(c) == Some(own) && c.lanes == lanes
}

/// The name of a type in the source, where it has one.
fn shown(m: &Module<Mono>, names: &Names, t: Type) -> Option<Text> {
    let of = |t: TypeId| shown(m, names, m.ty(t));
    Some(match t {
        Type::Scalar(s) => s.name().into(),
        Type::Vector(s, n) => text!("{}{n}", s.name()),
        Type::Matrix {
            scalar, rows, cols, ..
        } => text!("{}{rows}x{cols}", scalar.name()),
        Type::Array { elem, len, .. } => text!("{}[{len}]", of(elem)?),
        Type::Struct(s) => names.get(m.structs[s].name).into(),
        Type::Ptr { to, .. } => text!("{}*", of(to)?),
        Type::String => "String".into(),
        _ => return None,
    })
}

/// A call in the words of the target.
struct Call {
    format: Val,
    /// The values that are still there, and the types that they get.
    values: List<(Val, Option<TypeId>)>,
}

/// Gives nothing when a call is right as it is.
fn written(
    m: &mut Module<Mono>,
    f: FuncId,
    id: InstId,
    lang: Lang,
    names: &mut Names,
) -> Option<Call> {
    let body = &m.funcs[f].body;
    let format: Text = format_of(m, body, id, names)?.into();
    let mut args = body.args(id)[1..].iter();
    let mut new = Text::new();
    let mut values = List::new();
    let mut is_same = true;
    for p in pieces(&format) {
        let c = match p {
            Piece::Text(t) => {
                new.push_str(t);
                continue;
            }
            Piece::Value(c) => c,
        };
        values.extend(args.by_ref().take(c.stars as usize).map(|&v| (v, None)));
        let Some(&v) = args.next() else {
            // The check has warned about this one.
            return None;
        };
        let mut t = type_of(m, body, v);
        let text = v.as_const().map(|c| m.consts.get(c));
        if let (Some(Const::String(n)), "%s") = (text, c.word) {
            // Neither Metal nor the validation layers of Vulkan print texts.
            for part in names.get(*n).split_inclusive('%') {
                new.push_str(part);
                if part.ends_with('%') {
                    new.push('%');
                }
            }
            is_same = false;
            continue;
        }
        let mut wanted = None;
        if let Type::Vector(s, n) = t
            && lang == Lang::Metal
            && let Some(s) = sign_of(&c, s)
        {
            t = Type::Vector(s, n);
            wanted = Some(m.types.add(t));
            is_same = false;
        }
        let word = match kind(&c) {
            Some(Kind::Integer | Kind::Float) if fits(&c, t) => {
                let letter = c.letter.unwrap_or_default();
                text!("{}{}{letter}", c.head, size(lang, t))
            }
            _ => c.word.into(),
        };
        is_same &= word.as_str() == c.word;
        new.push_str(&word);
        values.push((v, wanted));
    }
    if is_same {
        return None;
    }
    let format = Val::constant(m.consts.add(Const::String(names.add(&new))));
    Some(Call { format, values })
}

/// The integers that a letter asks for, if these are others. Metal does not convert vectors, and knows no letter for those of `bool`.
fn sign_of(c: &Conversion<'_>, s: Scalar) -> Option<Scalar> {
    let is_signed = matches!(c.letter, Some('d' | 'i'));
    if s.is_float() || (s != Scalar::Bool && s.is_signed() == is_signed) {
        return None;
    }
    let bits = if s == Scalar::Bool { 32 } else { s.bits() };
    let is_wanted = |k: &Scalar| k.is_int() && k.is_signed() == is_signed && k.bits() == bits;
    Scalar::ALL.into_iter().find(is_wanted)
}

/// The word for the size of a value, which stands before the letter.
///
/// A number with less than 32 bits becomes one with 32 bits on the way, but a vector does not.
/// On Vulkan only integers with 64 bits have such a word, and the validation layers print nothing at all when they find another one.
fn size(lang: Lang, t: Type) -> &'static str {
    match t {
        Type::Vector(s, _) if lang == Lang::Metal => match s.bits() {
            8 => "hh",
            16 => "h",
            64 => "l",
            _ => "hl",
        },
        Type::Scalar(s) | Type::Vector(s, _) if s.is_int() && s.bits() == 64 => "l",
        _ => "",
    }
}

struct Rewrite {
    new: Map<InstId, Call>,
}

impl Edit<Mono, Mono> for Rewrite {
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
        let Some(call) = self.new.get(&id) else {
            return false;
        };
        c.out.loc = c.src.insts[id].loc;
        let mut args = List::from([call.format]);
        for &(v, wanted) in call.values.iter() {
            let v = match v.as_value() {
                Some(_) => c.val(v, &mut Rewrite { new: Map::new() }),
                None => v,
            };
            args.push(match wanted {
                Some(ty) => c.out.val(Op::Cast, 0, &[v], ty),
                None => v,
            });
        }
        c.out.emit(Op::Printf, 0, &args, &[]);
        true
    }
}
