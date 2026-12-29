//! Types that neither a list nor a call can make a value of.
//!
//! These are what only the host has, such as textures, and structs whose fields are out of reach, because fewer can see them than the struct itself.

use crate::access::Access;
use crate::call::LISTED;
use crate::check::Fx;
use crate::init::Parts;
use crate::tree::*;
use crate::world::*;
use slag_base::{Diag, List, Span, text};
use slag_ir::{Sym, TermId};

impl Fx<'_> {
    /// Whether the host binds such a value, so that a shader can only copy one.
    pub(crate) fn is_from_host(&self, ty: TermId) -> bool {
        let magic = self.w.magic_of(ty);
        matches!(
            magic.split(' ').next(),
            Some("texture" | "sampler" | "structured" | "bytes" | "cbuffer" | "tbuffer" | "accel")
        )
    }
    pub(crate) fn report_from_host(&mut self, ty: TermId, span: Span) -> NodeId {
        let t = self.show(ty);
        let what = text!("nothing makes a value of '{t}', because only the host has one");
        let help = "declare it outside of functions without an initial value, and the host binds one to it";
        let d = Diag::error(30513, span, what).token(self.token_of(span));
        self.report(d.help(help));
        self.error_node(span)
    }
    /// A field that keeps anybody from making the struct without a constructor.
    ///
    /// A list and a call give values to the fields that everybody can see who sees the struct.
    /// When there are none and the struct says nothing about how it starts, it would have to start with a value that it never asked for.
    pub(crate) fn field_in_the_way(&mut self, ty: TermId) -> Res<Option<Sym>> {
        let Some(given) = self.given(ty)? else {
            return Ok(None);
        };
        if !given.types.is_empty() || self.starts_by_itself(ty)? {
            return Ok(None);
        }
        let access = self.access_to(ty);
        self.hidden_field(ty, access, false)
    }
    /// The first field of a struct that not everybody can see who sees the struct.
    pub(crate) fn hidden_field(
        &mut self,
        ty: TermId,
        access: Access,
        with_values: bool,
    ) -> Res<Option<Sym>> {
        let Parts::Fields(base, fields) = self.parts(ty)? else {
            return Ok(None);
        };
        if let Some(b) = base
            && let Some(f) = self.hidden_field(b, access, with_values)?
        {
            return Ok(Some(f));
        }
        let mut fields = fields.iter().map(|f| f.0);
        Ok(fields.find(|&f| {
            self.w.access_of(f) < access
                && !self.w.is_shared_by_bits(f)
                && !self.w.has(f, flag::LIBRARY)
                && (with_values || self.w.decl(f).init.is_none())
        }))
    }
    pub(crate) fn report_field_in_the_way(&mut self, ty: TermId, field: Sym, span: Span) -> NodeId {
        let t = self.show(ty);
        let what = text!("nothing makes a value of '{t}', because its fields are hidden");
        let help = text!("give '{t}' a constructor, as in '__init() {{ ... }}'");
        let d = Diag::error(30513, span, what).token(self.token_of(span));
        let d = self.name_hidden(ty, field, d);
        self.report(d.help(help));
        self.error_node(span)
    }
    /// Says which field a list cannot give a value to.
    pub(crate) fn name_hidden(&self, ty: TermId, field: Sym, d: Diag) -> Diag {
        let word = |a| match a {
            Access::Private => "private",
            Access::Internal => "internal",
            Access::Public => "public",
        };
        let (f, at) = (self.w.sym_name(field), self.w.syms[field].span);
        let (of, around) = (word(self.w.access_of(field)), word(self.access_to(ty)));
        let t = self.show(ty);
        d.note_code(
            30516,
            at,
            text!("'{f}' is {of}, but '{t}' is {around}, so a list or a call cannot set it"),
        )
    }
    /// Whether a type of the library is only made from what is in it. Zero would be a value that says nothing about where it comes from.
    pub(crate) fn needs_content(&self, ty: TermId) -> bool {
        let magic = self.w.magic_of(ty);
        matches!(&*magic, "pair" | "ptr_pair" | "descriptor" | "string")
    }
    /// Reports a type that has more than one constructor for a value without arguments. `None` when these may not be called here.
    pub(crate) fn report_several_empty(
        &mut self,
        ty: TermId,
        ctors: &[Cand],
        code: u32,
        span: Span,
    ) -> Res<Option<NodeId>> {
        let mut places = List::new();
        for c in ctors {
            if self.w.is_visible(c.sym, self.scope, self.unit)? {
                places.push(self.w.syms[c.sym].span);
            }
        }
        if places.len() < 2 {
            return Ok(None);
        }
        let t = self.show(ty);
        let what = text!("'{t}' has more than one constructor that needs no arguments");
        let help = "remove one of them, or call the one that is meant with arguments";
        let mut d = Diag::error(code, span, what).token(self.token_of(span));
        for &at in places.iter().take(LISTED) {
            d = d.note_code(40011, at, "candidate");
        }
        self.report(d.help(help));
        Ok(Some(self.error_node(span)))
    }
}
