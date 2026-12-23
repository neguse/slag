//! `[raypayload]`: the fields of a payload say which shaders read them and which ones write them.

use crate::world::*;
use slag_base::{Diag, text};
use slag_ir::{PayloadAccess, Sym};
use slag_syntax::{Expr, ModKind};

impl World {
    /// Whether the declaration of a struct has the attribute.
    fn is_payload(&self, s: Sym) -> bool {
        let ast = self.ast_of(s);
        let mut mods = ast.mods(self.syms[s].decl).iter();
        mods.any(|m| m.kind == ModKind::Attribute && self.name(m.name) == "raypayload")
    }
    /// What a field of a payload says. `None` for a field of any other struct.
    pub fn payload_access(&self, field: Sym) -> Option<PayloadAccess> {
        if !self.is_payload(self.syms[field].parent) {
            return None;
        }
        let ast = self.ast_of(field);
        let set = |kind: ModKind| {
            let mut mods = ast.mods(self.syms[field].decl).iter();
            let m = mods.find(|m| m.kind == kind)?;
            let names = ast.args(m.args).iter().filter_map(|&e| match ast.exprs[e] {
                Expr::Name(n) => PayloadAccess::bit(self.name(n)),
                _ => None,
            });
            Some(names.fold(0, |a, b| a | b))
        };
        Some(PayloadAccess {
            read: set(ModKind::PayloadRead),
            write: set(ModKind::PayloadWrite),
        })
    }
    /// Reports a field of a payload that says nothing, and names that are not those of stages.
    pub(crate) fn check_payload_field(&mut self, s: Sym) {
        let Some(access) = self.payload_access(s) else {
            return;
        };
        let ast = self.ast_of(s);
        if access.read.is_none() && access.write.is_none() {
            let d = Diag::error(
                40000,
                self.syms[s].span,
                text!(
                    "the field '{}' of a ray payload does not say who uses it",
                    self.sym_name(s)
                ),
            );
            self.diags.push(
                d.help("write `: read(caller) : write(closesthit, miss)` with the stages that read and write it"),
            );
        }
        for m in ast.mods(self.syms[s].decl) {
            if !matches!(m.kind, ModKind::PayloadRead | ModKind::PayloadWrite) {
                continue;
            }
            for &e in ast.args(m.args) {
                let Expr::Name(n) = ast.exprs[e] else {
                    continue;
                };
                let name = self.name(n);
                if PayloadAccess::bit(name).is_none() {
                    let what = text!("'{name}' is not a stage that can use a ray payload");
                    let d = Diag::error(40001, ast.expr_spans[e], what);
                    self.diags
                        .push(d.help("the stages are 'caller', 'anyhit', 'closesthit' and 'miss'"));
                }
            }
        }
    }
}
