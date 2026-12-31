//! Finds what begins without a value although the source does not show that where it is used.
//!
//! These are variables outside of functions, and fields of a struct that is made from a list or a call without having a constructor.
//! Such a struct only takes values for the fields that whoever sees it can see too, and so does each of its bases.

use crate::access::Access;
use crate::check::Fx;
use crate::init::Parts;
use crate::world::*;
use slag_base::{Diag, List, Set, Span, text};
use slag_ir::{ListId, Sym, TermId};
use slag_syntax::Word;

impl Fx<'_> {
    /// Remembers where a struct is made from the values of its fields.
    pub(crate) fn note_filled(&mut self, ty: TermId, span: Span) {
        // Upstream checks no struct with arguments.
        if let Some((s, ListId::EMPTY)) = self.w.head(ty)
            && !self.quiet
            && !self.w.is_library(s)
            && !self.w.filled.contains_key(&s)
        {
            self.w.filled.insert(s, span);
        }
    }
    /// The same for a struct whose fields all start with zeros, and for the structs inside of it.
    pub(crate) fn note_all_filled(&mut self, ty: TermId, span: Span) -> Res<()> {
        if self.quiet || self.has_only_numbers(ty) {
            return Ok(());
        }
        // Structs that contain others twice have more parts than types.
        let mut seen = Set::new();
        let mut open = List::from([ty]);
        while let Some(t) = open.pop() {
            if seen.insert(t)
                && let Parts::Fields(_, fields) = self.parts(t)?
            {
                self.note_filled(t, span);
                open.extend(fields.iter().map(|f| f.1));
            }
        }
        Ok(())
    }
}

impl World {
    /// Whether a variable outside of functions has no value until a function sets it.
    pub fn starts_unset(&self, s: Sym) -> bool {
        let is_variable = match self.kind(s) {
            // What a GLSL shader gives to the next stage is a variable as well.
            Kind::Global => self.has(s, flag::STATIC | flag::SHARED) || self.is_given(s),
            Kind::Field => self.has(s, flag::STATIC),
            _ => false,
        };
        if !is_variable || self.is_library(s) || self.decl(s).init.is_some() {
            return false;
        }
        // A ray brings the value of these, and the call that starts it names the variable only by its number.
        if self.ray_space(s).is_some() {
            return false;
        }
        // Another module gives these their value, or the C++ code around the program does.
        let is_seen = self.has(s, flag::EXPORT) || self.access_of(s) == Access::Public;
        let is_cpp = self.ast_of(s).has(self.syms[s].decl, Word::ExternCpp);
        !self.has(s, flag::EXTERN) && !(is_seen && is_cpp)
    }
    /// Reports the fields of the structs of a module that never get a value where the struct is made.
    ///
    /// One struct can be made in many places, so this waits until all of them are known.
    pub fn check_hidden_fields(&mut self, m: ModuleId) -> Res<()> {
        let mut told = Set::new();
        let filled: List<(Sym, Span)> = self.filled.iter().map(|(&s, &at)| (s, at)).collect();
        for (s, at) in filled {
            if self.module_of(s) != m {
                continue;
            }
            let mut open = Some(s);
            while let Some(t) = open.take() {
                // A base is made as its own declaration says, also when the struct is more visible.
                let access = self.access_of(t);
                for f in self.fields_of(t)? {
                    let is_hidden = self.access_of(f) < access && !self.is_shared_by_bits(f);
                    if !is_hidden || told.contains(&f) || self.start_function(f)?.is_some() {
                        continue;
                    }
                    told.insert(f);
                    let (name, field) = (self.sym_name(s), self.sym_name(f));
                    let what = text!(
                        "'{field}' gets no value where '{name}' is made from its fields, because it is not as visible as '{}'",
                        self.sym_name(t)
                    );
                    let mut help = text!("give '{field}' an initial value");
                    // The struct may not be able to see what is private in its base.
                    if t == s {
                        help.push_str(&text!(", or give '{name}' a constructor that sets it"));
                    }
                    let d = Diag::warning(41021, self.syms[f].span, what);
                    self.diags.push(d.label(at, "made here").help(help));
                }
                let Some(part) = self.struct_base(t)? else {
                    break;
                };
                let base = self.type_of(part)?;
                if Fx::for_decl(self, t)?.is_skipped_base(base)? {
                    if told.insert(part) {
                        self.report_skipped_base(s, part, base, at);
                    }
                    break;
                }
                open = self.head(base).map(|(b, _)| b);
            }
        }
        Ok(())
    }
    fn report_skipped_base(&mut self, s: Sym, part: Sym, base: TermId, at: Span) {
        let (name, base) = (self.sym_name(s), self.show_for(part, base));
        let what = text!(
            "nothing sets the fields of '{base}' where '{name}' is made from its fields, because only the base of '{base}' has constructors"
        );
        let help = text!("give '{name}' a constructor that sets them");
        let d = Diag::warning(41021, self.syms[part].span, what);
        self.diags.push(d.label(at, "made here").help(help));
    }
}
