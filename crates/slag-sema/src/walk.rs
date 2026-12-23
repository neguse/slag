//! Checks all declarations of a module, also those that nobody uses.

use crate::world::*;
use slag_ir::Sym;
use slag_syntax::DeclKind;

impl World {
    /// Finds out everything about the declarations of a module, so that all mistakes in them are reported.
    ///
    /// Bodies of functions are left out. Who needs them asks for them one by one.
    pub fn check_declarations(&mut self, m: ModuleId) -> Res<()> {
        let all: slag_base::List<Sym> = self
            .syms
            .iter()
            .filter(|(s, d)| !s.is_none() && self.units[d.unit].module == m)
            .map(|(s, _)| s)
            .collect();
        for s in all {
            self.check_declaration(s)?;
        }
        let units = self.units.iter().filter(|(_, u)| u.module == m);
        let units: slag_base::List<UnitId> = units.map(|(id, _)| id).collect();
        for u in units {
            let ast = self.units[u].ast.clone();
            for d in crate::need::of_kind(&ast, DeclKind::ModuleName) {
                self.check_modifiers(u, &ast, d);
            }
            for d in crate::need::of_kind(&ast, DeclKind::RequireCapability) {
                self.check_named_capabilities(&ast, d);
            }
        }
        Ok(())
    }
    /// Does the same for the types inside of a function, which are declared while its body is read.
    pub(crate) fn check_since(&mut self, before: usize, unit: Option<UnitId>) -> Res<()> {
        let new = self.syms.iter().skip(before);
        let new = new.filter(|(_, d)| Some(d.unit) == unit).map(|(s, _)| s);
        for s in new.collect::<slag_base::List<Sym>>() {
            self.check_declaration(s)?;
        }
        Ok(())
    }
    fn check_declaration(&mut self, s: Sym) -> Res<()> {
        let (unit, d) = (self.syms[s].unit, self.syms[s].decl);
        let ast = self.units[unit].ast.clone();
        self.check_modifiers(unit, &ast, d);
        self.generics(s)?;
        self.check_param_names(s);
        self.check_name(s)?;
        self.check_place_in_type(s)?;
        if matches!(
            self.kind(s),
            Kind::Struct | Kind::Enum | Kind::Extension | Kind::Interface
        ) {
            self.check_bases(s)?;
        }
        match self.kind(s) {
            Kind::RefGet => self.check_place_accessor(s)?,
            Kind::Interface => self.check_interface(s)?,
            Kind::Field => {
                self.check_field_modifiers(s);
                self.type_of(s)?;
            }
            Kind::Func | Kind::Ctor | Kind::Subscript | Kind::Property | Kind::Get | Kind::Set => {
                self.sig(s)?;
            }
            Kind::Extension | Kind::Alias | Kind::Base | Kind::Global => {
                self.type_of(s)?;
            }
            Kind::Constraint => self.check_constraint(s)?,
            Kind::Case => {
                self.value_of(s)?;
            }
            _ => {}
        }
        Ok(())
    }
}
