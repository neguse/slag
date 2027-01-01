//! Types as text, for messages.

use crate::world::*;
use core::fmt::Write;
use slag_base::{List, Name, Text, text};
use slag_ir::{Calc, ListId, Pass, Scalar, Sym, Term, TermId};

impl World {
    /// A function as messages show it. The arguments for what is around it take the place of its parameters.
    pub(crate) fn signature(&mut self, s: Sym, outer: ListId) -> Res<Text> {
        let sig = self.sig(s)?;
        let g = self.generics(s)?;
        let mut args = List::from(self.terms.list(outer));
        for i in args.len()..self.generics_table[g].params.len() {
            args.push(self.terms.param(i as u32));
        }
        let args = self.terms.add_list(&args);
        let sig = self.fill_sig(sig, args)?;
        let names = &self.generics_table[g];
        let mut t = Text::new();
        match self.kind(s) {
            Kind::Ctor => {
                t.push_str(&self.show_in(sig.this_type, Some(names)));
            }
            Kind::Subscript => t.push_str("subscript"),
            _ => {
                t.push_str("func ");
                if self.is_operator(s) {
                    t.push_str("operator");
                }
                t.push_str(self.sym_name(s));
            }
        }
        let own: List<Text> = names.params[names.outer as usize..]
            .iter()
            .take(names.own as usize)
            .map(|p| text!("{}", self.name(p.name)))
            .collect();
        if !own.is_empty() && self.has(s, flag::HAS_GENERICS) {
            t.push('<');
            for (i, n) in own.iter().enumerate() {
                if i > 0 {
                    t.push_str(", ");
                }
                t.push_str(n);
            }
            t.push('>');
        }
        t.push('(');
        for (i, p) in sig.params.iter().enumerate() {
            if i > 0 {
                t.push_str(", ");
            }
            if p.pass != Pass::In {
                t.push_str(self.passing_words(s, p));
                t.push(' ');
            }
            t.push_str(&self.show_in(p.ty, Some(names)));
        }
        t.push(')');
        if self.kind(s) != Kind::Ctor {
            t.push_str(" -> ");
            t.push_str(&self.show_in(sig.result, Some(names)));
        }
        if sig.throws != TermId::VOID {
            t.push_str(" throws ");
            t.push_str(&self.show_in(sig.throws, Some(names)));
        }
        Ok(t)
    }
    /// Writes a type the way the declaration would write it that is being read or checked.
    pub fn show(&self, t: TermId) -> Text {
        self.show_for(self.asked.last().map_or(self.checked, |a| a.about()), t)
    }
    /// Writes a type with the names that the generic parameters have for a declaration.
    pub(crate) fn show_for(&self, mut s: Sym, t: TermId) -> Text {
        let names = loop {
            match self.generics.get(&s) {
                Some(&Some(g)) => break Some(&self.generics_table[g]),
                _ if s.is_none() => break None,
                _ => s = self.syms[s].parent,
            }
        };
        self.show_in(t, names)
    }
    /// The name of a declaration with those of the namespaces and types around it.
    pub(crate) fn path_of(&self, s: Sym) -> Text {
        let mut path = text!("{}", self.sym_name(s));
        let mut around = self.syms[s].parent;
        while self.kind(around) == Kind::Namespace || self.kind(around).is_type() {
            path = text!("{}::{path}", self.sym_name(around));
            around = self.syms[around].parent;
        }
        path
    }
    /// The name of a type or function in the code that slag writes: `Outer.Inner.method`.
    ///
    /// People search the code for these names and see them in the tools of their drivers, so they are those that upstream writes.
    /// The arguments of generic declarations are not in them.
    pub fn code_name(&mut self, s: Sym) -> Res<Text> {
        let mut s = s;
        let mut derived = Text::new();
        while let Some(&Made::Derived(what, f)) = self.made.get(&s) {
            derived.push_str(what.prefix());
            s = f;
        }
        let mut out = Text::from(self.sym_name(s));
        let mut around = self.syms[s].parent;
        // The body that an interface gives for a requirement is not the requirement itself.
        if self.kind(s) == Kind::Func && self.kind(around) == Kind::Interface {
            out.push_str("$defaultImpl");
        }
        loop {
            if self.kind(around) == Kind::Extension {
                let t = self.type_of(around)?;
                around = self.head(t).map_or(Sym::NONE, |(s, _)| s);
            }
            let kind = self.kind(around);
            let is_part = kind.is_type()
                || matches!(kind, Kind::Namespace | Kind::Property | Kind::Subscript);
            if around.is_none() || !is_part {
                return Ok(text!("{derived}{out}"));
            }
            let name = match kind {
                Kind::Subscript => "operator[]",
                _ => self.sym_name(around),
            };
            out = text!("{name}.{out}");
            around = self.syms[around].parent;
        }
    }
    /// The name of a type in the code that slag writes.
    pub fn code_name_of_type(&mut self, t: TermId) -> Res<Text> {
        let mut t = t;
        let mut around = Text::new();
        loop {
            let inner = match self.terms.get(t) {
                Term::Ref { sym, args } => {
                    let magic = self.magic.get(&sym).map(|&m| self.name(m));
                    match magic {
                        Some("optional") => around.push_str("_slang_Optional_"),
                        Some("pair") => around.push_str("DiffPair_"),
                        Some("context") => return Ok(text!("{around}s_bwdCallableCtx")),
                        // These have a short form with their arguments, such as `float3`.
                        Some("vector" | "matrix" | "array" | "ptr") => {
                            return Ok(text!("{around}{}", self.show(t)));
                        }
                        _ => return Ok(text!("{around}{}", self.code_name(sym)?)),
                    }
                    self.terms.list(args).first().copied()
                }
                _ => None,
            };
            // Which type a pair or an optional value is made of is all that there is to say about it.
            match inner {
                Some(inner) => t = inner,
                None => return Ok(text!("{around}{}", self.show(t))),
            }
        }
    }
    /// A type with the names of what is around it, by which a host can name it.
    pub fn full_name(&self, t: TermId) -> Text {
        let mut around = List::new();
        let mut s = self
            .head_read(t)
            .map_or(Sym::NONE, |(s, _)| self.syms[s].parent);
        while !s.is_none() && self.kind(s) != Kind::Module {
            if self.kind(s) == Kind::Namespace || self.kind(s).is_type() {
                around.push(self.sym_name(s));
            }
            s = self.syms[s].parent;
        }
        let mut out = Text::new();
        for name in around.iter().rev() {
            out.push_str(name);
            out.push_str("::");
        }
        out.push_str(&self.show(t));
        out
    }
    /// Writes a type the way a program would write it. Parameters get their names from `names`.
    pub fn show_in(&self, t: TermId, names: Option<&Generics>) -> Text {
        self.show_as::<false>(t, names)
    }
    /// The same, with the names of what is around each declaration when `FULL` is set.
    pub(crate) fn show_as<const FULL: bool>(&self, t: TermId, names: Option<&Generics>) -> Text {
        let mut out = Text::new();
        Show::<FULL> {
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

struct Show<'a, const FULL: bool> {
    w: &'a World,
    names: Option<&'a Generics>,
    depth: u32,
}

impl<const FULL: bool> Show<'_, FULL> {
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
            Term::Each { pack: t, .. }
            | Term::Expand { pattern: t, .. }
            | Term::End { pack: t, .. }
            | Term::Trim { pack: t, .. }
            | Term::Branch { empty: t, .. } => self.is_proof(t),
            _ => false,
        }
    }
    fn param(&self, i: u32, out: &mut Text) {
        match self.names.and_then(|g| g.params.get(i as usize)) {
            Some(p) if p.name != Name::NONE => out.push_str(self.w.name(p.name)),
            _ => _ = write!(out, "${i}"),
        }
    }
    /// The length of an array, which is left out where the program does not write one.
    fn length(&mut self, n: TermId, out: &mut Text) {
        let hides = |i: u32| {
            let param = self.names.and_then(|g| g.params.get(i as usize));
            param.is_some_and(|p| p.kind == ParamKind::Length)
        };
        match self.w.terms.get(n) {
            _ if n == TermId::UNSIZED => {}
            Term::Param(i) if hides(i) => {}
            _ => self.term(n, out),
        }
    }
    /// The type that a proof is about.
    fn proven_type(&mut self, proof: TermId, out: &mut Text) {
        let w = self.w;
        match w.terms.get(proof) {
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
            Term::Proj { witness, req, .. } => {
                self.proven_type(witness, out);
                let parent = w.syms[req].parent;
                if w.kind(parent) == Kind::Assoc {
                    let _ = write!(out, ".{}", w.sym_name(parent));
                }
                // The names that lead from the interface to the type which its constraint is about.
                let mut path = slag_base::List::new();
                let mut t = match w.claims.get(&req) {
                    Some(Fact::Done(c)) if w.kind(req) == Kind::Constraint => c.subject,
                    _ => return,
                };
                while let Term::Proj { witness, req, .. } = w.terms.get(t) {
                    if w.kind(req) == Kind::Assoc {
                        path.push(req);
                    }
                    t = witness;
                }
                for &s in path.iter().rev() {
                    let _ = write!(out, ".{}", w.sym_name(s));
                }
            }
            Term::Ref { sym, args }
                if w.kind(sym) == Kind::Base && w.kind(w.syms[sym].parent) != Kind::Extension =>
            {
                self.declared(w.syms[sym].parent, args, out);
            }
            Term::Ref { sym, .. }
                if w.kind(sym) == Kind::Base
                    && let Some(&Fact::Done(t)) = w.types.get(&w.syms[sym].parent) =>
            {
                out.push_str(&w.show_for(w.syms[sym].parent, t));
            }
            // The members of an element belong to all of `each T`, which a program writes with parentheses.
            Term::Each { pack, .. } => {
                out.push_str("(each ");
                self.proven_type(pack, out);
                out.push(')');
            }
            Term::Pack(items) => {
                for (i, &t) in w.terms.list(items).iter().enumerate() {
                    out.push_str(if i > 0 { ", " } else { "" });
                    self.proven_type(t, out);
                }
            }
            _ => self.term(proof, out),
        }
    }
    fn declared(&mut self, sym: Sym, args: ListId, out: &mut Text) {
        let w = self.w;
        let start = out.len();
        let around = w.syms[sym].parent;
        // `IWhole.Part` is not the `Part` of any type, and nothing else in a message would say so.
        let is_open = w.kind(sym) == Kind::Assoc;
        if FULL && w.kind(around) == Kind::Namespace {
            out.push_str(&w.path_of(around).replace("::", "."));
            out.push('.');
        } else if (FULL || is_open) && w.kind(around).is_type() && self.depth <= MAX_DEPTH {
            self.depth += 1;
            self.declared(around, args, out);
            self.depth -= 1;
            out.push('.');
        }
        out.push_str(match w.kind(sym) {
            Kind::Block => w.block_name(sym),
            _ => w.sym_name(sym),
        });
        if !w.has(sym, flag::HAS_GENERICS) {
            return;
        }
        let mut own = w.terms.list(args);
        if let Some(&Some(g)) = w.generics.get(&sym) {
            // Arguments of the declarations around this one say nothing new inside a message.
            let g = &w.generics_table[g];
            let first = own.len().min(g.outer as usize);
            own = &own[first..own.len().min(first + g.own as usize)];
            // A program leaves out what is the default at the end.
            let defaults = g.params.get(first..).unwrap_or_default();
            while let Some((last, rest)) = own.split_last()
                && defaults
                    .get(rest.len())
                    .is_some_and(|p| p.default == Some(*last))
            {
                own = rest;
            }
        }
        let mut first = true;
        let shown = own.iter().copied().filter(|&t| !self.is_proof(t));
        let mut shown: slag_base::List<TermId> = shown.collect();
        if let Some((name, arguments)) = w.texture_name(sym, &shown) {
            out.truncate(start);
            out.push_str(&name);
            shown = arguments;
        }
        for t in shown {
            out.push_str(if first { "<" } else { ", " });
            first = false;
            self.term(t, out);
        }
        if !first {
            out.push('>');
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
            self.length(n, &mut lens);
            lens.push(']');
            while let Some((e, n)) = w.as_array(elem) {
                lens.push('[');
                self.length(n, &mut lens);
                lens.push(']');
                elem = e;
            }
            self.term(elem, out);
            out.push_str(&lens);
            return;
        }
        if let Some((a, b)) = w.both_parts(t) {
            self.term(a, out);
            out.push_str(" & ");
            self.term(b, out);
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
            Term::AddressNumber { is_signed: true } => out.push_str("intptr_t"),
            Term::AddressNumber { is_signed: false } => out.push_str("uintptr_t"),
            Term::Ref { sym, args } => {
                // The differential type that the compiler makes for a struct only means something together with that struct.
                let is_made = w.has(sym, flag::MADE) && w.syms[sym].name == w.attrs.differential;
                let sym = if is_made { w.syms[sym].parent } else { sym };
                self.declared(sym, args, out);
                if is_made {
                    let _ = write!(out, ".{}", w.name(w.attrs.differential));
                }
            }
            Term::Param(i) => self.param(i, out),
            Term::Proj { witness, req, .. } => {
                self.proven_type(witness, out);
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
            Term::Calc { op, ty, args } => self.calc(op, ty, args, out),
            Term::Pack(items) => self.list(items, out),
            Term::Expand { pattern: t, .. } => {
                out.push_str("expand ");
                self.term(t, out);
            }
            Term::Each { pack: t, .. } => {
                out.push_str("each ");
                self.term(t, out);
            }
            Term::End { pack, last } => {
                out.push_str(if last { "__last(" } else { "__first(" });
                self.term(pack, out);
                out.push(')');
            }
            Term::Trim { pack, last } => {
                out.push_str(if last { "__trimLast(" } else { "__trimFirst(" });
                self.term(pack, out);
                out.push(')');
            }
            Term::Branch {
                pack,
                empty,
                filled,
            } => {
                out.push_str("__packBranch(");
                for (i, t) in [pack, empty, filled].into_iter().enumerate() {
                    out.push_str(if i > 0 { ", " } else { "" });
                    self.term(t, out);
                }
                out.push(')');
            }
            Term::Shape { op, args } => {
                out.push_str(match op {
                    slag_ir::Shape::Concat => "__shapeConcat(",
                    slag_ir::Shape::Permute => "__shapePermute(",
                    slag_ir::Shape::Swap => "__shapeSwap(",
                    slag_ir::Shape::Reduce => "__shapeReduce(",
                });
                for (i, &t) in self.w.terms.list(args).iter().enumerate() {
                    out.push_str(if i > 0 { ", " } else { "" });
                    self.term(t, out);
                }
                out.push(')');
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
            match FULL {
                true => self.declared(e, ListId::EMPTY, out),
                false => out.push_str(w.sym_name(e)),
            }
            let _ = match case {
                Some(c) => write!(out, ".{}", w.sym_name(c)),
                None => write!(out, "({})", bits as i64),
            };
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
    fn calc(&mut self, op: Calc, ty: TermId, args: ListId, out: &mut Text) {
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
            Calc::Count => "countof",
            Calc::SizeOf => "sizeof",
            Calc::AlignOf => "alignof",
            Calc::Holds => "holds",
            Calc::Same => " is ",
            Calc::Target => "target",
            Calc::Stage => "stage",
            Calc::Demand => "demand",
            Calc::Cast | Calc::Specialized | Calc::Read => "",
        };
        match (op, self.w.terms.list(args)) {
            (Calc::Specialized | Calc::Read, &[a]) => self.term(a, out),
            (Calc::Cast, &[a]) => {
                self.term(ty, out);
                out.push('(');
                self.term(a, out);
                out.push(')');
            }
            (Calc::Neg | Calc::BitNot | Calc::Not, &[a]) => {
                out.push_str(sign);
                self.operand(a, out);
            }
            (
                Calc::Count
                | Calc::SizeOf
                | Calc::AlignOf
                | Calc::Select
                | Calc::Holds
                | Calc::Target
                | Calc::Stage
                | Calc::Demand,
                _,
            ) => {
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
        let is_whole = |op| matches!(op, Calc::Cast | Calc::Specialized | Calc::Read);
        if matches!(self.w.terms.get(t), Term::Calc { op, .. } if !is_whole(op)) {
            out.push('(');
            self.term(t, out);
            out.push(')');
        } else {
            self.term(t, out);
        }
    }
}
