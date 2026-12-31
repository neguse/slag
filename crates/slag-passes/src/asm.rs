//! Code of one target inside of a program.

pub mod statics;

use slag_base::{Code, Diag, Diags, List, Name, Names, Severity, Span, Text, text};
use slag_ir::spirv::Block;
use slag_ir::*;

/// Code of one target in a program for another.
const ELSEWHERE: Code = Code::own(508);
/// How long the word is that a message about a block marks.
pub(crate) const WIDTH: usize = "spirv_asm".len();

/// What an instruction has whose operands only the target understands.
pub(crate) enum Foreign {
    Block(Block),
    /// The instruction, whose text does not matter here.
    Text(Text),
}

impl Foreign {
    /// `None` for every other instruction. Whoever made the instruction has written the code.
    pub fn of(names: &Names, i: &Inst) -> Option<Foreign> {
        let code = || names.get(Name(i.data));
        match i.op {
            Op::Asm => Some(Foreign::Block(Block::read(code()).unwrap_or_default())),
            Op::Native | Op::NativeRead => {
                Native::of(names, i)?;
                Some(Foreign::Text(Text::from(code())))
            }
            _ => None,
        }
    }
    /// Whether an operand only says which type is meant.
    pub fn takes_type(&self, arg: u32) -> bool {
        match self {
            Foreign::Block(b) => b.takes_type(arg),
            Foreign::Text(data) => Native::read(data).is_some_and(|c| c.is_type(arg)),
        }
    }
    /// Whether an operand leaves no trace in what the target gets, because the code never names it.
    pub fn ignores(&self, arg: u32) -> bool {
        match self {
            Foreign::Block(_) => false,
            Foreign::Text(data) => {
                Native::read(data).is_some_and(|c| c.uses(arg) == 0 && !c.names_type(arg))
            }
        }
    }
    /// Whether nothing is lost without the code when a resource among its operands was never set.
    pub fn may_go(&self, arg: u32) -> bool {
        matches!(self, Foreign::Block(b) if b.assumes_valid && b.takes_value(arg))
    }
    pub fn name(&self) -> &'static str {
        match self {
            Foreign::Block(_) => "'spirv_asm'",
            Foreign::Text(_) => "code of the target",
        }
    }
    /// How much of the source a message about the instruction marks.
    pub fn width(&self) -> usize {
        match self {
            Foreign::Block(_) => WIDTH,
            Foreign::Text(_) => 1,
        }
    }
}

/// Whether code of the target gives a resource. Nobody can name the global that holds it.
pub fn makes_resources(m: &Module<Mono>, order: &[FuncId]) -> bool {
    let makes = |b: &Body<Mono>, i: &Inst| {
        let mut types = i.results.iter().map(|v| b.values[v]);
        i.op.is_foreign() && types.any(|t| crate::facts::has_resource(&m.types, &m.structs, t))
    };
    let mut bodies = order.iter().map(|&f| &m.funcs[f].body);
    bodies.any(|b| b.insts.iter().any(|(_, i)| makes(b, i)))
}

/// Reports a type in a block that no single type of SPIR-V stands for.
///
/// What such a variable holds becomes several variables, and only the block that lies in memory has a type for a buffer.
fn type_of_block(m: &Module<Mono>, args: &[Val], i: &Inst, names: &Names) -> Option<Diag> {
    let code = Foreign::of(names, i)?;
    let what = |mut ty: TypeId| {
        while let Type::Ptr { to, .. } = m.types.get(ty) {
            ty = to;
        }
        let is_struct = contains(&m.types, &m.structs, ty, |t| matches!(t, Type::Struct(_)));
        find_in(&m.types, &m.structs, ty, |t| match t {
            Type::StructuredBuffer { .. }
            | Type::ByteBuffer { .. }
            | Type::ConstantBuffer { .. }
            | Type::ParameterBlock { .. } => Some("a buffer"),
            t if is_struct && t.is_resource() => Some("a struct with resources"),
            _ => None,
        })
    };
    args.iter().enumerate().find_map(|(k, a)| {
        let Const::Undef(ty) = m.consts.get(a.as_const()?) else {
            return None;
        };
        let what = what(*ty).filter(|_| code.takes_type(k as u32))?;
        let help =
            "declare the types of its content and of the pointer to it with 'OpType' instructions";
        let place = Span::at(i.loc, WIDTH);
        Some(Diag::unsupported(
            place,
            text!("{what} as a type in 'spirv_asm'"),
            help,
        ))
    })
}

/// Reports all code of other targets that a target would have to run, and calls of what the program itself calls unsupported.
///
/// It runs when branches that are never taken are gone, so what a `__target_switch` leaves out is no problem.
pub fn refuse(
    m: &Module<Mono>,
    order: &[FuncId],
    platform: &Platform,
    names: &Names,
    diags: &mut Diags,
) {
    let lang = platform.lang.title();
    let is_text = platform.lang.is_text();
    let elsewhere = |at: Span, what: Text, help: Text| {
        Diag::new(Severity::Error, ELSEWHERE, at, what).help(help)
    };
    let is_call = |i: &Inst| {
        let block = Block::read(names.get(Name(i.data)));
        block.is_some_and(|b| b.call.is_some())
    };
    let mut found = List::new();
    // Only DXC makes DXIL from text.
    let text_help = match platform.lang {
        Lang::Dxil => text!("compile for HLSL, and give the result to DXC"),
        _ => text!(
            "write a 'spirv_asm' block instead, or code without '__intrinsic_asm' that '__target_switch' chooses for {lang}"
        ),
    };
    for &f in order {
        let b = &m.funcs[f].body;
        for (id, i) in b.insts.iter() {
            if let Some(d) = Native::of(names, i).and_then(|c| c.lack_of_derivative(i.loc)) {
                found.push(d);
                continue;
            }
            match i.op {
                Op::Asm if platform.lang == Lang::Spirv => {
                    found.extend(type_of_block(m, b.args(id), i, names));
                }
                Op::Asm if platform.lang == Lang::Glsl && is_call(i) => {}
                Op::Asm if platform.lang != Lang::Spirv => found.push(elsewhere(
                    Span::at(i.loc, WIDTH),
                    text!("'spirv_asm' contains SPIR-V, which {lang} cannot run"),
                    text!(
                        "put it into 'case spirv:' of a '__target_switch', and write what {lang} has to do into another case"
                    ),
                )),
                Op::Native | Op::NativeRead if !is_text => found.push(elsewhere(
                    Span::at(i.loc, 1),
                    text!("this is code in the text of a target, which cannot become part of {lang}"),
                    text_help.clone(),
                )),
                Op::Header if !is_text && Header::from_bits(i.data) == Header::Prelude => {
                    found.push(elsewhere(
                        Span::at(i.loc, 1),
                        text!("this writes text before the code, and {lang} has no place for text"),
                        text_help.clone(),
                    ));
                }
                _ => {}
            }
        }
    }
    if !is_text {
        for (_, s) in m.structs.iter() {
            if s.outside.as_ref().is_some_and(|o| o.name.is_some()) {
                found.push(elsewhere(
                    s.span,
                    text!("this type has the name of another one in the text of a target, which cannot become part of {lang}"),
                    text_help.clone(),
                ));
            }
        }
    }
    for d in found {
        diags.push(d);
    }
    if !is_text {
        return;
    }
    let refused = |f: FuncId| {
        let mut insts = m.funcs[f].body.insts.iter();
        insts.find_map(|(_, i)| {
            let code = Native::of(names, i)?;
            code.is_refusal().then_some(code.name)
        })
    };
    for &f in order {
        for (_, i) in m.funcs[f].body.insts.iter() {
            if i.op.names_function()
                && let Some(name) = refused(FuncId(i.data))
            {
                let what =
                    text!("intrinsic operation '{name}' is not supported for the current target");
                let help = text!("give {lang} other code with '__target_switch'");
                diags.push(Diag::error(55204, Span::at(i.loc, 1), what).help(help));
            }
        }
    }
}
