//! What the attributes of an entry point say about its stage.
//!
//! What no generic argument changes is a finished answer, [`World::setup_of`].
//! A number can depend on the arguments, so [`World::attribute_number`] gives a term, and expansion puts the arguments in.

use crate::check::Fx;
use crate::world::*;
use slag_base::{Code, Diag, Name, Severity, Span, Text, text};
use slag_ir::{
    Cap, Divided, Domain, Fours, Need, Partitioning, Primitive, Scalar, Setup, Stage, Sym, TermId,
};
use slag_syntax::Expr;

const DOMAIN: Code = Code::own(800);

impl World {
    /// What the attributes of a function say about its stage on a target, as far as no generic argument changes it.
    ///
    /// The rest is missing in the answer.
    /// A word that means nothing is reported and is missing too.
    /// `gives` is what the types of the parameters say that the vertices make, and any word for it takes its place.
    pub fn setup_of(
        &mut self,
        s: Sym,
        stage: Stage,
        has: &Need,
        gives: Option<Primitive>,
    ) -> Setup {
        let a = self.attrs;
        let mut out = Setup {
            gives,
            quad_slopes: self.has_attr(s, a.quad_slopes),
            reconverges: self.has_attr(s, a.reconverges),
            ..Setup::default()
        };
        match stage {
            Stage::Mesh => {
                const MADE: [Primitive; 3] =
                    [Primitive::Point, Primitive::Line, Primitive::Triangle];
                let is_hlsl = has.only_target() == Cap::find("hlsl");
                let made = if is_hlsl { &MADE[1..] } else { &MADE[..] };
                out.gives = self.topology_of(s, 50060, "a mesh shader", made, gives);
            }
            Stage::Hull | Stage::Domain => {
                const MADE: [Primitive; 4] = [
                    Primitive::Point,
                    Primitive::Line,
                    Primitive::TriangleCw,
                    Primitive::TriangleCcw,
                ];
                out.gives = self.topology_of(s, 50061, "a hull shader", &MADE, gives);
                out.domain = self.domain_of(s);
                out.partitioning = self.partitioning_of(s);
                out.max_factor = self.max_factor_of(s);
            }
            Stage::Fragment => {
                out.post_depth = self.has_attr(s, a.post_depth);
                out.full_quads = self.has_attr(s, a.full_quads);
            }
            Stage::Compute => out.fours = self.fours_of(s),
            _ => {}
        }
        out
    }
    /// The argument of an attribute that is a word in quotes.
    fn attribute_word(&self, s: Sym, attr: Name) -> Option<(Text, Span)> {
        let ast = self.ast_of(s);
        let m = ast.attr(self.syms[s].decl, attr)?;
        let &e = ast.args(m.args).first()?;
        match ast.exprs[e] {
            Expr::Str(n) => Some((Text::from(self.name(n)), ast.expr_spans[e])),
            _ => None,
        }
    }
    /// The place of the name of an attribute.
    /// `None` when a declaration does not have it.
    pub fn attribute_place(&self, s: Sym, attr: Name) -> Option<Span> {
        let ast = self.ast_of(s);
        let m = ast.attr(self.syms[s].decl, attr)?;
        Some(Span::at(m.span.start, self.name(attr).len()))
    }
    /// An argument of an attribute that is a number, and its place.
    /// The generic arguments are not in it yet.
    pub fn attribute_number(
        &mut self,
        s: Sym,
        attr: Name,
        at: usize,
    ) -> Res<Option<(TermId, Span)>> {
        let ast = self.ast_of(s);
        let m = ast.attr(self.syms[s].decl, attr);
        let Some(&e) = m.and_then(|m| ast.args(m.args).get(at)) else {
            return Ok(None);
        };
        let v = self.fact(|w| Fx::for_decl(w, s)?.constant(e, TermId::scalar(Scalar::I32)))?;
        Ok(Some((v, ast.expr_spans[e])))
    }
    /// What the vertices of a stage make, among all that they can.
    /// Without the attribute it is `gives`.
    fn topology_of(
        &mut self,
        s: Sym,
        code: u32,
        stage: &str,
        all: &[Primitive],
        gives: Option<Primitive>,
    ) -> Option<Primitive> {
        let attr = self.attrs.output_topology;
        let Some((word, _)) = self.attribute_word(s, attr) else {
            return gives;
        };
        let found = all.iter().copied().find(|p| p.name() == &*word);
        if found.is_none() {
            let mut names = Text::new();
            for p in all {
                names.push_str(if names.is_empty() { "'" } else { ", '" });
                names.push_str(p.name());
                names.push('\'');
            }
            let at = self.attribute_place(s, attr).unwrap_or(Span::NONE);
            let what = text!("the vertices of {stage} cannot make '{word}'");
            self.diags
                .push(Diag::error(code, at, what).help(text!("write one of {names}")));
        }
        found
    }
    fn domain_of(&mut self, s: Sym) -> Option<Domain> {
        let (word, at) = self.attribute_word(s, self.attrs.domain)?;
        let found = Domain::from_name(&word);
        if found.is_none() {
            let what = text!("'{word}' is not a domain");
            let d = Diag::new(Severity::Error, DOMAIN, at, what);
            self.diags.push(d.help("write 'tri', 'quad' or 'isoline'"));
        }
        found
    }
    fn partitioning_of(&mut self, s: Sym) -> Option<Partitioning> {
        let (word, at) = self.attribute_word(s, self.attrs.partitioning)?;
        let found = Partitioning::from_name(&word);
        if found.is_none() {
            let d = Diag::error(57003, at, text!("'{word}' is not a partitioning"));
            self.diags
                .push(d.help("write 'integer', 'pow2', 'fractional_even' or 'fractional_odd'"));
        }
        found
    }
    fn max_factor_of(&self, s: Sym) -> Option<f32> {
        let ast = self.ast_of(s);
        let m = ast.attr(self.syms[s].decl, self.attrs.max_factor)?;
        match ast.exprs[*ast.args(m.args).first()?] {
            Expr::Int(n, ..) => Some(n as f32),
            Expr::Float(bits, ..) => Some(f64::from_bits(bits) as f32),
            _ => None,
        }
    }
    /// How a compute shader divides the threads of a group for derivatives.
    fn fours_of(&mut self, s: Sym) -> Divided {
        let a = self.attrs;
        // In GLSL the words stand beside the function.
        let ways = [
            (a.slope_quads, "derivative_group_quadsNV", Fours::Quads),
            (a.slope_rows, "derivative_group_linearNV", Fours::Rows),
        ];
        let mut ways = ways
            .iter()
            .filter(|x| self.has_attr(s, x.0) || self.stage_word(s, x.1));
        let found = ways.next().map_or(Divided::Unsaid, |x| Divided::Into(x.2));
        if ways.next().is_some() {
            let d = Diag::error(
                31212,
                self.syms[s].span,
                "a thread group cannot be divided for derivatives in two ways",
            )
            .help("remove '[DerivativeGroupLinear]' or '[DerivativeGroupQuad]', or the word of GLSL for it");
            self.diags.push(d);
        }
        found
    }
    /// Whether the depth test runs before a fragment shader.
    pub fn is_tested_early(&self, s: Sym) -> bool {
        self.has_attr(s, self.attrs.early_depth) || self.stage_word(s, "early_fragment_tests")
    }
}
