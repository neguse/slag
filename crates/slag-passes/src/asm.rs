//! Code of one target inside of a program.

use slag_base::{Code, Diag, Diags, Name, Names, Severity, Span, text};
use slag_ir::spirv::Block;
use slag_ir::*;

/// Instructions of SPIR-V in a program for another target.
const ELSEWHERE: Code = Code::own(508);
/// How long the word is that a message about a block marks.
pub(crate) const WIDTH: usize = "spirv_asm".len();

/// The code of a block. Whoever made the instruction has written it.
pub(crate) fn code_of(names: &Names, data: u32) -> Block {
    Block::read(names.get(Name(data))).unwrap_or_default()
}

/// Reports every `spirv_asm` that a target other than SPIR-V would have to run.
///
/// It runs when branches that are never taken are gone, so what a `__target_switch` leaves out is no problem.
pub fn refuse(m: &Module<Mono>, order: &[FuncId], platform: &Platform, diags: &mut Diags) {
    if platform.lang == Lang::Spirv {
        return;
    }
    for &f in order {
        for (_, i) in m.funcs[f]
            .body
            .insts
            .iter()
            .filter(|(_, i)| i.op == Op::Asm)
        {
            let lang = platform.lang.name();
            let what = text!("'spirv_asm' contains SPIR-V, which {lang} cannot run");
            let help = text!(
                "put it into 'case spirv:' of a '__target_switch', and write what {lang} has to do into another case"
            );
            let at = Span::at(i.loc, WIDTH);
            diags.push(Diag::new(Severity::Error, ELSEWHERE, at, what).help(help));
        }
    }
}
