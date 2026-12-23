//! Checks the words before a declaration.

use crate::world::*;
use slag_base::Diag;
use slag_syntax::{Ast, DeclId, DeclKind, ModKind, Word};

impl World {
    /// Reports modifiers that do not do what they say at this declaration.
    pub(crate) fn check_modifiers(&mut self, unit: UnitId, ast: &Ast, d: DeclId) {
        if self.modules[self.units[unit].module].library {
            return;
        }
        for m in ast.mods(d) {
            if m.kind == ModKind::Word(Word::ConstExpr) {
                let found = match ast.decls[d].kind {
                    DeclKind::Var | DeclKind::Let => {
                        Diag::warning(31227, m.span, "'constexpr' only means 'const' here")
                            .help("write 'const'")
                            .fix(m.span, "const")
                    }
                    DeclKind::Param => continue,
                    _ => Diag::warning(31228, m.span, "'constexpr' has no effect here")
                        .help("remove it")
                        .fix(m.span, ""),
                };
                self.diags.push(found);
            }
        }
    }
}
