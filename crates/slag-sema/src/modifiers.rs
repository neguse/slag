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
            let found = match (m.kind, &ast.decls[d].kind) {
                (ModKind::Word(Word::ConstExpr), DeclKind::Param) => continue,
                (ModKind::Word(Word::ConstExpr), DeclKind::Var | DeclKind::Let) => {
                    Diag::warning(31227, m.span, "'constexpr' only means 'const' here")
                        .help("write 'const'")
                        .fix(m.span, "const")
                }
                (ModKind::Word(Word::ConstExpr), _) => {
                    Diag::warning(31228, m.span, "'constexpr' has no effect here")
                        .help("remove it")
                        .fix(m.span, "")
                }
                (ModKind::BitField, _) => Diag::unsupported(m.span, "fields of some bits"),
                _ => continue,
            };
            self.diags.push(found);
        }
    }
}
