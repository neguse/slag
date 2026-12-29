//! Which atomic instructions a target has.
//!
//! The library offers more of them than any target has: which exist depends on the numbers and on the memory that holds them.
//! This is the only list, so the emitters write whatever comes to them.

use crate::entry::type_name;
use slag_base::{Diag, Diags, Set, Span, Text, text};
use slag_ir::*;

/// The kind of memory that an address leads to.
pub fn space_of(m: &Module<Mono>, b: &Body<Mono>, place: Val) -> Option<Space> {
    match (place.as_value(), place.as_const()) {
        (Some(v), _) => match m.types.get(b.values[v]) {
            Type::Ptr { space, .. } => Some(space),
            _ => None,
        },
        (_, Some(c)) => match *m.consts.get(c) {
            Const::Global(g) => Some(m.globals[g].space),
            _ => None,
        },
        _ => None,
    }
}

/// Where the number is that an instruction changes.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Home {
    /// Memory of the device.
    Device,
    /// Memory that the threads of a group share.
    Group,
    Texel,
    /// One of the samples that make up a texel.
    Sample,
}

/// What a program asks of an atomic instruction.
#[derive(Clone, Copy, PartialEq, Debug)]
struct Asked {
    op: Atomic,
    /// A number, or several that are changed at once.
    ty: Type,
    home: Home,
    /// Whether somebody reads what was there before.
    is_read: bool,
}

/// Whether a target has an instruction.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Answer {
    Yes,
    /// From this version of its language on.
    Since((u8, u8)),
    No,
}

impl Asked {
    /// Whether the instruction calculates with bits, which only integers have.
    fn is_about_bits(self) -> bool {
        matches!(self.op, Atomic::And | Atomic::Or | Atomic::Xor)
    }
    fn is_extremum(self) -> bool {
        matches!(self.op, Atomic::Min | Atomic::Max)
    }
    fn is_move(self) -> bool {
        matches!(self.op, Atomic::Load | Atomic::Store | Atomic::Exchange)
    }

    fn on(self, lang: Lang) -> Answer {
        use Answer::*;
        let (s, n) = match self.ty {
            Type::Scalar(s) => (s, 1),
            Type::Vector(s, n) => (s, n),
            _ => return No,
        };
        let (bits, is_float) = (s.bits(), s.is_float());
        let compares = self.op == Atomic::CompareExchange;
        if is_float && self.is_about_bits() {
            return No;
        }
        let is_texel = matches!(self.home, Home::Texel | Home::Sample);
        let is_there = match lang {
            Lang::Interp => n == 1,
            // Two or four small floats can be changed at once, but not loaded.
            Lang::Spirv | Lang::Glsl if n > 1 => {
                s == Scalar::F16 && n != 3 && !is_texel && !compares && self.op != Atomic::Load
            }
            _ if n > 1 => false,
            Lang::Spirv | Lang::Glsl => match bits {
                _ if is_float && compares => false,
                32 => true,
                // The formats of images have no such floats.
                64 => !is_float || !is_texel,
                16 => is_float && !is_texel,
                _ => false,
            },
            Lang::Hlsl | Lang::Dxil => match bits {
                _ if self.home == Home::Sample => false,
                32 => !is_float || self.is_move() || compares,
                64 if !is_float => return Since((6, 6)),
                _ => false,
            },
            Lang::Metal => match (bits, self.home) {
                (_, Home::Sample) => false,
                (32, Home::Texel) if !is_float => return Since((3, 1)),
                (32, Home::Device) if is_float && !self.is_extremum() => return Since((3, 0)),
                (32, _) => !is_float,
                // These two give nothing.
                (64, _) if s == Scalar::U64 && self.is_extremum() && !self.is_read => {
                    match self.home {
                        Home::Device => return Since((2, 4)),
                        Home::Texel => return Since((3, 1)),
                        _ => false,
                    }
                }
                _ => false,
            },
            Lang::Wgsl => bits == 32 && !is_float && !is_texel,
        };
        if is_there { Yes } else { No }
    }

    /// What is missing, and what to write instead.
    fn refusal(self, lang: Lang) -> (Text, Text) {
        let name = match self.ty {
            t @ (Type::Scalar(_) | Type::Vector(..)) => type_name(t),
            Type::Struct(_) => "a struct".into(),
            Type::Matrix { .. } => "a matrix".into(),
            Type::Array { .. } => "an array".into(),
            _ => "such a value".into(),
        };
        // What no target has is the same mistake for all of them.
        let is_nowhere = Lang::ALL.iter().all(|&l| self.on(l) == Answer::No);
        let is_metal = lang == Lang::Metal && !is_nowhere;
        let is_wide = matches!(self.ty, Type::Scalar(s) if s.is_int() && s.bits() == 64);
        // What is missing may be only the result.
        let gives = is_metal && is_wide && self.is_extremum() && self.is_read;
        let what = match self.home {
            Home::Sample => "a sample of a texture".into(),
            Home::Texel if lang == Lang::Wgsl => "a texture".into(),
            Home::Texel if gives => text!("a texture of {name} that gives the old value"),
            Home::Texel => text!("a texture of {name}"),
            Home::Group if is_metal => text!("{name} in 'groupshared' memory"),
            _ if gives => text!("{name} that gives the old value"),
            _ => name,
        };
        let has = match lang {
            _ if is_nowhere => "no target has an".into(),
            Lang::Hlsl | Lang::Dxil => "Direct3D has no".into(),
            _ => text!("{} has no", lang.title()),
        };
        let help = match (self.home, self.ty) {
            (Home::Sample, _) => "give each sample an element of a buffer".into(),
            (Home::Texel, _) if lang == Lang::Wgsl => "use an element of a buffer".into(),
            (_, Type::Scalar(Scalar::F32)) => match self.op {
                Atomic::Add | Atomic::Sub | Atomic::Min | Atomic::Max => {
                    "store the bits as 'uint', and repeat 'InterlockedCompareExchange' until no other thread has come in between".into()
                }
                _ => "store the bits as 'uint', and convert them with 'asuint' and 'asfloat'".into(),
            },
            (_, Type::Scalar(_)) => {
                // `case hlsl:` is the one for DXIL as well.
                let lang = if lang == Lang::Dxil { Lang::Hlsl } else { lang };
                text!("give {} other code with '__target_switch'", lang.title())
            }
            _ => "change its numbers one by one".into(),
        };
        (
            text!("{has} atomic instruction '{}' on {what}", self.op.name()),
            help,
        )
    }
}

/// Reports the atomic operations for which the target has no instruction, and those on the variables of a single thread.
///
/// A function has a form for each memory that its callers pass, so the type of an address says where it leads.
/// Gives `None` when the later passes could not go on, because they take values apart that an instruction would need as a whole.
pub fn check(
    m: &Module<Mono>,
    funcs: impl Iterator<Item = FuncId>,
    platform: &Platform,
    diags: &mut Diags,
) -> Option<()> {
    let mut can_go_on = Some(());
    // One other version is the cure for all uses, so the first one stands for them.
    let mut told: Set<Text> = Set::new();
    for f in funcs {
        let b = &m.funcs[f].body;
        for &i in b.order.as_slice() {
            let (inst, args) = (&b.insts[i], b.args(i));
            let Some(&place) = args.first() else {
                continue;
            };
            let at = Span::at(inst.loc, 1);
            let texture = place.as_value().map(|v| m.ty(b.values[v]));
            let home = match (inst.op, texture) {
                (Op::Atomic, _) => match space_of(m, b, place) {
                    Some(Space::Local | Space::Private) => {
                        diags.push(
                            Diag::error(
                                41403,
                                at,
                                "an atomic operation needs memory that other threads can reach",
                            )
                            .here("this changes a variable that only one thread has")
                            .help("declare the variable 'groupshared', use an element of a buffer, or write the operation without atomics"),
                        );
                        continue;
                    }
                    Some(Space::Shared) => Home::Group,
                    _ => Home::Device,
                },
                (Op::TexAtomic, Some(Type::Texture(t))) if t.multisample => Home::Sample,
                (Op::TexAtomic, _) => Home::Texel,
                _ => continue,
            };
            let Some(old) = inst.results.first() else {
                continue;
            };
            let ty = m.ty(b.values[old]);
            // A number that the target does not have at all is reported as such.
            if ty.scalar().is_some_and(|s| !platform.has_scalar(s)) {
                continue;
            }
            if !matches!(ty, Type::Scalar(s) | Type::Vector(s, _) if s != Scalar::Bool) {
                can_go_on = None;
            }
            if ty == Type::Scalar(Scalar::Bool) {
                diags.push(Diag::unsupported(
                    at,
                    "atomic operations on 'bool'",
                    "use a 'uint' that is 0 or 1",
                ));
                continue;
            }
            let reads = |&j: &InstId| b.args(j).iter().any(|a| a.as_value() == Some(old));
            let asked = Asked {
                op: Atomic::from_bits(inst.data),
                ty,
                home,
                is_read: b.order.as_slice().iter().any(reads),
            };
            let lang = platform.lang;
            let (what, help) = match asked.on(lang) {
                Answer::Yes => continue,
                Answer::Since(version) if platform.allows(version) => continue,
                Answer::Since(version) => {
                    let what = match home {
                        Home::Texel => "a texture".into(),
                        _ => type_name(ty),
                    };
                    let what = text!("an atomic instruction on {what}");
                    if told.insert(what.clone()) {
                        diags.push(platform.too_old(version, &what, at));
                    }
                    continue;
                }
                Answer::No => asked.refusal(lang),
            };
            diags.push(Diag::error(55204, at, what).help(help));
        }
    }
    can_go_on
}
