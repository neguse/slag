//! The call of a function that is one instruction of SPIR-V, as `[[vk::spirv_instruction(12, "GLSL.std.450")]]` says.
//!
//! It becomes the same [`Block`] as code in `spirv_asm`, so everything that is checked there is checked here too.

use slag_base::{Code, Diag, List, Name, Severity, Text, text};
use slag_ir::spirv::grammar::kind;
use slag_ir::spirv::{self, Block, Home, Line, Opcode, Part, Target, Walk};
use slag_ir::{Body, InstId, Mono, Pass, Sym, TermId, Val};
use slag_lower::GenericParam;
use slag_sema::{Instruction, REFUSED, World};

/// The parameters or the result of the function do not fit to the instruction.
const MISFIT: Code = Code::own(202);

/// What imports the set of extended instructions, for those that have no word of their own in a block.
const SET: &str = "set";

fn values(n: usize) -> Text {
    match n {
        0 => "no value".into(),
        1 => "one value".into(),
        n => text!("{n} values"),
    }
}

/// Whether an argument of a block that may differ from call to call becomes a part of an instruction.
pub(crate) fn wants_numbers(w: &World, body: &Body<Mono>, i: InstId) -> bool {
    let block = Block::read(w.name(Name(body.insts[i].data)));
    let is_open = |p: &Part| match *p {
        Part::Immediate(n) => !body.args(i)[n as usize].is_const(),
        _ => false,
    };
    block.is_some_and(|b| b.call.is_some() || b.lines.iter().any(|l| l.parts.iter().any(is_open)))
}

/// Writes the block for a function with these parameters. A type that it needs becomes one more argument.
///
/// `None` when the instruction does not exist or takes something else, which has been reported at the attribute.
pub(crate) fn block(
    w: &mut World,
    s: Sym,
    what: Instruction,
    params: &[GenericParam],
    result: TermId,
) -> Option<(Block, List<Val>)> {
    let name = text!("{}", w.name_in_program(s));
    let mut lines = List::new();
    let mut parts = List::new();
    let result_type = Part::Type(params.len() as u32);
    let mut walk;
    let (op, spelling, gives);
    if let Some(set) = what.set {
        let set_name = Text::from(w.name(set));
        let Some(set) = spirv::set_of(&set_name) else {
            let what_is = text!("there is no set of extended instructions '{set_name}'");
            let help = "write a known one, such as \"GLSL.std.450\", or one that starts with \"NonSemantic.\"";
            let d = Diag::new(Severity::Error, MISFIT, what.set_at, what_is);
            w.diags.push(d.help(help));
            return None;
        };
        let known = what
            .number
            .filter(|&n| spirv::is_nonsemantic(set) || spirv::ext_row(set, n).is_some());
        let Some(number) = known else {
            let what_is = text!("'{set_name}' has no instruction with this number");
            let d = Diag::new(Severity::Error, MISFIT, what.number_at, what_is);
            w.diags
                .push(d.help("write the number from the specification of the set"));
            return None;
        };
        let set_part = match &*set_name {
            "GLSL.std.450" => Part::Glsl450,
            "NonSemantic.DebugPrintf" => Part::DebugPrintf,
            _ => {
                lines.push(Line {
                    op: Opcode::Op(spirv::op_named("ExtInstImport")?.0 as u16),
                    target: Some(Target::Id(Text::from(SET))),
                    parts: List::from([Part::Str(set_name.clone())]),
                });
                Part::Id(Text::from(SET))
            }
        };
        parts.extend([result_type, set_part, Part::Number(number)]);
        op = spirv::op_named("ExtInst")?.0;
        spelling = match spirv::ext_row(set, number) {
            Some(row) => Text::from(row.name),
            None => text!("instruction {number} of '{set_name}'"),
        };
        walk = Walk::new(0);
        walk.extended(set, number);
        // Every extended instruction has a result, and that of one without a value is of the type `void`.
        gives = true;
    } else {
        let row = what.number.and_then(|n| Some((n, spirv::op_row(n)?)));
        let Some((number, row)) = row else {
            let what_is = "SPIR-V has no instruction with this number";
            let help = "the second argument names the set when the number is that of an extended instruction, as in '[[vk::spirv_instruction(12, \"GLSL.std.450\")]]'";
            w.diags
                .push(Diag::error(29100, what.number_at, what_is).help(help));
            return None;
        };
        if REFUSED.contains(&row.name) {
            let help = "write calls, jumps and returns in Slang, and what a module declares as options and attributes";
            let is = text!("a function that is Op{}", row.name);
            w.diags.push(Diag::unsupported(what.number_at, is, help));
            return None;
        }
        op = number;
        spelling = text!("Op{}", row.name);
        let outline = spirv::outline(row.pattern);
        gives = outline.has_type;
        if gives != (result != TermId::VOID) || !gives && outline.result.is_some() {
            let (what_is, help) = match (gives, outline.result.is_some()) {
                (true, _) => (
                    text!("{spelling} gives a value, but '{name}' has the result 'void'"),
                    "write the type of the value before the name of the function",
                ),
                (false, true) => (
                    text!("{spelling} declares something, which no function can give"),
                    "write a 'spirv_asm' block, where other instructions can use it",
                ),
                (false, false) => (
                    text!("{spelling} gives no value, but '{name}' has a result"),
                    "write 'void' before the name of the function",
                ),
            };
            let d = Diag::new(Severity::Error, MISFIT, w.syms[s].span, what_is);
            w.diags.push(d.help(help));
            return None;
        }
        walk = Walk::new(row.pattern);
        if gives {
            walk.take();
            parts.push(result_type);
        }
        if outline.result.is_some() {
            walk.take();
        }
    }
    // Such a number can say that more operands follow, but only the call knows it.
    let mut announces = false;
    for (n, p) in params.iter().enumerate() {
        let n = n as u32;
        let Some(wanted) = walk.take() else {
            if announces {
                let what_is =
                    text!("a function that is {spelling} with operands that a number announces");
                w.diags.push(Diag::unsupported(
                    w.syms[s].span,
                    what_is,
                    "write a 'spirv_asm' block",
                ));
                return None;
            }
            let what_is = text!(
                "'{name}' hands over {}, but {spelling} takes only {n}",
                values(params.len())
            );
            // The parameters of the program are fewer when the object is one of them.
            let has_object = w.params_with_this(s).is_ok_and(|all| {
                let in_brackets = all.iter().filter(|p| p.decl.is_some()).count();
                in_brackets < all.len()
            });
            let help = match has_object {
                true => "write 'static', because the object of a method is the first value",
                false => "remove the parameters behind them",
            };
            let d = Diag::new(Severity::Error, MISFIT, w.syms[s].span, what_is);
            w.diags.push(d.help(help));
            return None;
        };
        let is_id = matches!(
            wanted,
            kind::IdRef | kind::IdScope | kind::IdMemorySemantics
        );
        announces |= spirv::is_enum(wanted);
        parts.push(match p.pass {
            Pass::In if is_id => Part::Value(n),
            // The number itself is part of the instruction.
            Pass::In => Part::Immediate(n),
            _ => Part::Address(n),
        });
    }
    if !walk.is_done() {
        let what_is = text!(
            "'{name}' hands over {}, but {spelling} takes more",
            values(params.len())
        );
        let d = Diag::new(Severity::Error, MISFIT, w.syms[s].span, what_is);
        w.diags.push(
            d.help("write one parameter for each operand, in the order of the specification"),
        );
        return None;
    }
    let line = Line {
        op: Opcode::Op(op as u16),
        // Nobody asks for the result of a call without a value, so it has no name.
        target: (gives && result != TermId::VOID).then_some(Target::Result),
        parts,
    };
    // A value that is not set to anything may be made anywhere.
    if line.home() != Home::Code && line.op.name() != "Undef" {
        let what_is = text!("{spelling} stands outside of functions, so '{name}' cannot be it");
        let d = Diag::new(Severity::Error, MISFIT, what.number_at, what_is);
        w.diags
            .push(d.help("write it in a 'spirv_asm' block, from which it goes to its place"));
        return None;
    }
    lines.push(line);
    let more = match gives {
        true => List::from([Val::constant(result)]),
        false => List::new(),
    };
    Some((
        Block {
            lines,
            assumes_valid: false,
            call: Some(name),
        },
        more,
    ))
}
