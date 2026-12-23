//! Functions that the host can start.

use crate::check::Fx;
use crate::stmt::Around;
use crate::tree::NodeKind;
use crate::world::*;
use slag_base::{Diag, List, Name, Shared, Span, Text, text};
use slag_ir::{Cap, Pass, Stage, Sym, Term, TermId};
use slag_syntax::{Expr, Operand, Options, Tokens};

/// A function with its generic arguments, and the stage for which it runs.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct EntryPoint {
    pub func: TermId,
    pub stage: Stage,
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
            let (ast, e, _) = slag_syntax::parse_operand(
                &tokens,
                range,
                Operand::Expression,
                options,
                around,
                cx,
            )?;
            Ok(Some((Shared::new(ast), e)))
        })
    }
    /// The function of a module that the host names. `None` when there is none, or more than one.
    fn function_named(&mut self, m: ModuleId, code: &str) -> Res<Option<TermId>> {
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
    fn implied_stage(&self, s: Sym) -> Option<Stage> {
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
        stage: Option<Stage>,
    ) -> Res<Option<EntryPoint>> {
        let Some(func) = self.function_named(m, code)? else {
            let d = Diag::error(
                38000,
                Span::NONE,
                text!("there is no function '{code}' to start"),
            );
            self.diags
                .push(d.help("the name of an entry point is that of a function in the module"));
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
        let e = EntryPoint { func, stage };
        self.check_entry(e)?;
        Ok(Some(e))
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
                    let Some(stage) = self.stage_of(s).or_else(|| self.implied_stage(s)) else {
                        continue;
                    };
                    let func = self.entry_ref(s)?;
                    let e = EntryPoint { func, stage };
                    self.check_entry(e)?;
                    out.push(e);
                }
                _ => {}
            }
        }
        Ok(out)
    }
    /// Reports what an entry point may not have for any stage.
    fn check_entry(&mut self, e: EntryPoint) -> Res<()> {
        let Term::Ref { sym, args } = self.terms.get(e.func) else {
            return Ok(());
        };
        let (name, span) = (self.syms[sym].name, self.syms[sym].span);
        let name = text!("{}", self.name(name));
        if self.terms.has_params(e.func) {
            self.diags.push(
                Diag::error(
                    38014,
                    span,
                    text!("the generic function '{name}' cannot start without arguments"),
                )
                .help(text!("name them with the entry point, as in '{name}<int>'")),
            );
            return Ok(());
        }
        let sig = self.sig(sym)?;
        let sig = self.fill_sig(sig, args)?;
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
            if matches!(p.pass, Pass::Ref | Pass::ConstRef) {
                let param = text!("{}", self.name(p.name));
                self.error(
                    38054,
                    p.span,
                    text!("the parameter '{param}' of an entry point cannot be a reference"),
                );
            }
        }
        Ok(())
    }
    /// Whether a value of this type contains a texture, buffer, sampler or something else without a size in bytes.
    pub fn holds_resources(&mut self, t: TermId) -> Res<bool> {
        if let Some((elem, _)) = self.as_array(t) {
            return self.holds_resources(elem);
        }
        let Some((s, args)) = self.head(t) else {
            return Ok(false);
        };
        if let Some(&magic) = self.magic.get(&s) {
            let word = self.name(magic).split(' ').next().unwrap_or("");
            return Ok(matches!(
                word,
                "cbuffer"
                    | "tbuffer"
                    | "block"
                    | "structured"
                    | "bytes"
                    | "sampler"
                    | "texture"
                    | "accel"
                    | "ray_query"
            ));
        }
        if self.kind(s) != Kind::Struct {
            return Ok(false);
        }
        for f in self.fields_of(s) {
            let t = self.type_of(f)?;
            let t = self.fill(t, args)?;
            if self.holds_resources(t)? {
                return Ok(true);
            }
        }
        Ok(false)
    }
}
