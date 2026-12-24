//! Declarations as text, for the reader of an editor's window.
//!
//! The text follows what a program would write, with the names of what is around the declaration and the types that its parameters have at that place.

use crate::diff::Level;
use crate::notes::{Used, Variable};
use crate::world::*;
use core::fmt::Write;
use slag_base::{List, Text, text};
use slag_ir::{ListId, Pass, Sym, Term, TermId};
use slag_syntax::{Ast, DeclId, DeclKind, Expr, ExprId, FloatSuffix, IntSuffix, ModKind, Word};

/// Deeper parts of a default value are written as `...`.
const MAX_DEPTH: u32 = 8;

/// A declaration as text.
#[derive(Clone, Default, Debug)]
pub struct Heading {
    pub text: Text,
    /// Where the parameters stand in it, or the generic ones when the arguments are to go in `<...>`.
    pub params: List<(u32, u32)>,
}

/// What the arguments are for that a heading helps to write.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Brackets {
    Round,
    /// `<...>`
    Angle,
}

/// A declaration with the arguments and the names for its own parameters.
struct Seen {
    args: ListId,
    names: Generics,
    /// The parameters of its own that it was given nothing for.
    open: usize,
}

impl World {
    /// The names of the parameters that a place sees, and after them those of the declaration that got no argument there.
    fn seen(&mut self, cx: GenericsId, u: &Used) -> Res<Seen> {
        let g = self.generics(u.sym)?;
        let g = self.generics_table[g].clone();
        let mut names = self.generics_table[cx].clone();
        let mut args = List::from(self.terms.list(u.args));
        args.truncate(g.params.len());
        let (known, first) = (args.len(), names.params.len());
        for p in &g.params[known..] {
            args.push(self.terms.param(names.params.len() as u32));
            names.params.push(*p);
        }
        let args = self.terms.add_list(&args);
        for i in first..names.params.len() {
            let p = names.params[i];
            // A proof is only shown as the type that it is about.
            names.params[i].subject = self.terms.subst(p.subject, args);
            names.params[i].ty = self.terms.subst(p.ty, args);
        }
        let open = (g.outer as usize + g.own as usize).saturating_sub(known.max(g.outer as usize));
        Ok(Seen { args, names, open })
    }
    /// A type with the names of what is around each declaration in it.
    pub fn show_full(&self, cx: GenericsId, t: TermId) -> Text {
        self.show_as::<true>(t, Some(&self.generics_table[cx]))
    }
    /// A declaration the way it looks at the place where `cx` has the parameters.
    pub fn heading(&mut self, cx: GenericsId, u: &Used, brackets: Brackets) -> Res<Heading> {
        let seen = self.seen(cx, u)?;
        let s = u.sym;
        let ast = self.ast_of(s);
        let d = self.syms[s].decl;
        let kind = self.kind(s);
        let mut out = Heading::default();
        let is_static_field = kind == Kind::Global && self.owner(s).is_some();
        out.text.push_str(match kind {
            Kind::Field | Kind::Bits | Kind::Global if self.is_required(s) => {
                "(associated constant) "
            }
            Kind::Field | Kind::Bits => "(field) ",
            Kind::Global if is_static_field => "(field) ",
            Kind::Global if self.has(s, flag::LET) => "(global value) ",
            Kind::Global => "(global variable) ",
            _ => "",
        });
        if !self.is_made(s) {
            self.words(&ast, d, &mut out.text);
        }
        let show = |w: &World, t: TermId| w.show_as::<true>(t, Some(&seen.names));
        match kind {
            Kind::Func => out.text.push_str("func "),
            Kind::Struct => out.text.push_str("struct "),
            Kind::Class => out.text.push_str("class "),
            Kind::Interface => out.text.push_str("interface "),
            Kind::Enum => out.text.push_str("enum "),
            Kind::Namespace => out.text.push_str("namespace "),
            Kind::Module => out.text.push_str("module "),
            Kind::Assoc => out.text.push_str("associatedtype "),
            Kind::Property => out.text.push_str("property "),
            Kind::Extension => out.text.push_str("extension "),
            Kind::Alias => out.text.push_str("typealias "),
            Kind::Block => out.text.push_str(match ast.decls[d].kind {
                // The word in front of a block of GLSL, such as `uniform`, is written already.
                DeclKind::Block => "",
                DeclKind::TBuffer => "tbuffer ",
                _ => "cbuffer ",
            }),
            Kind::Other if ast.decls[d].kind == DeclKind::Attribute => {
                out.text.push_str("attribute ");
            }
            Kind::Case | Kind::Field | Kind::Bits | Kind::Global => {
                let t = self.type_of(s)?;
                let t = self.fill(t, seen.args)?;
                let _ = write!(out.text, "{} ", show(self, t));
            }
            _ => {}
        }
        if kind == Kind::Extension {
            let t = self.type_of(s)?;
            let t = self.fill(t, seen.args)?;
            out.text.push_str(&show(self, t));
            return Ok(out);
        }
        let around = self.path_before(s, seen.args, &seen.names)?;
        out.text.push_str(&around);
        out.text.push_str(match kind {
            Kind::Ctor => "init",
            Kind::Subscript => "__subscript",
            Kind::Block => self.block_name(s),
            _ => self.sym_name(s),
        });
        self.own_generics(s, &seen, brackets, &mut out)?;
        match kind {
            Kind::Func | Kind::Ctor | Kind::Subscript => {
                let sig = self.sig(s)?;
                let sig = self.fill_sig(sig, seen.args)?;
                if brackets == Brackets::Round {
                    self.params(&ast, &sig, &seen.names, &mut out);
                }
                if kind != Kind::Ctor {
                    let _ = write!(out.text, " -> {}", show(self, sig.result));
                }
                if sig.throws != TermId::VOID {
                    let _ = write!(out.text, " throws {}", show(self, sig.throws));
                }
            }
            Kind::Property => {
                let sig = self.sig(s)?;
                let sig = self.fill_sig(sig, seen.args)?;
                let _ = write!(out.text, " : {}", show(self, sig.result));
            }
            Kind::Alias => {
                let t = self.type_of(s)?;
                let t = self.fill(t, seen.args)?;
                let _ = write!(out.text, " = {}", self.long_name(t, &seen.names));
            }
            Kind::Case | Kind::Global | Kind::Field => {
                if let Some(v) = self.value_of(s)? {
                    let v = self.fill(v, seen.args)?;
                    self.shown_value(v, &seen.names, &mut out.text);
                }
            }
            // The variable of a block of GLSL has a name of its own.
            Kind::Block if self.sym_name(s) != self.block_name(s) => {
                let _ = write!(out.text, " {}", self.sym_name(s));
            }
            _ => {}
        }
        Ok(out)
    }
    /// Whether this is a variable that an interface asks for.
    fn is_required(&self, s: Sym) -> bool {
        self.kind(self.syms[s].parent) == Kind::Interface
    }
    /// The words in front of a declaration that say something to its users.
    fn words(&self, ast: &Ast, d: DeclId, out: &mut Text) {
        for m in ast.mods(d) {
            let ModKind::Word(w) = m.kind else {
                continue;
            };
            let is_plain = !w.text().starts_with("__")
                && !matches!(w, Word::ImplicitConversion | Word::EnumClass);
            if is_plain {
                let _ = write!(out, "{} ", w.text());
            }
        }
    }
    /// What stands before the name of a declaration, with its last dot.
    fn path_before(&mut self, s: Sym, args: ListId, names: &Generics) -> Res<Text> {
        let around = self.syms[s].parent;
        let mut out = Text::new();
        match self.kind(around) {
            Kind::Namespace => _ = write!(out, "{}::", self.path_of(around)),
            Kind::Interface => {
                let n = self.generics_len(around)? as usize;
                let this = self.terms.list(args).get(n).copied();
                let this = match this.map(|t| self.terms.get(t)) {
                    Some(Term::Opened { interface, .. }) => Some(interface),
                    _ => this,
                };
                let this = this.map(|t| self.show_as::<true>(t, Some(names)));
                match this.as_deref() {
                    // Only a type is another one for each type that has the interface.
                    None | Some("This") if self.kind(s) != Kind::Assoc => {
                        let _ = write!(out, "{}.", self.path_of(around));
                    }
                    this => _ = write!(out, "{}.", this.unwrap_or("This")),
                }
            }
            k if k.has_members() && !self.is_open_block(around) => {
                let t = match k {
                    Kind::Extension => self.type_of(around)?,
                    _ => self.self_ref(around)?,
                };
                let t = self.fill(t, args)?;
                let _ = write!(out, "{}.", self.show_as::<true>(t, Some(names)));
            }
            _ => {}
        }
        Ok(out)
    }
    /// The arguments for the generic parameters of the declaration, or their names.
    fn own_generics(
        &mut self,
        s: Sym,
        seen: &Seen,
        brackets: Brackets,
        out: &mut Heading,
    ) -> Res<()> {
        if !self.has(s, flag::HAS_GENERICS) {
            return Ok(());
        }
        let g = self.generics(s)?;
        let (from, own) = (
            self.generics_table[g].outer as usize,
            self.generics_table[g].own as usize,
        );
        let args = List::from(&self.terms.list(seen.args)[from..from + own]);
        for (i, &t) in args.iter().enumerate() {
            out.text.push_str(if i == 0 { "<" } else { ", " });
            let start = out.text.len() as u32;
            let param = match self.terms.get(t) {
                // Those without an argument are the last ones.
                Term::Param(n) if i + seen.open >= own => seen.names.params.get(n as usize),
                _ => None,
            };
            match param {
                Some(p) => {
                    let p = *p;
                    // Whoever writes the arguments wants to know what they are.
                    let is_long = brackets == Brackets::Angle || p.kind.is_pack();
                    let shown = match is_long {
                        true => self.show_param(&p, &seen.names),
                        false => text!("{}", self.name(p.name)),
                    };
                    out.text.push_str(&shown);
                }
                None => {
                    let shown = self.show_as::<true>(t, Some(&seen.names));
                    out.text.push_str(&shown);
                }
            }
            if brackets == Brackets::Angle {
                out.params.push((start, out.text.len() as u32));
            }
        }
        out.text.push_str(if own > 0 { ">" } else { "" });
        Ok(())
    }
    /// A generic parameter as it is declared.
    fn show_param(&self, p: &GenericParam, names: &Generics) -> Text {
        let (name, ty) = (self.name(p.name), p.ty);
        let show = |t| self.show_as::<true>(t, Some(names));
        match p.kind {
            ParamKind::Value => text!("{} {name}", show(ty)),
            ParamKind::TypePack => text!("each {name}"),
            ParamKind::ValuePack => text!("let each {name} : {}", show(ty)),
            _ => text!("{name}"),
        }
    }
    /// A generic parameter, by its position among those of the place.
    pub fn heading_of_param(&self, cx: GenericsId, i: u32) -> Text {
        let names = &self.generics_table[cx];
        let Some(p) = names.params.get(i as usize) else {
            return Text::new();
        };
        let kind = match p.kind {
            ParamKind::Value | ParamKind::Length => "value",
            ParamKind::TypePack => "type pack",
            ParamKind::ValuePack => "value pack",
            _ => "type",
        };
        text!("(generic {kind} parameter) {}", self.show_param(p, names))
    }
    /// A type with the name of its declaration. The short name of `float3` or `Texture2D` says nothing where that name is explained.
    fn long_name(&self, t: TermId, names: &Generics) -> Text {
        let show = |t| self.show_as::<true>(t, Some(names));
        let (name, args): (&str, List<TermId>) = if let Some((elem, n)) = self.as_vector(t) {
            ("vector", [elem, n].into_iter().collect())
        } else if let Some([elem, rows, columns, _]) = self.as_matrix(t) {
            ("matrix", [elem, rows, columns].into_iter().collect())
        } else if let Some((s, args)) = self.head_read(t)
            && self.has(s, flag::LIBRARY)
            && let Some(&Some(g)) = self.generics.get(&s)
        {
            let params = self.generics_table[g].params.iter();
            let args = self.terms.list(args).iter().zip(params);
            let args = args.filter(|(_, p)| !p.kind.is_proof());
            (self.sym_name(s), args.map(|(&t, _)| t).collect())
        } else {
            return show(t);
        };
        let mut out = Text::from(name);
        for (i, &t) in args.iter().enumerate() {
            out.push_str(if i == 0 { "<" } else { ", " });
            out.push_str(&show(t));
        }
        out.push_str(if args.is_empty() { "" } else { ">" });
        out
    }
    /// A variable inside of a function.
    pub fn heading_of_variable(&self, cx: GenericsId, v: &Variable, is_let: bool) -> Text {
        let kind = match (v.pass, is_let) {
            (Some(_), _) => "parameter",
            (None, true) => "local value",
            (None, false) => "local variable",
        };
        let names = &self.generics_table[cx];
        let mut out = text!("({kind}) ");
        // `let` says it already, and objects of a class can change whatever holds them.
        let is_given = v.pass.is_none_or(|p| p == Pass::In);
        if v.is_fixed && is_given && !is_let && !self.is_class(v.ty) {
            out.push_str("const ");
        }
        out.push_str(v.pass.map_or("", passing));
        let _ = write!(out, "{} ", self.show_as::<true>(v.ty, Some(names)));
        out.push_str(self.name(v.name));
        if let Some(value) = v.value.filter(|_| v.pass.is_none()) {
            self.shown_value(value, names, &mut out);
        }
        out
    }
    /// ` = 3`, for a value that is known while compiling.
    fn shown_value(&self, v: TermId, names: &Generics, out: &mut Text) {
        let shown = match self.terms.get(v) {
            Term::Value { ty, bits } if self.is_enum(ty).is_some() => text!("{}", bits as i64),
            Term::Value { .. } => self.show_as::<true>(v, Some(names)),
            _ => return,
        };
        let _ = write!(out, " = {shown}");
    }
    fn params(&self, ast: &Ast, sig: &Sig, names: &Generics, out: &mut Heading) {
        out.text.push('(');
        for (i, p) in sig.params.iter().enumerate() {
            if i > 0 {
                out.text.push_str(", ");
            }
            let start = out.text.len() as u32;
            let decl = p.decl.filter(|&d| ast.decls.get(d).is_some());
            out.text.push_str(match decl {
                Some(d) => self.passing_of(ast, d, p.pass),
                None => passing(p.pass),
            });
            out.text.push_str(&self.show_as::<true>(p.ty, Some(names)));
            if !p.name.is_none() {
                let _ = write!(out.text, " {}", self.name(p.name));
            }
            if let Some(e) = decl.and_then(|d| ast.decls[d].init) {
                out.text.push_str(" = ");
                self.written(ast, e, 0, &mut out.text);
            }
            out.params.push((start, out.text.len() as u32));
        }
        out.text.push_str(if sig.variadic { ", ...)" } else { ")" });
    }
    /// How a parameter is passed, with the words of the language of today.
    fn passing_of(&self, ast: &Ast, d: DeclId, pass: Pass) -> &'static str {
        let has = |w| ast.has(d, w);
        if has(Word::RefReadOnly) || has(Word::Ref) && has(Word::Const) {
            "ref_readonly "
        } else if has(Word::RefWriteOnly) {
            "ref_writeonly "
        } else if has(Word::Borrow) || has(Word::ConstRef) {
            "borrow "
        } else {
            passing(pass)
        }
    }
    /// The name of a parameter with the way in which it is passed, as an argument for it shows it.
    pub fn param_label(&mut self, s: Sym, i: usize) -> Res<Option<Text>> {
        let sig = self.sig(s)?;
        let Some(&p) = self.sig_table[sig].params.get(i) else {
            return Ok(None);
        };
        if p.name.is_none() {
            return Ok(None);
        }
        let ast = self.ast_of(s);
        let pass = match p.decl.filter(|&d| ast.decls.get(d).is_some()) {
            Some(d) => self.passing_of(&ast, d, p.pass),
            None => passing(p.pass),
        };
        Ok(Some(text!("{pass}{}", self.name(p.name))))
    }
    /// An expression as it was written, without its line breaks and comments.
    fn written(&self, ast: &Ast, e: ExprId, depth: u32, out: &mut Text) {
        if depth > MAX_DEPTH {
            out.push_str("...");
            return;
        }
        let deeper = depth + 1;
        let list = |args: &[ExprId], out: &mut Text| {
            for (i, &a) in args.iter().enumerate() {
                out.push_str(if i > 0 { ", " } else { "" });
                self.written(ast, a, deeper, out);
            }
        };
        match ast.exprs[e] {
            Expr::Name(n) | Expr::GlobalName(n) => out.push_str(self.name(n)),
            Expr::Int(v, suffix, _) => {
                let suffix = match suffix {
                    IntSuffix::None => "",
                    IntSuffix::U => "u",
                    IntSuffix::L => "l",
                    IntSuffix::UL => "ul",
                    IntSuffix::LL => "ll",
                    IntSuffix::ULL => "ull",
                    IntSuffix::Z => "z",
                    IntSuffix::UZ => "uz",
                };
                let _ = write!(out, "{v}{suffix}");
            }
            Expr::Float(bits, suffix) => {
                let suffix = match suffix {
                    // Without its point, a number would look like an integer.
                    FloatSuffix::None | FloatSuffix::Float => "f",
                    FloatSuffix::Half => "h",
                    FloatSuffix::Double => "l",
                };
                let _ = write!(out, "{}{suffix}", f64::from_bits(bits));
            }
            Expr::Str(n) => _ = write!(out, "{:?}", self.name(n)),
            Expr::Bool(b) => _ = write!(out, "{b}"),
            Expr::Null => out.push_str("nullptr"),
            Expr::None => out.push_str("none"),
            Expr::This => out.push_str("this"),
            Expr::ThisType => out.push_str("This"),
            Expr::Paren(e) => self.written(ast, e, deeper, out),
            Expr::Member { base, name, .. } => {
                self.written(ast, base, deeper, out);
                let _ = write!(out, ".{}", self.name(name));
            }
            Expr::Unary { op, arg } => {
                out.push_str(op.text());
                self.written(ast, arg, deeper, out);
            }
            Expr::Binary { op, left, right } => {
                out.push('(');
                self.written(ast, left, deeper, out);
                let _ = write!(out, " {} ", op.text());
                self.written(ast, right, deeper, out);
                out.push(')');
            }
            Expr::Call { func, args } => {
                self.written(ast, func, deeper, out);
                out.push('(');
                list(ast.args(args), out);
                out.push(')');
            }
            Expr::Generic { base, args } => {
                self.written(ast, base, deeper, out);
                out.push('<');
                list(ast.args(args), out);
                out.push('>');
            }
            Expr::List { args } => {
                out.push('{');
                list(ast.args(args), out);
                out.push('}');
            }
            _ => match self.sources.text(ast.expr_spans[e]) {
                "" => out.push_str("..."),
                written => out.push_str(written),
            },
        }
    }
    /// What an editor says about the derivatives of a function, or nothing.
    pub fn derivatives_of(&mut self, s: Sym) -> Res<&'static str> {
        if self.kind(s) != Kind::Func {
            return Ok("");
        }
        Ok(match self.level(s)? {
            Level::None => "",
            Level::Forward => "Forward differentiable",
            Level::Both => "Forward and backward differentiable",
        })
    }
    /// What a member of an interface looks like when a type fulfils it.
    ///
    /// The first text is the type of the result with the words before it, the second the rest.
    pub fn requirement(&mut self, cx: GenericsId, u: &Used) -> Res<(Text, Text)> {
        let seen = self.seen(cx, u)?;
        let s = u.sym;
        let ast = self.ast_of(s);
        let d = self.syms[s].decl;
        let id = self.sig(s)?;
        let sig = self.fill_sig(id, seen.args)?;
        let show = |w: &World, t: TermId| w.show_as::<true>(t, Some(&seen.names));
        let mut out = Heading::default();
        out.text.push_str(self.sym_name(s));
        let word = if ast.has(d, Word::Static) {
            "static "
        } else {
            ""
        };
        let mut types = sig.params.iter().map(|p| p.ty).chain([sig.result]);
        if types.any(|t| show(self, t).contains("<unknown>")) {
            // The type does not say yet what the interface leaves open, so only the words of the interface are known.
            let own = self.generics(s)?;
            let names = self.generics_table[own].clone();
            let sig = self.sig_table[id].clone();
            let result = self.show_as::<true>(sig.result, Some(&names));
            self.params(&ast, &sig, &names, &mut out);
            let short = |t: &str| Text::from(t.replace("This.", "").as_str());
            return Ok((text!("{word}{}", short(&result)), short(&out.text)));
        }
        let result = show(self, sig.result);
        self.own_generics(s, &seen, Brackets::Angle, &mut out)?;
        out.params.clear();
        self.params(&ast, &sig, &seen.names, &mut out);
        if sig.throws != TermId::VOID {
            let _ = write!(out.text, " throws {}", show(self, sig.throws));
        }
        let g = self.generics(s)?;
        let outer = self.generics_table[g].outer as usize;
        let own = self.generics_table[g].params.len() - outer;
        let first = seen.names.params.len().saturating_sub(own);
        for p in &seen.names.params[first..] {
            if let ParamKind::Conforms { optional } = p.kind {
                let word = if optional { "optional " } else { "" };
                let (subject, ty) = (show(self, p.subject), show(self, p.ty));
                let _ = write!(out.text, "\n    where {word}{subject} : {ty}");
            }
        }
        Ok((text!("{word}{result}"), out.text))
    }
    /// The name by which the texts about the library know a declaration: `sin`, or `Texture2D.Sample`.
    pub fn library_path(&mut self, s: Sym) -> Text {
        let around = self.syms[s].parent;
        let name = match self.kind(s) {
            Kind::Ctor => "init",
            _ => self.sym_name(s),
        };
        let name = text!("{name}");
        let around = match self.kind(around) {
            // An extension says something about the type that it extends.
            Kind::Extension => {
                let of = self.type_of(around).ok();
                of.and_then(|t| self.head(t)).map(|(s, _)| s)
            }
            k => k.has_members().then_some(around),
        };
        match around {
            Some(a) => text!("{}.{name}", self.sym_name(a)),
            None => name,
        }
    }
}

/// The word before an argument or a parameter that is not simply given.
fn passing(p: Pass) -> &'static str {
    match p {
        Pass::In => "",
        Pass::Out => "out ",
        Pass::InOut => "inout ",
        Pass::Ref => "ref ",
        Pass::ConstRef => "borrow ",
    }
}
