//! What interfaces and extensions may contain, and where `private` means something.

use crate::world::*;
use slag_base::{Diag, text};
use slag_ir::{Sym, Term};
use slag_syntax::{ModKind, Word};

impl World {
    /// Checks a declaration against the one that it stands in.
    pub(crate) fn check_place_in_type(&mut self, s: Sym) -> Res<()> {
        let d = self.syms[s];
        // A base and a constraint share the modifiers of the declaration that they belong to.
        if self.has(s, flag::LIBRARY | flag::MADE)
            || matches!(d.kind, Kind::Base | Kind::Constraint)
        {
            return Ok(());
        }
        self.check_private(s);
        self.check_receiver(s)?;
        self.check_no_discard(s)?;
        match self.kind(d.parent) {
            Kind::Interface => self.check_asked(s),
            // It repeats a variable that the type has, to say something about its derivative.
            Kind::Extension if d.kind == Kind::Field && self.has(s, flag::EXTERN) => {
                self.check_repeated(s)
            }
            Kind::Extension if d.kind == Kind::Field => {
                self.diags.push(
                    Diag::error(
                        31400,
                        d.span,
                        "an extension cannot add a variable to each value",
                    )
                    .help("declare it in the type itself, or make it 'static'"),
                );
                Ok(())
            }
            Kind::Extension if d.kind == Kind::Ctor => {
                self.check_added_constructor(s);
                Ok(())
            }
            Kind::Property | Kind::Subscript
                if self.kind(self.syms[d.parent].parent) == Kind::Interface =>
            {
                self.check_accessor(s);
                Ok(())
            }
            _ => Ok(()),
        }
    }
    /// A constructor without parameters runs for every variable that is declared without a value.
    /// One that comes from an extension would change what such variables of the type start with, but only where the extension is known.
    fn check_added_constructor(&mut self, s: Sym) {
        let decl = self.decl(s);
        if decl.body.is_none() || !decl.params.is_empty() || self.has(s, flag::HAS_GENERICS) {
            return;
        }
        let d = Diag::error(
            30851,
            self.sources.first_word(self.syms[s].span),
            "an extension cannot add a constructor without parameters",
        );
        self.diags.push(d.help(
            "move it into the type itself, or make it a 'static' function that returns the value",
        ));
    }
    /// The accessors that an interface asks for have all a default implementation or none. Those of a property never have one.
    fn check_accessor(&mut self, s: Sym) {
        if self.is_unwritten(s) {
            return;
        }
        let parent = self.syms[s].parent;
        let mut all = self.children_of(parent).iter();
        let with = all.clone().find(|&&a| self.decl(a).body.is_some());
        match (with, all.find(|&&a| self.decl(a).body.is_none())) {
            (Some(&with), Some(&without)) if without == s => {
                let d = Diag::error(
                    30318,
                    self.syms[s].span,
                    "this accessor has no body, but another one has",
                );
                let with = self.syms[with].span;
                let d = d
                    .label(with, "this one has a default implementation")
                    .token(with);
                self.diags
                    .push(d.help("give all accessors a body, or none"));
            }
            (Some(_), None) if self.kind(parent) == Kind::Property => {
                self.no_default(s, "an accessor of a property");
            }
            _ => {}
        }
    }
    fn check_repeated(&mut self, s: Sym) -> Res<()> {
        let d = self.syms[s];
        let extended = self.type_of(d.parent)?;
        let Some((owner, args)) = self.head(extended) else {
            return Ok(());
        };
        let name = text!("{}", self.sym_name(s));
        if !self.has_attr(s, self.attrs.derivative_member) {
            self.diags.push(
                Diag::error(
                    31143,
                    d.span,
                    text!("this repeats '{name}' without saying where its derivative is"),
                )
                .help("write '[DerivativeMember(Differential.name)]' in front of it, or remove it"),
            );
            return Ok(());
        }
        let mut named = self.named_in(owner, d.name).iter().copied();
        let Some(original) = named.find(|&f| self.kind(f) == Kind::Field) else {
            let there = self.show(extended);
            self.diags.push(
                Diag::error(
                    31143,
                    d.span,
                    text!("'{there}' has no variable '{name}' that this could repeat"),
                )
                .help("write the name of a variable of the type, or remove this"),
            );
            return Ok(());
        };
        let (new, old) = (self.type_of(s)?, self.type_of(original)?);
        let old = self.fill(old, args)?;
        if new != old && !new.is_error() && !old.is_error() {
            let cx = self.generics(d.parent)?;
            let (new, old) = (self.show_there(cx, new), self.show_there(cx, old));
            self.diags.push(
                Diag::error(
                    31140,
                    d.span,
                    text!("'{name}' has the type '{new}' here, but the original has '{old}'"),
                )
                .note(self.syms[original].span, "this is the original")
                .help(text!("give it the type '{old}'")),
            );
        }
        Ok(())
    }
    /// `private` hides a member from what is outside of its type, so there has to be a type.
    fn check_private(&mut self, s: Sym) {
        let d = self.syms[s];
        if d.kind == Kind::Namespace && !self.has(s, flag::PRIVATE) {
            let ast = self.ast_of(s);
            let word = ModKind::Word(Word::Internal);
            if let Some(m) = ast.mods(d.decl).iter().find(|m| m.kind == word) {
                let what =
                    "a namespace is only a part of the names in it, so it cannot be 'internal'";
                let d = Diag::error(36005, m.span, what).fix(m.span, "");
                self.diags
                    .push(d.help("write 'internal' before the declarations in it"));
            }
        }
        let outside = [Kind::Module, Kind::Namespace, Kind::Interface];
        if !self.has(s, flag::PRIVATE) || !outside.contains(&self.kind(d.parent)) {
            return;
        }
        let ast = self.ast_of(s);
        let word = ModKind::Word(Word::Private);
        let at = ast.mods(d.decl).iter().find(|m| m.kind == word);
        let at = at.map_or(d.span, |m| m.span);
        let help = match self.kind(d.parent) {
            Kind::Interface => {
                "remove it, because everybody who uses the interface sees what it asks for"
            }
            _ => "write 'internal' to hide it from other modules",
        };
        self.diags
            .push(Diag::error(30603, at, "'private' is only for members of a type").help(help));
    }
    fn check_asked(&mut self, s: Sym) -> Res<()> {
        let d = self.syms[s];
        let name = text!("{}", self.sym_name(s));
        if self.is_override(s) {
            self.diags.push(
                Diag::error(
                    30312,
                    d.span,
                    text!("'{name}' is asked for by an interface, which cannot override anything"),
                )
                .help("remove 'override', or give the method to a type that conforms to the interface"),
            );
        }
        match d.kind {
            Kind::Ctor if self.decl(s).body.is_some() => {
                self.no_default(s, "a constructor");
                return Ok(());
            }
            Kind::Field | Kind::Global => {}
            _ => return Ok(()),
        }
        if d.kind == Kind::Field {
            self.diags.push(
                Diag::error(31400, d.span, "an interface cannot have variables").help(text!(
                    "ask for a property: 'property {name} : T {{ get; set; }}'"
                )),
            );
        }
        if d.kind == Kind::Field || !self.has(s, flag::CONST) {
            self.diags.push(
                Diag::error(
                    30303,
                    d.span,
                    text!("an interface can only ask for the value '{name}' as a constant"),
                )
                .help("declare it with 'static const'"),
            );
            return Ok(());
        }
        if self.decl(s).init.is_some() {
            self.diags.push(
                Diag::error(
                    30623,
                    d.span,
                    text!("'{name}' gets its value from the types that conform to the interface"),
                )
                .help("remove the initial value"),
            );
        }
        let t = self.type_of(s)?;
        if t.as_scalar().is_some_and(|k| k.is_float()) {
            let t = self.show(t);
            self.diags.push(
                Diag::error(
                    30306,
                    d.span,
                    text!("an interface cannot ask for the constant '{name}' of the type '{t}', but only for integers and 'bool'"),
                )
                .help("ask for a static method that returns the value"),
            );
        }
        Ok(())
    }
    fn no_default(&mut self, s: Sym, what: &str) {
        self.diags.push(
            Diag::error(
                30317,
                self.syms[s].span,
                text!("{what} cannot have a default implementation in an interface"),
            )
            .help("remove the body, and write it in the types that conform to the interface"),
        );
    }
    /// Warns about a conforming type whose values cannot be copied, because a value of an interface is a copy.
    pub(crate) fn check_copies(&mut self, s: Sym, base: Sym, interface: Sym) -> Res<()> {
        let ty = match self.kind(s) {
            Kind::Extension => self.type_of(s)?,
            _ => self.this_type(s)?,
        };
        let Term::Ref { sym, .. } = self.terms.get(ty) else {
            return Ok(());
        };
        if self.has(s, flag::LIBRARY) || !self.has_attr(sym, self.attrs.unique) {
            return Ok(());
        }
        let (t, i) = (self.show(ty), text!("{}", self.sym_name(interface)));
        self.diags.push(
            Diag::warning(
                38109,
                self.syms[base].span,
                text!("values of '{t}' cannot be copied, so they cannot become values of '{i}'"),
            )
            .help(text!(
                "use '{i}' only as a constraint of generic parameters"
            )),
        );
        Ok(())
    }
}
