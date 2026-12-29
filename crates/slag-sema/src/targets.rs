//! What a program says about single targets in the words of these.
//!
//! `__intrinsic_asm` is a statement with code of the target, and `__target_intrinsic` puts such code before a declaration.
//! `__specialized_for_target` marks a body that only one target takes.
//! What they mean depends on the target, so [`World::meaning_for`] is asked again for each one.

use crate::check::Fx;
use crate::instruction::Instruction;
use crate::tree::*;
use crate::world::*;
use slag_base::{Code, Diag, List, Name, Range, Severity, Shared, Span, Text, text};
use slag_ir::{Cap, Header, ListId, Native, Need, Op, Outside, Pass, Sym, TermId};
use slag_syntax::{ArgId, Ast, DeclId, Expr, ExprId, ModKind, Modifier};

/// A modifier for a target has a name that is not that of a target.
const NO_TARGET: Code = Code::own(205);

const INTRINSIC: &str = "__target_intrinsic";
const SPECIALIZED: &str = "__specialized_for_target";

/// The modifiers that say what a file needs.
const HEADERS: [(&str, Header); 4] = [
    ("__glsl_extension", Header::GlslExtension),
    ("__glsl_version", Header::GlslVersion),
    ("__wgsl_extension", Header::WgslExtension),
    ("__spirv_version", Header::SpirvVersion),
];

/// For which arguments of a generic function a text is meant.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Class {
    Boolean,
    Integral,
    Floating,
}

/// A text that stands for a declaration.
#[derive(Clone, Copy, Debug)]
struct Given {
    /// `None` when it is meant for every target.
    cap: Option<Cap>,
    only: Option<(Class, TermId)>,
    text: Name,
    by: Sym,
}

/// What all declarations of one function say about single targets.
#[derive(Clone, Default, Debug)]
pub(crate) struct Variants {
    texts: List<Given>,
    /// The declarations with bodies, and those that are an instruction of SPIR-V. The one without a target is for all others.
    bodies: List<(Option<Cap>, Sym)>,
}

/// What a function does on one target.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Meaning {
    /// The code before this declaration.
    Text(Sym, Name),
    /// The instruction that the attribute before this declaration names.
    Instruction(Sym, Instruction),
    /// The body of this declaration.
    Body(Sym),
    /// The body of this declaration, though every body is for another target. Upstream takes the first one then.
    Foreign(Sym),
    /// No declaration says it.
    Nothing,
}

impl Variants {
    pub fn bytes(&self) -> usize {
        let Variants { texts, bodies } = self;
        texts.bytes() + bodies.bytes()
    }
}

impl World {
    /// The modifiers with one name, from left to right.
    fn library_words<'a>(&'a self, ast: &'a Ast, d: DeclId, word: &'a str) -> List<Modifier> {
        let is_it = |m: &&Modifier| m.kind == ModKind::Library && self.names.get(m.name) == word;
        ast.mods(d).iter().filter(is_it).copied().collect()
    }
    /// The target that a modifier names. `Some(None)` when it names none, and `None` when the name is not that of a target.
    fn target_named(&self, ast: &Ast, m: &Modifier) -> Option<Option<Cap>> {
        let Some(&e) = ast.args(m.args).first() else {
            return Some(None);
        };
        let Expr::Name(n) = ast.exprs[e] else {
            return None;
        };
        let cap = Cap::find(self.names.get(n))?;
        let is_target = cap.stage().is_none()
            && (cap.need().only_target().is_some() || !cap.whole_targets().is_empty());
        is_target.then_some(Some(cap))
    }
    /// The same for what is said in its place. As in upstream, a name that is not that of a target stands for all of them.
    fn target_meant(&self, ast: &Ast, m: &Modifier) -> Option<Cap> {
        self.target_named(ast, m).flatten()
    }
    /// The targets for which a declaration has its body, where `None` stands for all of them.
    fn targets_of_body(&self, s: Sym) -> List<Option<Cap>> {
        let (ast, d) = (self.ast_of(s), self.syms[s].decl);
        let words = self.library_words(&ast, d, SPECIALIZED);
        if words.is_empty() {
            return List::from([None]);
        }
        words.iter().map(|m| self.target_meant(&ast, m)).collect()
    }
    /// Whether a declaration has a body for all targets that nothing else is said about.
    pub(crate) fn has_common_body(&self, s: Sym) -> bool {
        self.decl(s).body.is_some() && self.targets_of_body(s).contains(&None)
    }
    fn texts_of(&mut self, s: Sym) -> Res<List<Given>> {
        let (ast, d) = (self.ast_of(s), self.syms[s].decl);
        let mut out = List::new();
        for m in self.library_words(&ast, d, INTRINSIC) {
            let cap = self.target_meant(&ast, &m);
            let args = ast.args(m.args);
            let text = match args.last().map(|&e| ast.exprs[e]) {
                Some(Expr::Str(n)) => n,
                Some(Expr::Name(n)) if args.len() > 1 => n,
                _ => self.syms[s].name,
            };
            let only = match *args {
                [_, class, of, _] => self.condition_of(s, &ast, class, of)?,
                _ => None,
            };
            out.push(Given {
                cap,
                only,
                text,
                by: s,
            });
        }
        Ok(out)
    }
    /// `integral(T)`
    fn condition_of(
        &mut self,
        s: Sym,
        ast: &Ast,
        class: ExprId,
        of: ExprId,
    ) -> Res<Option<(Class, TermId)>> {
        let Expr::Name(name) = ast.exprs[class] else {
            return Ok(None);
        };
        let class = match self.names.get(name) {
            "boolean" => Class::Boolean,
            "integral" => Class::Integral,
            "floating" => Class::Floating,
            _ => {
                let name = text!("{}", self.names.get(name));
                let at = ast.expr_spans[class];
                let what = text!("the condition '{name}' before a text for a target");
                self.diags.push(Diag::unsupported(
                    at,
                    what,
                    "write 'boolean', 'integral' or 'floating'",
                ));
                return Ok(None);
            }
        };
        let of = Fx::for_decl(self, s)?.value_type(of)?;
        Ok(Some((class, of)))
    }
    fn is_of_class(class: Class, ty: TermId) -> bool {
        match (class, ty.as_scalar()) {
            (Class::Boolean, _) => ty == TermId::BOOL,
            (Class::Integral, Some(s)) => s.is_int(),
            (Class::Floating, Some(s)) => s.is_float(),
            _ => false,
        }
    }

    /// What the declarations of a function say about single targets. `None` for nearly every function, which says nothing.
    fn variants(&mut self, s: Sym) -> Res<Option<Shared<Variants>>> {
        let d = self.syms[s];
        if d.flags & (flag::LIBRARY | flag::MADE) != 0
            || !matches!(d.kind, Kind::Func | Kind::Ctor) && !d.kind.is_accessor()
        {
            return Ok(None);
        }
        if let Some(v) = self.variants.get(&s) {
            return Ok(v.clone());
        }
        let first = self.first_of(s)?;
        let mut all = List::new();
        // An accessor has no other declarations, and nobody finds it by its name.
        let named = match d.kind.is_accessor() {
            true => List::from([s]),
            false => List::from(self.named_in(d.parent, d.name)),
        };
        for t in named {
            if t == s || self.kind(t) == Kind::Func && self.first_of(t)? == first {
                all.push(t);
            }
        }
        let has_words = |t: &Sym| {
            let (ast, d) = (self.ast_of(*t), self.syms[*t].decl);
            ast.attr(d, self.attrs.instruction).is_some()
                || [INTRINSIC, SPECIALIZED]
                    .iter()
                    .any(|w| !self.library_words(&ast, d, w).is_empty())
        };
        let found = if all.iter().any(has_words) {
            let mut v = Variants::default();
            // Upstream takes a body for all targets before the texts of declarations that have none.
            let has_common = all.iter().any(|&t| self.has_common_body(t));
            for &t in &all {
                let has_body = self.decl(t).body.is_some();
                if has_body || !has_common {
                    v.texts.extend(self.texts_of(t)?);
                }
                let is_instruction = self.instruction_of(t).is_some();
                if has_body || is_instruction {
                    let caps = self.targets_of_body(t).into_iter();
                    // The same holds for an instruction.
                    let caps = caps.filter(|c| c.is_some() || has_body || !has_common);
                    v.bodies.extend(caps.map(|c| (c, t)));
                }
            }
            Some(Shared::new(v))
        } else {
            None
        };
        self.variants.insert(s, found.clone());
        Ok(found)
    }
    /// What a function does on a target, for these generic arguments. `None` when it does the same everywhere.
    pub fn meaning_for(&mut self, s: Sym, args: ListId, has: &Need) -> Res<Option<Meaning>> {
        let Some(v) = self.variants(s)? else {
            return Ok(None);
        };
        let mut texts: List<&Given> = List::new();
        for t in &v.texts {
            let fits = match t.only {
                Some((class, of)) => {
                    let ty = self.fill(of, args)?;
                    Self::is_of_class(class, ty)
                }
                None => true,
            };
            if fits {
                texts.push(t);
            }
        }
        let caps: List<Option<Cap>> = texts.iter().map(|t| t.cap).collect();
        if let Some(i) = has.best_case(&caps) {
            return Ok(Some(Meaning::Text(texts[i].by, texts[i].text)));
        }
        let with_body = |s: &Sym| self.decl(*s).body.is_some();
        // Where a function cannot be an instruction, a declaration that is nothing else says nothing.
        let is_code =
            |b: &&(Option<Cap>, Sym)| with_body(&b.1) || Self::takes_instruction(has, false);
        let bodies: List<(Option<Cap>, Sym)> = v.bodies.iter().filter(is_code).copied().collect();
        let caps: List<Option<Cap>> = bodies.iter().map(|b| b.0).collect();
        Ok(Some(match has.best_case(&caps).map(|i| bodies[i].1) {
            Some(by) => match self.instruction_of(by) {
                Some(i) if Self::takes_instruction(has, with_body(&by)) => {
                    Meaning::Instruction(by, i)
                }
                _ => Meaning::Body(by),
            },
            None => match v.bodies.iter().map(|b| b.1).find(with_body) {
                Some(by) => Meaning::Foreign(by),
                None => Meaning::Nothing,
            },
        }))
    }
    /// Whether code of the target can stand for a call of this function.
    ///
    /// A function that throws gives more than such code does, and a function that is an argument has no name there.
    pub fn can_be_text(&mut self, s: Sym) -> Res<bool> {
        let sig = self.sig(s)?;
        let sig = &self.sig_table[sig];
        let is_plain = sig.throws == TermId::VOID && !sig.variadic;
        let params = sig.params.iter();
        Ok(is_plain && params.clone().all(|p| !self.is_function(p.ty)) && !self.gives_place(s)?)
    }
    /// What a program calls a function. Constructors and accessors have no name of their own.
    pub fn name_in_program(&self, s: Sym) -> &str {
        let around = self.syms[s].parent;
        match self.kind(s) {
            Kind::Ctor if self.kind(around).is_type() => self.sym_name(around),
            Kind::Ctor => "__init",
            Kind::Get | Kind::Set | Kind::RefGet if self.kind(around) == Kind::Subscript => {
                "__subscript"
            }
            Kind::Get | Kind::Set | Kind::RefGet => self.sym_name(around),
            _ => self.sym_name(s),
        }
    }
    /// The instruction for the text of a function. An author can promise that nobody misses it when its value is not used.
    pub fn native_op(&mut self, s: Sym) -> Res<Op> {
        let is_pure = self.has_attr(s, self.attrs.read_none);
        // What it writes to a place of the caller is not missing before anybody reads that.
        let is_value = |p: &Param| p.pass == Pass::In;
        Ok(
            match is_pure && self.passed_params(s)?.iter().all(is_value) {
                true => Op::NativeRead,
                false => Op::Native,
            },
        )
    }
    /// The targets that a function has code for, as messages name them.
    pub fn targets_with_code(&mut self, s: Sym) -> Res<Text> {
        let v = self.variants(s)?.unwrap_or_default();
        let texts = v.texts.iter().filter_map(|t| t.cap);
        let bodies = v.bodies.iter().flat_map(|&(cap, s)| {
            // A declaration that is only an instruction has code where a function can be one.
            let own = Self::targets_of_instructions();
            let own = own.filter(move |c| cap.is_none_or(|named| named == *c));
            let is_body = self.decl(s).body.is_some();
            let named = cap.filter(|_| is_body).into_iter();
            named.chain(own.filter(move |_| !is_body))
        });
        let mut names: List<Text> = List::new();
        for c in texts.chain(bodies) {
            let name = text!("'{}'", c.public_name());
            if !names.contains(&name) {
                names.push(name);
            }
        }
        Ok(Text::joined(&names, ", "))
    }
    /// Whether two declarations of one function say something for the same target.
    pub(crate) fn meet_on_a_target(&self, old: Sym, new: Sym) -> bool {
        // Upstream takes the first of several that name no target, without a word.
        let targets = |s: Sym| -> List<Option<Cap>> {
            let (ast, d) = (self.ast_of(s), self.syms[s].decl);
            let has_body = self.decl(s).body.is_some();
            let word = if has_body { SPECIALIZED } else { INTRINSIC };
            let words = self.library_words(&ast, d, word);
            if has_body && words.is_empty() {
                return List::from([None]);
            }
            let named = words.iter().filter_map(|m| self.target_named(&ast, m));
            named.collect()
        };
        let old = targets(old);
        targets(new).iter().any(|t| old.contains(t))
    }

    /// What a file with this function or type needs, in the order of the source.
    pub fn headers_of(&self, s: Sym) -> List<(Header, Name)> {
        let d = self.syms[s];
        if d.flags & (flag::LIBRARY | flag::MADE) != 0 {
            return List::new();
        }
        let ast = self.ast_of(s);
        let mut out = List::new();
        for m in ast.mods(d.decl) {
            let word = self.names.get(m.name);
            let header = HEADERS.iter().find(|(w, _)| *w == word);
            let (Some(&(_, header)), ModKind::Library) = (header, m.kind) else {
                continue;
            };
            let arg = ast.args(m.args).first();
            if let Some(Expr::Str(n) | Expr::Name(n)) = arg.map(|&e| ast.exprs[e]) {
                out.push((header, n));
            }
        }
        out
    }
    /// What a target calls a struct or a field, when the program says so.
    pub fn native_name(&mut self, s: Sym, has: &Need) -> Res<Option<Name>> {
        let texts = self.texts_of(s)?;
        let caps: List<Option<Cap>> = texts.iter().map(|t| t.cap).collect();
        Ok(has.best_case(&caps).map(|i| texts[i].text))
    }
    /// What a program says about a struct for a target. `None` when that is nothing, as for nearly all.
    pub fn outside_of(&mut self, s: Sym, has: &Need) -> Res<Option<Outside>> {
        let d = self.syms[s];
        if d.kind != Kind::Struct || d.flags & (flag::LIBRARY | flag::MADE) != 0 {
            return Ok(None);
        }
        let ast = self.ast_of(s);
        let mut out = Outside {
            name: None,
            headers: self.headers_of(s),
        };
        out.name = self.native_name(s, has)?;
        for m in ast.mods(d.decl) {
            if m.kind != ModKind::Attribute || m.name != self.attrs.prelude {
                continue;
            }
            if let [_, text] = ast.args(m.args)
                && let Some(Some(cap)) = self.target_named(&ast, m)
                && let Expr::Str(text) = ast.exprs[*text]
                && has.best_case(&[Some(cap)]).is_some()
            {
                out.headers.push((Header::Prelude, text));
            }
        }
        Ok((out != Outside::default()).then_some(out))
    }
    /// Whether what a struct or a field looks like depends on the target.
    pub fn speaks_of_targets(&self, s: Sym) -> bool {
        let d = self.syms[s];
        if d.flags & (flag::LIBRARY | flag::MADE) != 0 {
            return false;
        }
        let ast = self.ast_of(s);
        ast.mods(d.decl).iter().any(|m| match m.kind {
            ModKind::Library => true,
            ModKind::Attribute => m.name == self.attrs.prelude,
            _ => false,
        })
    }
    /// Reports what is wrong in the modifiers of a declaration that name targets.
    pub(crate) fn check_target_words(&mut self, s: Sym, ast: &Ast, d: DeclId) -> Res<()> {
        for m in ast.mods(d) {
            let names_target = match m.kind {
                ModKind::Library => [INTRINSIC, SPECIALIZED].contains(&self.names.get(m.name)),
                ModKind::Attribute => m.name == self.attrs.prelude,
                _ => false,
            };
            if names_target
                && let Some(&e) = ast.args(m.args).first()
                && let Expr::Name(name) = ast.exprs[e]
            {
                let span = ast.expr_spans[e];
                // Upstream refuses an unknown word in an attribute, but in a modifier it never looks at one.
                if m.kind == ModKind::Attribute {
                    self.capability(name, span);
                } else if self.target_named(ast, m).is_none() {
                    let what = text!(
                        "'{}' is not the name of a target, so this is for all targets",
                        self.name(name)
                    );
                    let d = Diag::new(Severity::Warning, NO_TARGET, span, what);
                    self.diags.push(
                        d.help("name a target such as 'spirv', 'hlsl', 'glsl', 'metal' or 'wgsl'"),
                    );
                }
            }
        }
        self.texts_of(s)?;
        Ok(())
    }
}

impl Fx<'_> {
    /// `__intrinsic_asm "code", more;`, which leaves the function with the value of the code.
    pub(crate) fn native_text(&mut self, args: Range<ArgId>, span: Span) -> Res<StepId> {
        let args = List::from(self.ast.args(args));
        let Some((&code, extras)) = args.split_first() else {
            return Ok(self.nothing());
        };
        let Expr::Str(code) = self.ast.exprs[code] else {
            return Ok(self.nothing());
        };
        let owner = self.scope;
        if self.w.ops.contains_key(&owner) {
            // Calls are an instruction, which does the same.
            return Ok(self.nothing());
        }
        let place = if self.in_defer {
            Some("a 'defer'")
        } else if !self.lambdas.is_empty() {
            Some("a lambda")
        } else if !self.w.can_be_text(owner)? {
            Some(
                "a function that throws, gives a place, or takes functions or any number of arguments",
            )
        } else {
            None
        };
        if let Some(place) = place {
            self.unsupported(
                span,
                text!("'__intrinsic_asm' in {place}"),
                "write it in a function of its own, and call that",
            );
            return Ok(self.nothing());
        }
        let mut nodes = List::new();
        let mut kinds = Text::new();
        for &e in extras {
            let n = self.expr(e)?;
            let names_type = match self.t.nodes[n].kind {
                NodeKind::Type(_) => true,
                NodeKind::Overload(set) => {
                    let c = self.t.cands(set)[0];
                    self.w.kind(c.sym).is_type()
                }
                _ => false,
            };
            kinds.push(if names_type { 't' } else { 'v' });
            nodes.push(if names_type {
                let t = self.as_type(n)?;
                let t = self.w.as_value_type(t);
                self.node(NodeKind::Type(t), TermId::TYPE, self.span(n))
            } else {
                self.value(e)?
            });
        }
        let name = text!("{}", self.w.name_in_program(owner));
        // Which of them are atomic numbers is known only when the types are.
        let params = self.w.passed_params(owner)?;
        let params: Text = params.iter().map(|_| 'v').collect();
        let data = Native {
            name: &name,
            params: &params,
            extras: &kinds,
            text: self.w.names.get(code),
        }
        .write();
        let data = self.w.names.add(&data).0;
        let args = self.refs(&nodes);
        let op = self.w.native_op(owner)?;
        let kind = NodeKind::Op { op, data, args };
        if self.w.kind(owner) == Kind::Ctor {
            let place = self.this_node(span)?;
            let value = self.node(kind, self.ty(place), span);
            let n = self.node(NodeKind::Assign { place, value }, TermId::VOID, span);
            return Ok(self.leave_after(n));
        }
        let result = self.result;
        let n = self.node(kind, result, span);
        if result == TermId::VOID {
            return Ok(self.leave_after(n));
        }
        Ok(self.step(Step::Return(Some(n))))
    }
    fn leave_after(&mut self, n: NodeId) -> StepId {
        let s = self.step(Step::Expr(n));
        let r = self.step(Step::Return(None));
        self.sequence(&[s, r])
    }
}
