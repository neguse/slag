//! Functions that the host can start.

use crate::check::Fx;
use crate::generic_params::is_type;
use crate::shader_types::Named;
use crate::stmt::Around;
use crate::tree::NodeKind;
use crate::world::*;
use slag_base::{Diag, List, Name, Set, Severity, Shared, Span, Text, text};
use slag_ir::{Cap, ListId, Stage, Sym, Term, TermId};
use slag_syntax::{Expr, Options, Tokens};

/// A function with its generic arguments, and the stage for which it runs.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct EntryPoint {
    pub func: TermId,
    pub stage: Stage,
    /// How the request names the type that is the shader, when the function is only what the type has for the device.
    pub shader: Option<Name>,
}

/// A type that the host puts into values of an interface.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Inside {
    pub ty: TermId,
    pub interface: TermId,
}

/// How many values of interfaces the parameters may have. The host has to give a type for each of them.
const MAX_OPEN: usize = 1 << 12;

/// The interfaces whose values are inside of the parameters, in their order.
#[derive(Default)]
struct OpenPlaces {
    all: List<TermId>,
    /// Types without any such value. Structs can contain the same ones very often.
    none: Set<TermId>,
}

impl World {
    /// Reads an expression that comes from the host and not from a source, such as `ns::main<Material>`.
    ///
    /// It is parsed as if it stood in the first file of the module. `None` when it could not be read.
    fn read_text(
        &mut self,
        m: ModuleId,
        code: &str,
    ) -> Res<Option<(Shared<slag_syntax::Ast>, slag_syntax::ExprId)>> {
        let root = self.modules[m].root;
        let options = self.units[self.syms[root].unit].options;
        self.parse_within(root, &[], |around: &mut Around, cx| {
            let source = cx.sources.add_file("", Text::from(code));
            let tokens: Tokens = slag_syntax::lex::lex(source, cx);
            let range = slag_base::Range::new(0, tokens.len() as u32);
            let options = Options {
                glsl: false,
                ..options
            };
            let (ast, e, _) = slag_syntax::parse_expression(&tokens, range, options, around, cx)?;
            Ok(Some((Shared::new(ast), e)))
        })
    }
    /// The function that computes the factors of tessellation for a hull shader.
    ///
    /// A name that means no function is reported when the attribute is checked.
    pub fn patch_function(&mut self, hull: Sym) -> Res<Option<TermId>> {
        match self.patch_function_name(hull) {
            Some((name, _)) => self.function_named(self.module_of(hull), &name),
            None => Ok(None),
        }
    }
    /// How a hull shader names that function, and where.
    pub(crate) fn patch_function_name(&self, hull: Sym) -> Option<(Text, Span)> {
        let ast = self.ast_of(hull);
        let attr = ast.attr(self.syms[hull].decl, self.attrs.patch_constant)?;
        let e = *ast.args(attr.args).first()?;
        match ast.exprs[e] {
            Expr::Str(name) => Some((self.name(name).into(), ast.expr_spans[e])),
            _ => None,
        }
    }
    /// The function of a module that the host names. `None` when there is none, or more than one.
    pub fn function_named(&mut self, m: ModuleId, code: &str) -> Res<Option<TermId>> {
        let Some((ast, e)) = self.read_text(m, code)? else {
            return Ok(None);
        };
        let root = self.modules[m].root;
        let unit = self.syms[root].unit;
        let mut fx = Fx::for_scope(self, unit, root);
        fx.ast = ast;
        fx.quiet = true;
        let n = fx.expr(e)?;
        let found: List<(Sym, slag_ir::ListId)> = match fx.t.nodes[n].kind {
            NodeKind::Func(t) => match fx.w.terms.get(t) {
                Term::Ref { sym, args } => List::from([(sym, args)]),
                _ => List::new(),
            },
            NodeKind::Overload(set) => {
                let cands = List::from(fx.t.cands(set));
                let mut out = List::new();
                for c in cands {
                    if fx.w.kind(c.sym) != Kind::Func {
                        continue;
                    }
                    let given = List::from(fx.t.args(c.given));
                    let args = match fx.args_from(c, Some(&given))? {
                        Some(Ok(args)) => args,
                        // The parameters stand for themselves then, which is reported below.
                        _ => {
                            let n = fx.w.generics_len(c.sym)?;
                            fx.w.terms.identity(n)
                        }
                    };
                    out.push((c.sym, args));
                }
                out
            }
            _ => List::new(),
        };
        let own: List<(Sym, slag_ir::ListId)> = found
            .into_iter()
            .filter(|&(s, _)| self.module_of(s) == m && self.kind(s) == Kind::Func)
            .collect();
        // A declaration without a body only announces the function.
        let chosen = match &own[..] {
            [one] => Some(*one),
            all => {
                let mut with_body = all.iter().filter(|(s, _)| self.decl(*s).body.is_some());
                match (with_body.next(), with_body.next()) {
                    (Some(&one), None) => Some(one),
                    _ => None,
                }
            }
        };
        Ok(chosen.map(|(sym, args)| self.terms.add(Term::Ref { sym, args })))
    }
    /// Hands on what is suspicious about the generic arguments in the name of an entry point.
    ///
    /// The name is looked at several times and in several ways before it is clear what it means, so nothing is said there.
    fn warn_about_name(&mut self, m: ModuleId, code: &str) -> Res<()> {
        if !code.contains('<') {
            return Ok(());
        }
        let Some((ast, e)) = self.read_text(m, code)? else {
            return Ok(());
        };
        let root = self.modules[m].root;
        let unit = self.syms[root].unit;
        let before = self.diags.len();
        let mut fx = Fx::for_scope(self, unit, root);
        fx.ast = ast;
        fx.quiet = false;
        let n = fx.expr(e)?;
        if let NodeKind::Overload(set) = fx.t.nodes[n].kind {
            for c in List::from(fx.t.cands(set)) {
                fx.warn_about_given(c)?;
            }
        }
        let found = self.diags.split_off(before);
        for d in found.iter().filter(|d| d.severity == Severity::Warning) {
            // The request is no file, so the message has to quote it.
            let what = text!("in the name '{code}' of the entry point: {}", d.message);
            let d = Diag::new(d.severity, d.code, Span::NONE, what);
            self.diags
                .push(d.help("write the generic arguments as they are meant"));
        }
        Ok(())
    }
    /// How many generic arguments a caller of a function can write.
    fn written_params(&mut self, s: Sym) -> Res<usize> {
        let g = self.generics(s)?;
        Ok(self.generics_table[g].own as usize)
    }
    /// The name of a function of the host with the first of these arguments, if it does not contain any.
    fn with_arguments(&mut self, m: ModuleId, code: &str, args: &[Text]) -> Res<Text> {
        let plain = self.function_named(m, code)?;
        let n = match plain.and_then(|t| self.head(t)) {
            Some((s, _)) => self.written_params(s)?.min(args.len()),
            None => 0,
        };
        if n == 0 || code.contains('<') {
            return Ok(Text::from(code));
        }
        Ok(text!("{code}<{}>", Text::joined(&args[..n], ", ")))
    }
    /// The function to start, when the request names an interface where a type that conforms is needed.
    fn starts_open(&mut self, m: ModuleId, code: &str, args: &[Text]) -> Res<Option<Sym>> {
        let plain = self.function_named(m, code)?;
        let Some((s, _)) = plain.and_then(|t| self.head(t)) else {
            return Ok(None);
        };
        let n = self.written_params(s)?.min(args.len());
        let g = self.generics(s)?;
        if !self.generics_table[g]
            .params
            .iter()
            .any(|p| p.kind.is_proof())
        {
            return Ok(None);
        }
        for name in &args[..n] {
            let t = self.type_named(m, name)?;
            if t.is_some_and(|t| {
                matches!(self.terms.get(t), Term::Dyn(_)) || self.interface_of(t).is_some()
            }) {
                return Ok(Some(s));
            }
        }
        Ok(None)
    }
    /// The interfaces whose values are somewhere inside of a parameter of this type.
    fn open_places(&mut self, t: TermId, out: &mut OpenPlaces) -> Res<()> {
        if out.none.contains(&t) || out.all.len() > MAX_OPEN || self.is_endless(t)? {
            return Ok(());
        }
        let before = out.all.len();
        self.open_parts(t, out)?;
        if out.all.len() == before {
            out.none.insert(t);
        }
        Ok(())
    }
    fn open_parts(&mut self, t: TermId, out: &mut OpenPlaces) -> Res<()> {
        if let Term::Dyn(interface) = self.terms.get(t) {
            out.all.push(interface);
            return Ok(());
        }
        if let Some((elem, _)) = self.as_array(t) {
            return self.open_places(elem, out);
        }
        let Some((s, args)) = self.head(t) else {
            return Ok(());
        };
        if let Some(&magic) = self.magic.get(&s) {
            let word = self.name(magic).split(' ').next().unwrap_or("");
            // Upstream does not count what is in structured buffers, and hosts number the types like it does.
            if matches!(word, "cbuffer" | "tbuffer" | "block")
                && let Some(&elem) = self.terms.list(args).first()
            {
                self.open_places(elem, out)?;
            }
            return Ok(());
        }
        if self.kind(s) != Kind::Struct {
            return Ok(());
        }
        for f in self.fields_of(s)? {
            let t = self.type_of(f)?;
            let t = self.fill(t, args)?;
            self.open_places(t, out)?;
        }
        Ok(())
    }
    /// Lets the host say one after another what the values of interfaces are.
    fn put_inside(&mut self, m: ModuleId, open: &[TermId], given: &[Text]) -> Res<List<Inside>> {
        let mut out = List::new();
        if given.is_empty() {
            return Ok(out);
        }
        if given.len() != open.len() {
            let types = match given.len() {
                1 => text!("1 type"),
                n => text!("{n} types"),
            };
            let places = match open.len() {
                0 => text!("there is no such parameter"),
                1 => text!("there is 1 such parameter"),
                n => text!("there are {n} such parameters"),
            };
            self.error(
                38025,
                Span::NONE,
                text!(
                    "the request gives {types} for parameters whose type is an interface, but {places}"
                ),
            );
            return Ok(out);
        }
        for (&interface, name) in open.iter().zip(given) {
            // The type is only known when the program runs.
            if &**name == "__Dynamic" {
                continue;
            }
            let Some(ty) = self.type_named(m, name)? else {
                self.error(
                    38005,
                    Span::NONE,
                    text!("the request gives '{name}' as the type of a parameter, but there is no such type"),
                );
                continue;
            };
            if self.find_proof(GenericsId(0), ty, interface)?.is_none() {
                let interface = self.show(interface);
                self.error(
                    38021,
                    Span::NONE,
                    text!("the request gives '{name}' as the type of a parameter, but it does not conform to '{interface}'"),
                );
                continue;
            }
            out.push(Inside { ty, interface });
        }
        Ok(out)
    }
    /// The types that the host gives for the values of interfaces in the global parameters of a module, in their order.
    pub fn parameter_types(&mut self, m: ModuleId, given: &[Text]) -> Res<List<Inside>> {
        if given.is_empty() {
            return Ok(List::new());
        }
        let mut open = OpenPlaces::default();
        let mut scopes = List::from([self.modules[m].root]);
        let mut i = 0;
        while i < scopes.len() {
            for s in List::from(self.children_of(scopes[i])) {
                self.own_global(s)?;
                match self.kind(s) {
                    Kind::Namespace => scopes.push(s),
                    Kind::Global if !self.has(s, flag::STATIC | flag::SHARED) => {
                        let t = self.type_of(s)?;
                        self.open_places(t, &mut open)?;
                    }
                    Kind::Block => {
                        for f in self.fields_of(s)? {
                            let t = self.type_of(f)?;
                            self.open_places(t, &mut open)?;
                        }
                    }
                    _ => {}
                }
            }
            i += 1;
        }
        self.put_inside(m, &open.all, given)
    }
    /// The type that the host names, seen from a module. `None` when there is none.
    pub(crate) fn type_named(&mut self, m: ModuleId, code: &str) -> Res<Option<TermId>> {
        let Some((ast, e)) = self.read_text(m, code)? else {
            return Ok(None);
        };
        let root = self.modules[m].root;
        let unit = self.syms[root].unit;
        let mut fx = Fx::for_scope(self, unit, root);
        fx.ast = ast;
        fx.quiet = true;
        let t = fx.type_expr(e)?;
        Ok((!self.terms.has_error(t)).then_some(t))
    }
    /// A type that the host may put into values of an interface, and the interface.
    pub fn find_conformance(
        &mut self,
        m: ModuleId,
        ty: &str,
        interface: &str,
    ) -> Res<Option<Inside>> {
        let mut found = [TermId::ERROR; 2];
        for (t, name) in found.iter_mut().zip([ty, interface]) {
            match self.type_named(m, name)? {
                Some(x) => *t = x,
                None => {
                    self.error(
                        72,
                        Span::NONE,
                        text!("the request says that '{ty}' conforms to '{interface}', but there is no type '{name}'"),
                    );
                    return Ok(None);
                }
            }
        }
        let [ty, interface] = found;
        if self.find_proof(GenericsId(0), ty, interface)?.is_none() {
            let (ty, interface) = (self.show(ty), self.show(interface));
            self.error(
                73,
                Span::NONE,
                text!("the request says that '{ty}' conforms to '{interface}', which it does not"),
            );
            return Ok(None);
        }
        Ok(Some(Inside { ty, interface }))
    }
    /// Whether the source says that a function is an entry point.
    pub fn is_entry(&self, s: Sym) -> bool {
        self.stage_of(s).or_else(|| self.implied_stage(s)).is_some()
    }
    /// The stage that the attributes of a function name.
    pub(crate) fn stage_of(&self, s: Sym) -> Option<Stage> {
        let ast = self.ast_of(s);
        let d = self.syms[s].decl;
        if let Some(m) = ast.attr(d, self.attrs.shader) {
            return match ast.args(m.args).first().map(|&e| ast.exprs[e]) {
                Some(Expr::Str(n)) => {
                    let need = Cap::find(self.name(n))?.need();
                    match *need.common_stages() {
                        [one] => Stage::from_name(one.public_name()),
                        _ => None,
                    }
                }
                _ => None,
            };
        }
        None
    }
    /// The stage of a function that has no `[shader]` attribute, but one that only certain entry points have.
    pub(crate) fn implied_stage(&self, s: Sym) -> Option<Stage> {
        let ast = self.ast_of(s);
        let has = |n: Name| ast.attr(self.syms[s].decl, n).is_some();
        if has(self.attrs.numthreads) {
            Some(match has(self.attrs.output_topology) {
                true => Stage::Mesh,
                false => Stage::Compute,
            })
        } else {
            has(self.attrs.patch_constant).then_some(Stage::Hull)
        }
    }
    /// The entry point that the host asks for, by name and perhaps by stage.
    pub fn find_entry(
        &mut self,
        m: ModuleId,
        code: &str,
        arguments: &[Text],
        stage: Option<Stage>,
    ) -> Res<Option<(EntryPoint, List<Inside>)>> {
        match self.shader_named(m, code, stage)? {
            Named::Shader(func, stage) => {
                self.warn_about_name(m, code)?;
                let shader = Some(self.names.add(code));
                let e = EntryPoint {
                    func,
                    stage,
                    shader,
                };
                return Ok(Some((e, List::new())));
            }
            Named::Wrong => return Ok(None),
            Named::Other => {}
        }
        if let Some(s) = self.starts_open(m, code, arguments)? {
            let at = self.syms[s].span;
            self.error(
                33180,
                at,
                text!("'{code}' needs types that are known while compiling, but the request gives it an interface"),
            );
            return Ok(None);
        }
        let written = self.with_arguments(m, code, arguments)?;
        let Some(func) = self.function_named(m, &written)? else {
            let d = self.no_entry(m, code);
            self.diags.push(d);
            return Ok(None);
        };
        let Term::Ref { sym, .. } = self.terms.get(func) else {
            return Ok(None);
        };
        let span = self.syms[sym].span;
        let marked = self.stage_of(sym);
        let stage = match (stage, marked) {
            (Some(asked), Some(marked)) => {
                if asked != marked && !self.ignores_needs {
                    self.diags.push(Diag::warning(
                        38006,
                        span,
                        text!(
                            "'{code}' is compiled for the {} stage, but its attribute says '{}'",
                            asked.name(),
                            marked.name()
                        ),
                    ));
                }
                asked
            }
            (Some(s), None) | (None, Some(s)) => s,
            (None, None) => {
                self.diags.push(
                    Diag::error(
                        38007,
                        span,
                        text!("nothing says for which stage '{code}' is"),
                    )
                    .help("write an attribute such as [shader(\"compute\")] before the function"),
                );
                return Ok(None);
            }
        };
        let shader = None;
        let e = EntryPoint {
            func,
            stage,
            shader,
        };
        self.warn_about_name(m, &written)?;
        self.check_entry(e)?;
        let args = self.head(func).map_or(ListId::EMPTY, |(_, args)| args);
        let mut open = OpenPlaces::default();
        let sig = self.sig(sym)?;
        for p in self.sig_table[sig].params.clone() {
            let t = self.fill(p.ty, args)?;
            self.open_places(t, &mut open)?;
        }
        let used = match self.head(func) {
            _ if code.contains('<') => 0,
            Some((s, _)) => self.written_params(s)?,
            None => 0,
        };
        let left = arguments.get(used..).unwrap_or(&[]);
        let inside = self.put_inside(m, &open.all, left)?;
        Ok(Some((e, inside)))
    }
    /// The entry points that the attributes of a module mark, in the order of the source.
    pub fn marked_entries(&mut self, m: ModuleId) -> Res<List<EntryPoint>> {
        let mut out = List::new();
        let mut todo = List::from([self.modules[m].root]);
        while let Some(s) = todo.pop() {
            match self.kind(s) {
                Kind::Module | Kind::Namespace | Kind::Struct => {
                    let inner = List::from(self.children_of(s));
                    todo.extend(inner.into_iter().rev());
                }
                Kind::Func if self.decl(s).body.is_some() => {
                    // Without `[shader]` a generic function may only be there to be started with arguments that the host names.
                    let is_generic = self.has(s, flag::HAS_GENERICS);
                    let implied = || self.implied_stage(s).filter(|_| !is_generic);
                    let Some(stage) = self.stage_of(s).or_else(implied) else {
                        continue;
                    };
                    let func = self.entry_ref(s)?;
                    let shader = None;
                    let e = EntryPoint {
                        func,
                        stage,
                        shader,
                    };
                    self.check_entry(e)?;
                    out.push(e);
                }
                _ => {}
            }
        }
        Ok(out)
    }
    /// Whether an entry point has all the arguments that it needs for code. The message is left out when nobody asks for code.
    pub fn is_ready(&mut self, e: EntryPoint, wants_code: bool) -> Res<bool> {
        let Term::Ref { sym, .. } = self.terms.get(e.func) else {
            return Ok(true);
        };
        if !self.terms.has_params(e.func) {
            return Ok(true);
        }
        // An attribute of a node that uses the parameter gets its own message, and no argument makes it right.
        if !wants_code || e.stage == Stage::Node && self.has_wrong_node_words(sym)? {
            return Ok(false);
        }
        let (name, span) = (self.syms[sym].name, self.syms[sym].span);
        let name = text!("{}", self.name(name));
        let g = self.generics(sym)?;
        let g = &self.generics_table[g];
        let own = g.params.iter().skip(g.outer as usize).take(g.own as usize);
        let samples = own.map(|p| if is_type(p.kind) { "int" } else { "4" });
        let samples = Text::joined(samples, ", ");
        self.diags.push(
            Diag::error(
                38014,
                span,
                text!("the generic function '{name}' cannot start without arguments"),
            )
            .help(text!(
                "name them with the entry point, as in '{name}<{samples}>'"
            )),
        );
        Ok(false)
    }
    /// Reports what an entry point may not have for any stage.
    fn check_entry(&mut self, e: EntryPoint) -> Res<()> {
        let Term::Ref { sym, args } = self.terms.get(e.func) else {
            return Ok(());
        };
        let (name, span) = (self.syms[sym].name, self.syms[sym].span);
        let name = text!("{}", self.name(name));
        if self.terms.has_params(e.func) {
            return Ok(());
        }
        let sig = self.sig(sym)?;
        let sig = self.fill_sig(sig, args)?;
        if self.takes_shader_input(sym, &sig) {
            return Ok(());
        }
        if sig.throws != TermId::VOID && !sig.throws.is_error() {
            self.error(
                38053,
                span,
                text!("'{name}' cannot throw, because nobody could catch the error"),
            );
        }
        let shown = self.show(sig.result);
        if self.holds_resources(sig.result)? {
            self.error(
                38011,
                span,
                text!("an entry point cannot return '{shown}', which holds resources"),
            );
        } else if self.storage(sig.result)?.is_unsized {
            let what =
                text!("an entry point cannot return '{shown}', because its size is not known");
            self.error(38011, span, what);
        } else if self.as_array(sig.result).is_some() {
            self.diags.push(
                Diag::error(
                    38012,
                    span,
                    text!("an entry point cannot return the array '{shown}'"),
                )
                .help("return a struct that has the array as a field"),
            );
        }
        for p in sig.params.iter() {
            if self.is_reference(sym, p) {
                let param = text!("{}", self.name(p.name));
                self.error(
                    38054,
                    p.span,
                    text!("the parameter '{param}' of an entry point cannot be a reference"),
                );
            }
        }
        self.check_varying(e, sym, &sig)?;
        self.check_primitives(e, sym, &sig.params)?;
        self.check_semantics(e, sym, &sig)?;
        self.check_node(e, sym, &sig)?;
        Ok(())
    }
}
