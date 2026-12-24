//! Checks all declarations of a module, also those that nobody uses.

use crate::world::*;
use slag_base::{Diag, text};
use slag_ir::{Sym, Term, TermId};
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
        // Otherwise only a name that is not found would show what is wrong with a `using`.
        let scopes: slag_base::List<Sym> = self.usings.iter().map(|(&s, _)| s).collect();
        for s in scopes {
            if self.module_of(s) == m {
                self.opened_by(s)?;
            }
        }
        let units = self.units.iter().filter(|(_, u)| u.module == m);
        let units: slag_base::List<UnitId> = units.map(|(id, _)| id).collect();
        for u in units {
            let ast = self.units[u].ast.clone();
            for d in crate::need::of_kind(&ast, DeclKind::ModuleName) {
                self.check_modifiers(u, &ast, self.modules[m].root, d)?;
            }
            for d in crate::need::of_kind(&ast, DeclKind::RequireCapability) {
                self.check_named_capabilities(&ast, d);
            }
        }
        Ok(())
    }
    /// Does the same for the types inside of a function, which are declared while its body is read.
    pub(crate) fn check_inside(&mut self, inside: Inside) -> Res<()> {
        let all = self.syms.iter().skip(inside.first);
        let all = all.filter(|(_, d)| d.unit == inside.unit).map(|(s, _)| s);
        for s in all.collect::<slag_base::List<Sym>>() {
            self.check_declaration(s)?;
        }
        Ok(())
    }
    /// A reference has nothing to refer to when the struct around it is copied.
    fn check_storage(&mut self, field: Sym, t: TermId) {
        let magic = match self.terms.get(t) {
            Term::Ref { sym, .. } => self.magic.get(&sym).copied(),
            _ => None,
        };
        if magic.is_some_and(|m| matches!(self.name(m), "reference" | "reference_param")) {
            let t = self.show(t);
            self.diags.push(
                Diag::error(
                    30030,
                    self.syms[field].span,
                    text!("a field cannot have the type '{t}'"),
                )
                .help("only parameters and results of functions can be references"),
            );
        }
    }
    fn check_declaration(&mut self, s: Sym) -> Res<()> {
        let (unit, d) = (self.syms[s].unit, self.syms[s].decl);
        let ast = self.units[unit].ast.clone();
        if self.is_shared_by_bits(s) {
            return Ok(());
        }
        match self.kind(s) {
            Kind::Bits => self.check_bits(s)?,
            // An interface or extension cannot have the variable at all, which is reported on its own.
            Kind::Field if self.kind(self.syms[s].parent) != Kind::Block => {}
            _ => self.refuse_bits(&ast, d),
        }
        self.own_global(s)?;
        self.check_modifiers(unit, &ast, self.syms[s].parent, d)?;
        self.check_target_words(s, &ast, d)?;
        self.check_numbers(s, &ast, d)?;
        self.check_parameter_modifiers(s, &ast, d)?;
        self.check_memory_words(unit, &ast, d, false);
        let cx = self.generics(s)?;
        self.check_lanes(s)?;
        self.check_param_names(s);
        self.check_generic_params(s)?;
        self.check_defaults(s)?;
        self.check_name(s)?;
        self.check_place_in_type(s)?;
        self.check_exposed(s)?;
        if matches!(
            self.kind(s),
            Kind::Struct | Kind::Class | Kind::Enum | Kind::Extension | Kind::Interface
        ) {
            self.check_bases(s)?;
        }
        if self.kind(s) == Kind::Struct {
            self.check_cycle(s)?;
        }
        if matches!(self.kind(s), Kind::Struct | Kind::Class) {
            self.check_reference_fields(s)?;
        }
        self.check_marks(s)?;
        self.check_usable_types(s)?;
        match self.kind(s) {
            Kind::RefGet => {
                self.check_accessor_params(s)?;
                self.check_place_accessor(s)?;
            }
            Kind::Interface => self.check_interface(s)?,
            Kind::Field => {
                self.check_constant(s);
                self.check_payload_field(s);
                self.check_memory_of_field(s);
                let t = self.type_of(s)?;
                self.check_coherent(s, t);
                self.check_elements(s, t)?;
                self.check_storage(s, t);
                self.check_outlet(s, &ast, d, t)?;
                self.check_matrix_words(cx, &ast, d, t);
                self.check_register(cx, s, t);
            }
            Kind::Global => {
                self.check_constant(s);
                self.check_memory_of_global(s);
                let t = self.type_of(s)?;
                self.check_specialized(s, t);
                self.check_outlet(s, &ast, d, t)?;
                self.check_matrix_words(cx, &ast, d, t);
                self.check_register(cx, s, t);
                self.check_coherent(s, t);
                self.check_elements(s, t)?;
                self.is_endless(t)?;
                self.check_reference(s, t)?;
            }
            Kind::Func | Kind::Ctor | Kind::Subscript | Kind::Property | Kind::Get | Kind::Set => {
                let sig = self.sig(s)?;
                self.check_memory_of_params(s, sig);
                self.check_outlets(s, sig)?;
                self.check_matrix_words(cx, &ast, d, self.sig_table[sig].result);
                self.check_threads(s, &ast, d)?;
                self.check_group(s, &ast, d)?;
                self.check_kernel(s, &ast, d)?;
                self.check_customs(s)?;
                match self.kind(s) {
                    Kind::Get | Kind::Set => self.check_accessor_params(s)?,
                    Kind::Subscript => self.check_index_params(s),
                    _ => {}
                }
            }
            Kind::Block => {
                let t = self.type_of(s)?;
                self.check_outlet(s, &ast, d, t)?;
                self.check_register(cx, s, t);
            }
            Kind::Extension | Kind::Alias | Kind::Base => {
                self.type_of(s)?;
            }
            Kind::Struct if let Some(e) = self.decl(s).ty => {
                let t = self.type_of(s)?;
                self.check_stand_in(s, e, t);
            }
            Kind::Bits => {
                let t = self.type_of(s)?;
                self.check_coherent(s, t);
            }
            Kind::Constraint => self.check_constraint(s)?,
            // `layout(local_size_x = 8) in;`
            Kind::Other => self.check_layout_threads(s, &ast, d)?,
            Kind::Case => {
                self.value_of(s)?;
            }
            _ => {}
        }
        Ok(())
    }
}
