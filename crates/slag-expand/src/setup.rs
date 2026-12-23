//! What the attributes of an entry point say about its stage.

use crate::{Entry, Expansion, Instance};
use slag_base::{Code, Diag, Name, Severity, Span, Text, text};
use slag_ir::*;
use slag_sema::{Fx, Res, World};
use slag_syntax::{Ast, DeclId, Expr, Word};

/// The argument of an attribute that is a word in quotes.
fn word_of(w: &World, s: Sym, attr: Name) -> Option<(Text, Span)> {
    let ast = w.ast_of(s);
    let m = ast.attr(w.syms[s].decl, attr)?;
    let &e = ast.args(m.args).first()?;
    match ast.exprs[e] {
        Expr::Str(n) => Some((Text::from(w.name(n)), ast.expr_spans[e])),
        _ => None,
    }
}

const DOMAIN: Code = Code::own(400);

/// The place of the name of an attribute.
fn name_of(w: &World, s: Sym, attr: Name) -> Span {
    let ast = w.ast_of(s);
    let start = ast.attr(w.syms[s].decl, attr).map(|m| m.span.start);
    start.map_or(Span::NONE, |start| Span::at(start, w.name(attr).len()))
}

impl Expansion {
    /// The argument of an attribute that is a number. It can depend on the generic arguments and on constants of other modules.
    fn number_of(
        &mut self,
        w: &mut World,
        (s, args): (Sym, ListId),
        attr: Name,
    ) -> Res<Option<u32>> {
        let ast = w.ast_of(s);
        let m = ast.attr(w.syms[s].decl, attr);
        let Some(&e) = m.and_then(|m| ast.args(m.args).first()) else {
            return Ok(None);
        };
        let v = w.fact(|w| Fx::for_decl(w, s)?.constant(e, TermId::scalar(Scalar::I32)))?;
        let v = w.fill(v, args)?;
        if v.is_error() {
            return Ok(None);
        }
        self.at = ast.expr_spans[e];
        Ok(u32::try_from(self.number(w, Some(v))?).ok())
    }
    /// Reads the attributes. `types` are those of the parameters.
    pub(crate) fn setup(&mut self, w: &mut World, e: Entry, types: &[TypeId]) -> Res<Setup> {
        let mut out = Setup::default();
        let Term::Ref { sym, args } = w.terms.get(e.func) else {
            return Ok(out);
        };
        let a = w.attrs;
        for &t in types {
            let Type::Outlet { of, kind } = self.module.types.get(t) else {
                continue;
            };
            let len = match self.module.types.get(of) {
                Type::Array { len, .. } => len,
                _ => 0,
            };
            match kind {
                Outlet::Points => out.gives = Some(Primitive::Point),
                Outlet::Lines => out.gives = Some(Primitive::Line),
                Outlet::Triangles => out.gives = Some(Primitive::Triangle),
                Outlet::Vertices => out.vertices = len,
                Outlet::Indices => out.primitives = len,
                Outlet::Primitives => {}
            }
        }
        match e.stage {
            Stage::Geometry => {
                let ast = w.ast_of(sym);
                let params = ast.members(ast.decls[w.syms[sym].decl].params);
                out.takes = params.iter().find_map(|&p| received(&ast, p));
                out.vertices = self.number_of(w, (sym, args), a.max_vertices)?.unwrap_or(0);
                out.instances = self.number_of(w, (sym, args), a.instances)?.unwrap_or(1);
            }
            Stage::Mesh => {
                const MADE: [Primitive; 3] =
                    [Primitive::Point, Primitive::Line, Primitive::Triangle];
                if let Some((word, _)) = word_of(w, sym, a.output_topology) {
                    self.uses_target = true;
                    let is_hlsl = self.program.target.has.only_target() == Cap::find("hlsl");
                    let made = if is_hlsl { &MADE[1..] } else { &MADE[..] };
                    let at = name_of(w, sym, a.output_topology);
                    out.gives = one_of(w, 50060, &word, at, "a mesh shader", made);
                }
            }
            Stage::Hull | Stage::Domain => {
                const MADE: [Primitive; 4] = [
                    Primitive::Point,
                    Primitive::Line,
                    Primitive::TriangleCw,
                    Primitive::TriangleCcw,
                ];
                if let Some((word, _)) = word_of(w, sym, a.output_topology) {
                    let at = name_of(w, sym, a.output_topology);
                    out.gives = one_of(w, 50061, &word, at, "a hull shader", &MADE);
                }
                if let Some((word, at)) = word_of(w, sym, a.domain) {
                    out.domain = Domain::from_name(&word);
                    if out.domain.is_none() {
                        w.diags.push(
                            Diag::new(
                                Severity::Error,
                                DOMAIN,
                                at,
                                text!("'{word}' is not a domain"),
                            )
                            .help("write 'tri', 'quad' or 'isoline'"),
                        );
                    }
                }
                if let Some((word, at)) = word_of(w, sym, a.partitioning) {
                    out.partitioning = Partitioning::from_name(&word);
                    if out.partitioning.is_none() {
                        w.diags.push(
                            Diag::error(57003, at, text!("'{word}' is not a partitioning")).help(
                                "write 'integer', 'pow2', 'fractional_even' or 'fractional_odd'",
                            ),
                        );
                    }
                }
                out.vertices = self
                    .number_of(w, (sym, args), a.control_points)?
                    .unwrap_or(0);
                out.max_factor = max_factor(w, sym);
                if e.stage == Stage::Domain {
                    // The hardware always divides a patch in some way, and a missing word means this one.
                    out.partitioning = out.partitioning.or(Some(Partitioning::Integer));
                }
                if e.stage == Stage::Hull {
                    out.patch = self.patch_function(w, sym)?;
                }
            }
            _ => {}
        }
        Ok(out)
    }
    /// Copies the function that a hull shader names for what a patch has only once.
    fn patch_function(&mut self, w: &mut World, s: Sym) -> Res<Option<FuncId>> {
        let Some((name, at)) = word_of(w, s, w.attrs.patch_constant) else {
            return Ok(None);
        };
        let module = w.module_of(s);
        let Some(func) = w.function_named(module, &name)? else {
            w.diags.push(
                Diag::error(
                    31003,
                    at,
                    text!("there is no function '{name}', or more than one"),
                )
                .help("name the function that computes the factors of tessellation"),
            );
            return Ok(None);
        };
        let Some(mut f) = self.copy(w, &Instance::new(func, slag_base::List::new()), &[])? else {
            return Ok(None);
        };
        let Term::Ref { sym, args } = w.terms.get(func) else {
            return Ok(None);
        };
        self.exchanged(w, sym, args, &mut f)?;
        Ok(Some(self.module.funcs.push(f)))
    }
}

/// What the words before a parameter of a geometry shader say about the primitive that it receives.
pub(crate) fn received(ast: &Ast, p: DeclId) -> Option<Primitive> {
    let words = [
        (Word::Point, Primitive::Point),
        (Word::Line, Primitive::Line),
        (Word::LineAdj, Primitive::LineAdj),
        (Word::Triangle, Primitive::Triangle),
        (Word::TriangleAdj, Primitive::TriangleAdj),
    ];
    let found = words.into_iter().find(|&(word, _)| ast.has(p, word));
    found.map(|(_, primitive)| primitive)
}

fn max_factor(w: &World, s: Sym) -> Option<f32> {
    let ast = w.ast_of(s);
    let m = ast.attr(w.syms[s].decl, w.attrs.max_factor)?;
    match ast.exprs[*ast.args(m.args).first()?] {
        Expr::Int(n, ..) => Some(n as f32),
        Expr::Float(bits, ..) => Some(f64::from_bits(bits) as f32),
        _ => None,
    }
}

fn one_of(
    w: &mut World,
    code: u32,
    word: &str,
    at: Span,
    stage: &str,
    all: &[Primitive],
) -> Option<Primitive> {
    let found = all.iter().copied().find(|p| p.name() == word);
    if found.is_none() {
        let mut names = Text::new();
        for p in all {
            names.push_str(if names.is_empty() { "'" } else { ", '" });
            names.push_str(p.name());
            names.push('\'');
        }
        w.diags.push(
            Diag::error(
                code,
                at,
                text!("the vertices of {stage} cannot make '{word}'"),
            )
            .help(text!("write one of {names}")),
        );
    }
    found
}
