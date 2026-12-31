//! Checks all declarations of a module, also those that nobody uses.

use crate::world::*;
use slag_base::{Diag, Loc, Span, text};
use slag_ir::{Sym, Term, TermId};
use slag_syntax::DeclKind;

impl World {
    /// Finds out everything about the declarations of a module, so that all mistakes in them are reported.
    pub fn check_declarations(&mut self, m: ModuleId) -> Res<()> {
        for s in self.declared_in(m) {
            self.check_declaration(s)?;
        }
        self.check_rest(m)
    }
    /// The declarations of a module that have been found so far. The code of functions can bring more.
    pub fn declared_in(&self, m: ModuleId) -> slag_base::List<Sym> {
        let all = self.syms.iter().filter(|(s, _)| !s.is_none());
        let own = all.filter(|(_, d)| self.units[d.unit].module == m);
        own.map(|(s, _)| s).collect()
    }
    /// Checks what a module says besides its declarations.
    pub fn check_rest(&mut self, m: ModuleId) -> Res<()> {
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
    /// Reports an operator inside of a type, which `a + b` would never look for there.
    fn check_operator_place(&mut self, s: Sym) {
        let data = &self.syms[s];
        let is_inside = matches!(
            self.kind(data.parent),
            Kind::Struct | Kind::Class | Kind::Interface | Kind::Enum | Kind::Extension
        );
        let name = self.name(data.name);
        // A call belongs to the type of its value, and the end of an object has a name that nobody writes.
        if !is_inside || !self.is_operator(s) || name.starts_with(['(', '$']) {
            return;
        }
        let what =
            text!("'{name}' finds operators only outside of types, so nothing can use this one");
        let help = text!(
            "move 'operator{name}' out of the type, and give it the left side as its first parameter"
        );
        // The word `operator` stands in front of the sign.
        let sign = Span::at(Loc(data.span.end.0 - name.len() as u32), name.len());
        self.diags
            .push(Diag::error(30073, data.span, what).token(sign).help(help));
    }
    /// Checks one declaration. Bodies of functions are left out, and who needs one asks for it.
    pub fn check_declaration(&mut self, s: Sym) -> Res<()> {
        let outer = core::mem::replace(&mut self.checked, s);
        let r = self.check_all_of(s);
        self.checked = outer;
        r
    }
    fn check_all_of(&mut self, s: Sym) -> Res<()> {
        let (unit, d) = (self.syms[s].unit, self.syms[s].decl);
        let ast = self.units[unit].ast.clone();
        if self.is_shared_by_bits(s) || self.is_first_run(s) {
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
        if self.kind(s) == Kind::Other && ast.decls[d].kind == DeclKind::FuncExtension {
            self.tell_ignored(&ast, d);
            return Ok(());
        }
        self.check_target_words(s, &ast, d)?;
        self.check_numbers(s, &ast, d)?;
        self.check_parameter_modifiers(s, &ast, d)?;
        if self.kind(s) == Kind::Func {
            self.check_node_words(s, &ast, d)?;
        }
        // The parameter of `set` cannot have a default for another reason, which has a message of its own.
        if !self.kind(s).is_accessor() {
            self.check_param_defaults(&ast, d);
        }
        self.check_memory_words(unit, &ast, d, false);
        let cx = self.generics(s)?;
        self.check_lanes(s)?;
        self.check_param_names(s);
        self.check_operator_place(s);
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
            self.check_promise(s)?;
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
                self.check_pushed(s)?;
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
            // `layout(local_size_x = 8) in;` and `invariant gl_Position;`
            Kind::Other if ast.decls[d].kind == DeclKind::Modifiers => {
                self.check_layout_threads(s, &ast, d)?;
                self.check_said_later(s, &ast, d)?;
            }
            Kind::Case => {
                self.value_of(s)?;
            }
            _ => {}
        }
        Ok(())
    }
}
