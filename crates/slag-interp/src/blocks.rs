//! Writes what `spirv_asm` blocks do with the instructions of the IR, because those are all that runs here.
//!
//! Every line of a block becomes its counterparts, one after the other. Nothing here guesses:
//! an instruction without a counterpart, or with operands that do not fit to it, is reported with its name.

mod ops;
mod textures;

use slag_base::{Diag, Diags, List, Map, Name, Names, Span, Table, Text, text};
use slag_ir::spirv::grammar::kind;
use slag_ir::spirv::{self, Block, Line, Opcode, Part, Target};
use slag_ir::*;

/// How long the word is that a message about a block marks.
const WIDTH: usize = "spirv_asm".len();

/// Whether [`translate`] has something to do.
pub fn has_blocks<P: Expanded>(m: &Module<P>) -> bool {
    m.funcs.iter().any(|(_, f)| contains_block(&f.body))
}

fn contains_block<P: Expanded>(b: &Body<P>) -> bool {
    let is_code = |i: &Inst| i.op.is_foreign() || i.op == Op::Header;
    b.insts.iter().any(|(_, i)| is_code(i))
}

/// Replaces all code of single targets. For what the CPU cannot run in a needed function there is a message.
pub fn translate<P: Expanded>(
    m: &mut Module<P>,
    needed: &[FuncId],
    names: &mut Names,
    diags: &mut Diags,
) {
    let mut is_needed = Table::new();
    is_needed.resize(m.funcs.len(), false);
    for &f in needed {
        is_needed[f] = true;
    }
    for f in m.funcs.ids() {
        if !contains_block(&m.funcs[f].body) {
            continue;
        }
        let old = m.funcs[f].body.clone();
        // Nobody runs the others, but the interpreter knows no code of a target anywhere.
        let mut unheard = Diags::new();
        let diags = match is_needed[f] {
            true => &mut *diags,
            false => &mut unheard,
        };
        let mut blocks = Blocks { m, names, diags };
        let new = Copier::run(&old, &mut blocks);
        m.funcs[f].body = new;
    }
}

struct Blocks<'a, P: Expanded> {
    m: &'a mut Module<P>,
    names: &'a mut Names,
    diags: &'a mut Diags,
}

impl<P: Expanded> Edit<P, P> for Blocks<'_, P> {
    fn ty(&mut self, ty: TypeId) -> TypeId {
        ty
    }
    fn constant(&mut self, c: ConstId) -> Val {
        Val::constant(c)
    }
    fn callee(&mut self, f: FuncId) -> FuncId {
        f
    }
    fn inst(&mut self, copy: &mut Copier<'_, P, P>, id: InstId) -> bool {
        let i = copy.src.insts[id];
        if i.op.is_native() || i.op == Op::Header {
            return self.text(copy, id);
        }
        if i.op != Op::Asm {
            return false;
        }
        let code = Block::read(self.names.get(Name(i.data))).unwrap_or_default();
        let mut args = List::new();
        for &a in copy.src.args(id) {
            let ty = self.m.val_type(copy.src, a);
            args.push(Typed {
                v: copy.val(a, self),
                ty,
            });
        }
        let mut lines = Lines {
            m: self.m,
            names: self.names,
            out: &mut copy.out,
            args,
            ids: Map::new(),
        };
        let mut result = None;
        for l in &code.lines {
            if lines.out.ended() {
                return true;
            }
            let Some(known) = lines.line(l) else {
                let name = match l.op {
                    Opcode::Op(_) => text!("Op{}", l.op.name()),
                    Opcode::Truncate => text!("'__truncate'"),
                };
                let what = text!("{name} with these operands on the CPU");
                self.diags.push(Diag::unsupported(
                    Span::at(i.loc, WIDTH),
                    what,
                    crate::ELSEWHERE,
                ));
                break;
            };
            match &l.target {
                Some(Target::Id(name)) => {
                    lines.ids.insert(name.clone(), known);
                }
                Some(Target::Result) => result = Some(known),
                None => {}
            }
        }
        if let Some(old) = i.results.first() {
            let ty = copy.src.values[old];
            let given = match result {
                Some(Known::Value(v)) if v.ty == ty => v.v,
                // What has no value here has been reported, unless it is the result itself.
                None => lines.undefined(ty).v,
                Some(_) => {
                    let what = "such a result of 'spirv_asm' on the CPU";
                    self.diags.push(Diag::unsupported(
                        Span::at(i.loc, WIDTH),
                        what,
                        crate::ELSEWHERE,
                    ));
                    lines.undefined(ty).v
                }
            };
            copy.map(old, given);
        }
        true
    }
}

impl<P: Expanded> Blocks<'_, P> {
    /// Reports text of the target. What a file needs around such text means nothing without it, so that goes.
    fn text(&mut self, copy: &mut Copier<'_, P, P>, id: InstId) -> bool {
        let i = copy.src.insts[id];
        let Some(code) = Native::of(self.names, &i) else {
            return true;
        };
        let what = text!("the text that '{}' has for the CPU", code.name);
        let lack = code.lack_of_derivative(i.loc);
        self.diags.push(
            lack.unwrap_or_else(|| Diag::unsupported(Span::at(i.loc, 1), what, crate::ELSEWHERE)),
        );
        for old in i.results.iter() {
            let undefined = self.m.consts.add(Const::Undef(copy.src.values[old]));
            copy.map(old, Val::constant(undefined));
        }
        true
    }
}

#[derive(Clone, Copy)]
struct Typed {
    v: Val,
    ty: TypeId,
}

/// What the result of a line is.
#[derive(Clone)]
enum Known {
    Value(Typed),
    Type(TypeId),
    /// A texture together with its sampler.
    Sampled(Typed, Typed),
    Text(Name),
    Set(spirv::Set),
    Nothing,
}

/// What an instruction expects from the numbers that it works with.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Numbers {
    Floats,
    /// The instruction treats the bits the same with and without a sign.
    Integers,
    Signed,
    Unsigned,
    Bools,
}

struct Lines<'a, P: Expanded> {
    m: &'a mut Module<P>,
    names: &'a mut Names,
    out: &'a mut Builder<P>,
    args: List<Typed>,
    ids: Map<Text, Known>,
}

impl<P: Expanded> Lines<'_, P> {
    fn undefined(&mut self, ty: TypeId) -> Typed {
        let v = Val::constant(self.m.consts.add(Const::Undef(ty)));
        Typed { v, ty }
    }
    fn uint(&mut self, n: u32) -> Typed {
        let ty = self.m.types.scalar(Scalar::U32);
        let v = self.m.uint(n);
        Typed { v, ty }
    }
    fn emit(&mut self, op: Op, data: u32, args: &[Typed], ty: TypeId) -> Typed {
        let args: List<Val> = args.iter().map(|a| a.v).collect();
        let v = self.out.val(op, data, &args, ty);
        Typed { v, ty }
    }
    fn shape(&self, ty: TypeId) -> Option<(Scalar, u8, u8)> {
        Some(match self.m.ty(ty) {
            Type::Scalar(s) => (s, 0, 1),
            Type::Vector(s, n) => (s, 0, n),
            Type::Matrix {
                scalar, rows, cols, ..
            } => (scalar, rows, cols),
            _ => return None,
        })
    }
    /// The value as an instruction wants its numbers.
    fn take(&mut self, v: Typed, as_: Numbers) -> Option<Typed> {
        let (s, ..) = self.shape(v.ty)?;
        let fits = match as_ {
            Numbers::Floats => s.is_float(),
            Numbers::Bools => s == Scalar::Bool,
            _ => s.is_int(),
        };
        if !fits {
            return None;
        }
        let ty = match as_ {
            Numbers::Signed => self.m.types.with_scalar(v.ty, s.signed()),
            Numbers::Unsigned => self.m.types.with_scalar(v.ty, s.unsigned()),
            _ => v.ty,
        };
        self.give(v, ty)
    }
    /// The same bits as a type that differs only in what SPIR-V does not distinguish.
    fn give(&mut self, v: Typed, ty: TypeId) -> Option<Typed> {
        if v.ty == ty {
            return Some(v);
        }
        let (from, to) = (self.shape(v.ty)?, self.shape(ty)?);
        if (from.1, from.2) != (to.1, to.2) {
            return None;
        }
        // The order of a matrix in memory says nothing about its value.
        if from.0 == to.0 {
            return Some(self.emit(Op::Cast, 0, &[v], ty));
        }
        let is_sign = from.0.is_int() && to.0.is_int() && from.0.bits() == to.0.bits();
        (is_sign && from.1 == 0).then(|| self.emit(Op::BitCast, 0, &[v], ty))
    }

    // Operands.

    fn type_of(&mut self, p: &Part) -> Option<TypeId> {
        Some(match p {
            Part::Type(n) => self.args.get(*n as usize)?.ty,
            Part::Id(name) => match self.ids.get(name)? {
                Known::Type(t) => *t,
                _ => return None,
            },
            Part::SampledType(n) => {
                let ty = self.args.get(*n as usize)?.ty;
                self.four_of(ty)?
            }
            Part::ImageType(n) => {
                let ty = self.args.get(*n as usize)?.ty;
                let Type::Texture(t) = self.m.ty(ty) else {
                    return None;
                };
                let alone = Texture {
                    combined: false,
                    ..t
                };
                self.m.types.add(Type::Texture(alone))
            }
            _ => return None,
        })
    }
    fn value(&mut self, p: &Part) -> Option<Typed> {
        match p {
            Part::Value(n) | Part::Address(n) => self.args.get(*n as usize).copied(),
            Part::Id(name) => match self.ids.get(name)? {
                Known::Value(v) => Some(*v),
                _ => None,
            },
            Part::Constant(n) => Some(self.uint(*n)),
            Part::Texel(n) => {
                let v = *self.args.get(*n as usize)?;
                let to = self.four_of(v.ty)?;
                self.resize(v, to)
            }
            _ => None,
        }
    }
    fn values(&mut self, parts: &[Part]) -> Option<List<Typed>> {
        parts.iter().map(|p| self.value(p)).collect()
    }
    /// An address, and the type of what is there.
    fn place(&mut self, p: &Part) -> Option<(Typed, TypeId)> {
        let v = self.value(p)?;
        match self.m.ty(v.ty) {
            Type::Ptr { to, .. } => Some((v, to)),
            _ => None,
        }
    }
    /// A number that is known now.
    fn number(&mut self, p: &Part) -> Option<u64> {
        if let Part::Number(n) = p {
            return Some(*n as u64);
        }
        let v = match p {
            Part::Immediate(n) => *self.args.get(*n as usize)?,
            p => self.value(p)?,
        };
        match self.m.consts.get(v.v.as_const()?) {
            Const::Scalar(_, bits) => Some(*bits),
            Const::Zero(_) => Some(0),
            _ => None,
        }
    }

    /// The type of the four numbers that a texture instruction gives or takes.
    fn four_of(&mut self, ty: TypeId) -> Option<TypeId> {
        let (s, ..) = self.shape(ty)?;
        let s = match s {
            s if s.bits() == 64 => s,
            s if s.is_float() => Scalar::F32,
            s if s.is_signed() => Scalar::I32,
            _ => Scalar::U32,
        };
        Some(self.m.types.vector(s, 4))
    }
    /// A vector with more or fewer components of another type. The new ones have no known value.
    fn resize(&mut self, v: Typed, ty: TypeId) -> Option<Typed> {
        let ((from, 0, n), (to, 0, wanted)) = (self.shape(v.ty)?, self.shape(ty)?) else {
            return None;
        };
        let mut v = v;
        if n > wanted {
            let first: List<u32> = (0..wanted as u32).collect();
            let ty = self.m.types.vector(from, wanted as u32);
            v = self.emit(Op::Swizzle, Swizzle::new(&first).0, &[v], ty);
        } else if n < wanted {
            let one = self.m.types.scalar(from);
            let none = self.undefined(one);
            let mut parts = List::from([v]);
            parts.extend((n..wanted).map(|_| none));
            let ty = self.m.types.vector(from, wanted as u32);
            v = self.emit(Op::Make, 0, &parts, ty);
        }
        Some(match from == to {
            true => v,
            false => self.emit(Op::Cast, 0, &[v], ty),
        })
    }

    fn line(&mut self, l: &Line) -> Option<Known> {
        let Opcode::Op(number) = l.op else {
            let [to, _, v] = &l.parts[..] else {
                return None;
            };
            let (to, v) = (self.type_of(to)?, self.value(v)?);
            if self.shape(to)?.2 > self.shape(v.ty)?.2 {
                return None;
            }
            return self.resize(v, to).map(Known::Value);
        };
        let has_type = spirv::outline(spirv::op_row(number as u32)?.pattern).has_type;
        let name = l.op.name();
        if let Some(k) = self.declaration(name, &l.parts) {
            return Some(k);
        }
        if !has_type {
            self.effect(name, &l.parts)?;
            return Some(Known::Nothing);
        }
        let (first, parts) = l.parts.split_first()?;
        match name {
            "SampledImage" => {
                let [texture, sampler] = parts else {
                    return None;
                };
                let (t, s) = (self.value(texture)?, self.value(sampler)?);
                let fits = matches!(self.m.ty(t.ty), Type::Texture(t) if !t.combined)
                    && matches!(self.m.ty(s.ty), Type::Sampler { .. });
                return fits.then_some(Known::Sampled(t, s));
            }
            "ExtInst" => return self.extended(first, parts),
            _ => {}
        }
        let ty = self.type_of(first)?;
        let v = match name.starts_with("Image") {
            true => self.texture(name, parts, ty)?,
            false => self.compute(name, parts, ty)?,
        };
        self.fit(v, ty).map(Known::Value)
    }
    /// The result of a line has the type that the line names, or for an address one that leads to the same.
    fn fit(&mut self, v: Typed, ty: TypeId) -> Option<Typed> {
        match (self.m.ty(v.ty), self.m.ty(ty)) {
            (Type::Ptr { to: a, .. }, Type::Ptr { to: b, .. }) => (a == b).then_some(v),
            (Type::Texture(_), _) => Some(v),
            _ => self.give(v, ty),
        }
    }

    /// Lines that say something about the module, and do nothing when the block runs.
    fn declaration(&mut self, name: &str, parts: &[Part]) -> Option<Known> {
        Some(match (name, parts) {
            (
                "Nop" | "Capability" | "Extension" | "Name" | "MemberName" | "Source" | "Line"
                | "NoLine" | "ModuleProcessed" | "SourceExtension",
                _,
            ) => Known::Nothing,
            ("Decorate", [_, what, ..]) => {
                let what = self.number(what)? as u32;
                // Others change what an instruction gives, or belong to variables that nothing here has.
                let harmless = [
                    "RelaxedPrecision",
                    "Restrict",
                    "Aliased",
                    "Volatile",
                    "Coherent",
                    "NonWritable",
                    "NonReadable",
                    "NoContraction",
                    "NonUniform",
                    "NoSignedWrap",
                    "NoUnsignedWrap",
                ];
                harmless
                    .contains(&spirv::enum_row(kind::Decoration, what)?.name)
                    .then_some(Known::Nothing)?
            }
            ("String", [Part::Str(s)]) => Known::Text(self.names.add(s)),
            ("ExtInstImport", [Part::Str(s)]) => Known::Set(spirv::set_of(s)?),
            ("TypeVoid", _) => Known::Type(self.m.types.add(Type::Void)),
            ("TypeBool", _) => Known::Type(self.m.types.scalar(Scalar::Bool)),
            ("TypeInt", [bits, sign]) => {
                let s = match self.number(bits)? {
                    8 => Scalar::I8,
                    16 => Scalar::I16,
                    32 => Scalar::I32,
                    64 => Scalar::I64,
                    _ => return None,
                };
                let is_signed = self.number(sign)? != 0;
                let s = if is_signed { s } else { s.unsigned() };
                Known::Type(self.m.types.scalar(s))
            }
            ("TypeFloat", [bits]) => {
                let s = match self.number(bits)? {
                    16 => Scalar::F16,
                    32 => Scalar::F32,
                    64 => Scalar::F64,
                    _ => return None,
                };
                Known::Type(self.m.types.scalar(s))
            }
            ("TypeVector", [of, count]) => {
                let (of, count) = (self.type_of(of)?, self.number(count)?);
                let (Type::Scalar(s), 2..=4) = (self.m.ty(of), count) else {
                    return None;
                };
                Known::Type(self.m.types.vector(s, count as u32))
            }
            ("TypeMatrix", [of, count]) => {
                let (of, count) = (self.type_of(of)?, self.number(count)?);
                let (Type::Vector(scalar, cols), 2..=4) = (self.m.ty(of), count) else {
                    return None;
                };
                // The columns of SPIR-V are the rows of the source language.
                Known::Type(self.m.types.add(Type::Matrix {
                    scalar,
                    rows: count as u8,
                    cols,
                    major: Major::Row,
                }))
            }
            ("TypeArray", [of, count]) => {
                let (of, count) = (self.type_of(of)?, self.number(count)?);
                Known::Type(self.m.types.array(of, u32::try_from(count).ok()?))
            }
            ("TypePointer", [_, to]) => {
                let to = self.type_of(to)?;
                // Where it leads to follows from the address itself.
                Known::Type(self.m.types.ptr(to, Space::Local))
            }
            // Only the type of a pair, which has none here.
            ("TypeSampledImage", _) => Known::Nothing,
            _ => return None,
        })
    }
}
