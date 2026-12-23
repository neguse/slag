//! Types as text, for messages.

use crate::world::*;
use core::fmt::Write;
use slag_base::{Name, Text};
use slag_ir::{Calc, ListId, Scalar, Term, TermId};

impl World {
    pub fn show(&self, t: TermId) -> Text {
        self.show_in(t, None)
    }
    /// Writes a type the way a program would write it. Parameters get their names from `names`.
    pub fn show_in(&self, t: TermId, names: Option<&Generics>) -> Text {
        let mut out = Text::new();
        Show {
            w: self,
            names,
            depth: 0,
        }
        .term(t, &mut out);
        out
    }
}

/// Deeper parts are written as `...`, because a message has to stay readable.
const MAX_DEPTH: u32 = 6;

struct Show<'a> {
    w: &'a World,
    names: Option<&'a Generics>,
    depth: u32,
}

impl Show<'_> {
    fn list(&mut self, l: ListId, out: &mut Text) {
        let mut first = true;
        for &t in self.w.terms.list(l) {
            // Proofs are no part of what a program writes.
            if self.is_proof(t) {
                continue;
            }
            if !first {
                out.push_str(", ");
            }
            first = false;
            self.term(t, out);
        }
    }
    fn is_proof(&self, t: TermId) -> bool {
        match self.w.terms.get(t) {
            Term::Ref { sym, .. } => self.w.kind(sym) == Kind::Base,
            Term::Proj { req, .. } => self.w.kind(req) == Kind::Base,
            Term::Param(i) => self
                .names
                .and_then(|g| g.params.get(i as usize))
                .is_some_and(|p| p.kind.is_proof()),
            Term::Opened { proof, .. } => proof,
            Term::Refl => true,
            Term::Pack(items) => {
                let items = self.w.terms.list(items);
                !items.is_empty() && items.iter().all(|&t| self.is_proof(t))
            }
            Term::Each(t) | Term::Expand(t) => self.is_proof(t),
            _ => false,
        }
    }
    fn param(&self, i: u32, out: &mut Text) {
        match self.names.and_then(|g| g.params.get(i as usize)) {
            Some(p) if p.name != Name::NONE => out.push_str(self.w.name(p.name)),
            _ => _ = write!(out, "${i}"),
        }
    }
    fn term(&mut self, t: TermId, out: &mut Text) {
        if self.depth > MAX_DEPTH {
            out.push_str("...");
            return;
        }
        self.depth += 1;
        self.term_at(t, out);
        self.depth -= 1;
    }
    fn term_at(&mut self, t: TermId, out: &mut Text) {
        let w = self.w;
        if let Some((elem, n)) = w.as_vector(t)
            && let (Some(s), Some(n)) = (elem.as_scalar(), w.terms.as_int(n))
        {
            let _ = write!(out, "{}{n}", s.name());
            return;
        }
        if let Some([elem, r, c, _]) = w.as_matrix(t) {
            if let (Some(s), Some(r), Some(c)) =
                (elem.as_scalar(), w.terms.as_int(r), w.terms.as_int(c))
            {
                let _ = write!(out, "{}{r}x{c}", s.name());
                return;
            }
            out.push_str("matrix<");
            for (i, t) in [elem, r, c].into_iter().enumerate() {
                if i > 0 {
                    out.push_str(", ");
                }
                self.term(t, out);
            }
            out.push('>');
            return;
        }
        if let Some((elem, n)) = w.as_array(t) {
            // `int[2][3]` has two elements of type `int[3]`.
            let mut elem = elem;
            let mut lens = Text::from("[");
            if n != TermId::UNSIZED {
                self.term(n, &mut lens);
            }
            lens.push(']');
            while let Some((e, n)) = w.as_array(elem) {
                lens.push('[');
                if n != TermId::UNSIZED {
                    self.term(n, &mut lens);
                }
                lens.push(']');
                elem = e;
            }
            self.term(elem, out);
            out.push_str(&lens);
            return;
        }
        match w.terms.get(t) {
            Term::Error => out.push_str("<unknown>"),
            Term::Void => out.push_str("void"),
            Term::Type => out.push_str("type"),
            Term::InitList => out.push_str("{...}"),
            Term::Unsized | Term::Refl => {}
            Term::NoneType => out.push_str("none"),
            Term::NullType => out.push_str("nullptr"),
            Term::Overload => out.push_str("function"),
            Term::String => out.push_str("String"),
            Term::Scalar(s) => out.push_str(s.name()),
            Term::Ref { sym, args } => {
                out.push_str(w.sym_name(sym));
                // Arguments of the declarations around this one say nothing new inside a message.
                let own = match w.generics.get(&sym) {
                    Some(&g) => {
                        let g = &w.generics_table[g];
                        (g.outer as usize, g.own as usize)
                    }
                    None => (0, usize::MAX),
                };
                if !w.has(sym, flag::HAS_GENERICS) {
                    return;
                }
                let shown = w
                    .terms
                    .list(args)
                    .iter()
                    .copied()
                    .skip(own.0)
                    .take(own.1)
                    .filter(|&t| !self.is_proof(t));
                let mut first = true;
                let shown: slag_base::List<TermId> = shown.collect();
                for t in shown {
                    out.push_str(if first { "<" } else { ", " });
                    first = false;
                    self.term(t, out);
                }
                if !first {
                    out.push('>');
                }
            }
            Term::Param(i) => self.param(i, out),
            Term::Proj { witness, req, .. } => {
                match w.terms.get(witness) {
                    Term::Param(i) => {
                        let subject = self
                            .names
                            .and_then(|g| g.params.get(i as usize))
                            .map(|p| p.subject);
                        match subject {
                            Some(t) => self.term(t, out),
                            None => self.param(i, out),
                        }
                    }
                    Term::Proj { .. } => {
                        // The type behind a derived proof is that of the first one.
                        let mut root = witness;
                        while let Term::Proj { witness, .. } = w.terms.get(root) {
                            root = witness;
                        }
                        self.term(root, out);
                    }
                    _ => self.term(witness, out),
                }
                out.push('.');
                out.push_str(w.sym_name(req));
            }
            Term::Func { params, result, .. } => {
                out.push('(');
                self.list(params, out);
                out.push_str(") -> ");
                self.term(result, out);
            }
            Term::Mode { pass, ty } => {
                out.push_str(pass.text());
                self.term(ty, out);
            }
            Term::Dyn(t) => self.term(t, out),
            Term::Value { ty, bits } => self.value(ty, bits, out),
            Term::Text(n) => {
                let _ = write!(out, "{:?}", w.name(n));
            }
            Term::Composite { items, .. } => {
                out.push('{');
                self.list(items, out);
                out.push('}');
            }
            Term::Calc { op, args, .. } => self.calc(op, args, out),
            Term::Pack(items) => self.list(items, out),
            Term::Expand(t) => {
                out.push_str("expand ");
                self.term(t, out);
            }
            Term::Each(t) => {
                out.push_str("each ");
                self.term(t, out);
            }
            Term::Norm { signed, ty } => {
                out.push_str(if signed { "snorm " } else { "unorm " });
                self.term(ty, out);
            }
            Term::Opened { interface, .. } => {
                out.push_str("some ");
                self.term(interface, out);
            }
        }
    }
    fn value(&mut self, ty: TermId, bits: u64, out: &mut Text) {
        let w = self.w;
        if let Some(e) = w.is_enum(ty) {
            let case = w.children_of(e).iter().copied().find(|&c| {
                w.kind(c) == Kind::Case
                    && matches!(w.values.get(&c), Some(Fact::Done(Some(v)))
                        if w.terms.as_int(*v) == Some(bits as i64))
            });
            match case {
                Some(c) => {
                    let _ = write!(out, "{}.{}", w.sym_name(e), w.sym_name(c));
                }
                None => _ = write!(out, "{}({})", w.sym_name(e), bits as i64),
            }
            return;
        }
        let _ = match ty.as_scalar() {
            Some(Scalar::Bool) => write!(out, "{}", bits != 0),
            Some(Scalar::F16) => {
                write!(out, "{}", slag_base::float::from_f16_bits(bits as u16))
            }
            Some(Scalar::F32) => write!(out, "{}", f32::from_bits(bits as u32)),
            Some(Scalar::F64) => write!(out, "{}", f64::from_bits(bits)),
            Some(s) if !s.is_signed() => write!(out, "{bits}"),
            _ => write!(out, "{}", bits as i64),
        };
    }
    fn calc(&mut self, op: Calc, args: ListId, out: &mut Text) {
        let sign = match op {
            Calc::Add => " + ",
            Calc::Sub => " - ",
            Calc::Mul => " * ",
            Calc::Div => " / ",
            Calc::Rem => " % ",
            Calc::Shl => " << ",
            Calc::Shr => " >> ",
            Calc::And => " & ",
            Calc::Or => " | ",
            Calc::Xor => " ^ ",
            Calc::Lt => " < ",
            Calc::Le => " <= ",
            Calc::Eq => " == ",
            Calc::Ne => " != ",
            Calc::LogicAnd => " && ",
            Calc::LogicOr => " || ",
            Calc::Neg => "-",
            Calc::BitNot => "~",
            Calc::Not => "!",
            Calc::Select => "select",
            Calc::Cast => "",
            Calc::Count => "countof",
            Calc::SizeOf => "sizeof",
            Calc::AlignOf => "alignof",
        };
        match (op, self.w.terms.list(args)) {
            (Calc::Neg | Calc::BitNot | Calc::Not | Calc::Cast, &[a]) => {
                out.push_str(sign);
                self.operand(a, out);
            }
            (Calc::Count | Calc::SizeOf | Calc::AlignOf | Calc::Select, _) => {
                out.push_str(sign);
                out.push('(');
                self.list(args, out);
                out.push(')');
            }
            (_, &[a, b]) => {
                self.operand(a, out);
                out.push_str(sign);
                self.operand(b, out);
            }
            _ => out.push_str("..."),
        }
    }
    fn operand(&mut self, t: TermId, out: &mut Text) {
        if matches!(self.w.terms.get(t), Term::Calc { .. }) {
            out.push('(');
            self.term(t, out);
            out.push(')');
        } else {
            self.term(t, out);
        }
    }
}
