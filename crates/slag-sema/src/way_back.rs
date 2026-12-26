//! What `__func_extension __apply(f)(...)` returns: the result of the function, and a value whose `operator()` computes the derivatives of the parameters from the derivative of the result.

use crate::call::Misfit;
use crate::check::Fx;
use crate::custom::pass_name;
use crate::diff::View;
use crate::tree::{NodeId, Place};
use crate::world::*;
use slag_base::{Diag, List, Name, Span, Text, text};
use slag_ir::{ListId, Pass, Sym, Term, TermId};

/// What keeps an `operator()` from going the way back.
enum Unlike {
    /// It changes the value that it belongs to, but one call can be gone back through several times.
    Changes,
    /// It can throw, and nobody would catch that.
    Throws,
    /// It takes something else.
    Params,
    /// It takes the second parameter in another way than the first one says.
    Direction(Param, Param),
    /// It returns this, which nobody gets.
    Result(TermId),
}

impl World {
    /// The function that goes the way back from a call of `f` when a value of the type `context` is called, or what is wrong with that type.
    ///
    /// `v` is `f` as its derivatives see it, and `at` is where the program says that a value of this type does it.
    pub fn way_back(
        &mut self,
        f: Sym,
        v: &View,
        context: TermId,
        at: Span,
    ) -> Res<Result<TermId, Diag>> {
        let cx = v.cx;
        let mut wanted = self.params_back(v)?;
        for p in wanted.iter_mut() {
            p.ty = self.canon(cx, p.ty)?;
        }
        let mut fx = Fx::for_types(self, cx);
        let this = fx.declare_local(Name::NONE, context, Span::NONE, Place::Fixed, None);
        let this = fx.local_node(this, Span::NONE);
        let call = fx.w.attrs.call;
        let cands = fx.own_members(context, Some(this), call)?;
        let mut args: List<NodeId> = List::new();
        for p in &wanted {
            let place = match p.pass.writes() {
                true => Place::Var,
                false => Place::Value,
            };
            let l = fx.declare_local(Name::NONE, p.ty, Span::NONE, place, None);
            args.push(fx.local_node(l, Span::NONE));
        }
        let found = fx.find_callee(&cands, &args, Span::NONE)?;

        let (c, name) = (self.show_there(cx, context), text!("{}", self.sym_name(f)));
        let declared = self.declared_way_back(cx, &wanted);
        let found = found.map(|t| (t, self.terms.get(t)));
        let (by, unlike) = match (found, &cands[..]) {
            (Ok((t, Term::Ref { sym, args })), _) => {
                match self.unlike_way_back(cx, sym, Some(args), &wanted)? {
                    None => return Ok(Ok(t)),
                    Some(unlike) => (sym, unlike),
                }
            }
            (Err(m), [c, ..]) if m != Misfit::Many => {
                let unlike = self.unlike_way_back(cx, c.sym, None, &wanted)?;
                (c.sym, unlike.unwrap_or(Unlike::Params))
            }
            _ => {
                let what =
                    text!("'{c}' has no 'operator()' for the reverse derivative of '{name}'");
                let d = Diag::error(38100, at, what);
                return Ok(Err(d.help(text!("declare '{declared}' in '{c}'"))));
            }
        };
        let (number, what, help) = match unlike {
            Unlike::Changes => (
                38105,
                text!(
                    "'operator()' of '{c}' changes the value that it belongs to, which the reverse derivative of '{name}' only reads"
                ),
                Text::from("leave out '[mutating]'"),
            ),
            Unlike::Throws => (
                38105,
                text!(
                    "'operator()' of '{c}' can throw, but nobody catches what the reverse derivative of '{name}' throws"
                ),
                Text::from("leave out 'throws'"),
            ),
            Unlike::Params => (
                38105,
                text!(
                    "'operator()' of '{c}' does not take what the reverse derivative of '{name}' passes"
                ),
                text!("declare it as '{declared}'"),
            ),
            Unlike::Result(ty) => (
                38106,
                text!(
                    "'operator()' of '{c}' returns '{}', but the reverse derivative of '{name}' returns nothing",
                    self.show_there(cx, ty)
                ),
                Text::from("declare the result as 'void'"),
            ),
            Unlike::Direction(wanted, have) => {
                let (param, ty) = (self.name(have.name), self.show_there(cx, wanted.ty));
                let (want, got) = (pass_name(wanted.pass), pass_name(have.pass));
                let what = text!(
                    "the parameter '{param}' of 'operator()' is '{got}', but the reverse derivative of '{name}' needs '{want}'"
                );
                let d = Diag::error(38108, have.span, what);
                return Ok(Err(d.help(text!("declare it as '{want} {ty} {param}'"))));
            }
        };
        let d = Diag::error(number, self.syms[by].span, what);
        Ok(Err(d.token(self.place_of(by)).help(help)))
    }
    /// `args` are what the function gets for its generic parameters when it takes values of the wanted types.
    fn unlike_way_back(
        &mut self,
        cx: GenericsId,
        by: Sym,
        args: Option<ListId>,
        wanted: &[Param],
    ) -> Res<Option<Unlike>> {
        let sig = self.sig(by)?;
        let sig = &self.sig_table[sig];
        if sig.this.is_some_and(Pass::writes) {
            return Ok(Some(Unlike::Changes));
        }
        if sig.throws != TermId::VOID {
            return Ok(Some(Unlike::Throws));
        }
        let Some(args) = args else {
            return Ok(Some(Unlike::Params));
        };
        let sig = self.plain_sig_at(by, args)?;
        let have = &sig.params[sig.this.is_some() as usize..];
        for (w, h) in wanted.iter().zip(have) {
            // The arguments of a call may be converted, but a place for a result has one type.
            if !self.equal(cx, w.ty, h.ty)? {
                return Ok(Some(Unlike::Params));
            }
        }
        if sig.result != TermId::VOID {
            return Ok(Some(Unlike::Result(sig.result)));
        }
        let mut both = wanted.iter().zip(have);
        let other = both.find(|(w, h)| w.pass != h.pass);
        Ok(other.map(|(w, h)| Unlike::Direction(*w, *h)))
    }
    /// How somebody would write the function that takes these parameters.
    fn declared_way_back(&self, cx: GenericsId, wanted: &[Param]) -> Text {
        let mut out = Text::from("void operator()(");
        for (i, p) in wanted.iter().enumerate() {
            let name = match p.name == self.attrs.this {
                true => "self",
                false => self.name(p.name),
            };
            let comma = if i > 0 { ", " } else { "" };
            if p.ty == TermId::NONE {
                out.push_str(&text!("{comma}__none_t {name}"));
                continue;
            }
            let is_result = p.name == self.attrs.result_gradient;
            let d = if is_result { "" } else { "d_" };
            let (pass, ty) = (p.pass.text(), self.show_there(cx, p.ty));
            out.push_str(&text!("{comma}{pass}{ty} {d}{name}"));
        }
        out.push_str(")");
        out
    }
}
