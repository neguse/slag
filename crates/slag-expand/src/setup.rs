//! What the attributes of an entry point say about its stage.

use crate::{Entry, Expansion, Instance};
use slag_base::{Code, Diag, List, Name, Severity, Span, Text, text};
use slag_ir::*;
use slag_sema::{Fx, Res, World, attributes};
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

const DOMAIN: Code = Code::own(800);
const INDICES: Code = Code::own(802);
const NO_ROOM: Code = Code::own(804);

fn has(w: &World, s: Sym, attr: Name) -> bool {
    w.ast_of(s).attr(w.syms[s].decl, attr).is_some()
}

/// The place of the name of an attribute.
fn name_of(w: &World, s: Sym, attr: Name) -> Span {
    let ast = w.ast_of(s);
    let start = ast.attr(w.syms[s].decl, attr).map(|m| m.span.start);
    start.map_or(Span::NONE, |start| Span::at(start, w.name(attr).len()))
}

impl Expansion {
    /// The argument of an attribute that is a number. It can depend on the generic arguments and on constants of other modules.
    fn number_of(&mut self, w: &mut World, f: (Sym, ListId), attr: Name) -> Res<Option<u32>> {
        self.number_at(w, f, attr, 0)
    }
    fn number_at(
        &mut self,
        w: &mut World,
        (s, args): (Sym, ListId),
        attr: Name,
        at: usize,
    ) -> Res<Option<u32>> {
        let ast = w.ast_of(s);
        let m = ast.attr(w.syms[s].decl, attr);
        let Some(&e) = m.and_then(|m| ast.args(m.args).get(at)) else {
            return Ok(None);
        };
        let v = w.fact(|w| Fx::for_decl(w, s)?.constant(e, TermId::scalar(Scalar::I32)))?;
        let v = w.fill(v, args)?;
        if v.is_error() {
            return Ok(None);
        }
        self.at = ast.expr_spans[e];
        let n = self.number(w, Some(v))?;
        if n < 0 {
            let name = w.name(attr);
            let what = text!("'[{name}]' takes a number that is not negative, but this one is {n}");
            w.diags.push(Diag::error(39999, self.at, what));
        }
        Ok(u32::try_from(n).ok())
    }
    /// Reads the attributes. `types` are those of the parameters, and `uniforms` has what the host gives instead of a stage.
    pub(crate) fn setup(
        &mut self,
        w: &mut World,
        e: Entry,
        types: &[TypeId],
        uniforms: &[Option<GlobalId>],
    ) -> Res<Setup> {
        let mut out = Setup::default();
        let Term::Ref { sym, args } = w.terms.get(e.func) else {
            return Ok(out);
        };
        let a = w.attrs;
        for (k, &t) in types.iter().enumerate() {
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
                // DXC and Vulkan want one number for both lists.
                Outlet::Indices | Outlet::Primitives => out.primitives = out.primitives.max(len),
            }
            if len == 0 && matches!(kind, Outlet::Vertices | Outlet::Indices) {
                let sig = w.sig(sym)?;
                let p = &w.sig_table[sig].params[k];
                let (name, (one, all)) = (
                    w.name(p.name),
                    match kind {
                        Outlet::Vertices => ("a vertex", "vertices"),
                        _ => ("a primitive", "primitives"),
                    },
                );
                let what =
                    text!("'{name}' has no room for {one}, so this mesh shader draws nothing");
                let d = Diag::new(Severity::Warning, NO_ROOM, p.span, what);
                w.diags.push(d.help(text!(
                    "write the number of {all} that a group makes at most between the brackets"
                )));
            }
        }
        match e.stage {
            Stage::Geometry => {
                let ast = w.ast_of(sym);
                let params = ast.members(ast.decls[w.syms[sym].decl].params);
                out.takes = params.iter().find_map(|&p| received(&ast, p));
                for (k, &p) in params.iter().enumerate() {
                    // Every array that the vertices bring has an element for each of them.
                    let is_list = matches!(self.module.types.get(types[k]), Type::Array { .. });
                    let others = out.takes.filter(|_| is_list && uniforms[k].is_none());
                    if let Some(takes) = received(&ast, p).or(others) {
                        self.check_corners(w, sym, (k, types[k]), takes)?;
                    }
                }
                out.vertices = self.number_of(w, (sym, args), a.max_vertices)?.unwrap_or(0);
                out.instances = self.number_of(w, (sym, args), a.instances)?.unwrap_or(1);
            }
            Stage::Mesh => {
                // Vulkan refuses a shader that has no room for any, and one with room that it does not use draws the same.
                out.vertices = out.vertices.max(1);
                out.primitives = out.primitives.max(1);
                const MADE: [Primitive; 3] =
                    [Primitive::Point, Primitive::Line, Primitive::Triangle];
                if let Some((word, _)) = word_of(w, sym, a.output_topology) {
                    self.uses_target = true;
                    let is_hlsl = self.program.target.has.only_target() == Cap::find("hlsl");
                    let made = if is_hlsl { &MADE[1..] } else { &MADE[..] };
                    let at = name_of(w, sym, a.output_topology);
                    out.gives = one_of(w, 50060, &word, at, "a mesh shader", made);
                }
                if let Some(gives) = out.gives {
                    self.check_indices(w, sym, types, gives)?;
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
            Stage::Fragment => {
                out.post_depth = has(w, sym, a.post_depth);
                out.full_quads = has(w, sym, a.full_quads);
                if out.post_depth && !self.is_for(&["spirv", "glsl"]) {
                    let at = name_of(w, sym, a.post_depth);
                    let d = Diag::warning(
                        50062,
                        at,
                        "'[postdepthcoverage]' has no effect on this target",
                    )
                    .here("SV_Coverage tells all covered samples there, also those that the depth test removes")
                    .help("use this attribute only for SPIR-V and GLSL");
                    w.diags.push(d);
                    out.post_depth = false;
                }
            }
            Stage::Compute => {
                // In GLSL the words stand beside the function.
                let ways = [
                    (a.slope_quads, "derivative_group_quadsNV", Fours::Quads),
                    (a.slope_rows, "derivative_group_linearNV", Fours::Rows),
                ];
                let mut ways = ways
                    .iter()
                    .filter(|x| has(w, sym, x.0) || w.stage_word(sym, x.1));
                out.fours = ways.next().map(|x| x.2);
                if ways.next().is_some() {
                    let at = w.syms[sym].span;
                    let d = Diag::error(
                        31212,
                        at,
                        "a thread group cannot be divided for derivatives in two ways",
                    )
                    .help("remove '[DerivativeGroupLinear]' or '[DerivativeGroupQuad]', or the word of GLSL for it");
                    w.diags.push(d);
                }
            }
            _ => {}
        }
        if matches!(e.stage, Stage::Compute | Stage::Node) {
            out.lanes = self.lanes(w, (sym, args))?;
        } else {
            self.check_no_lanes(w, sym, e.stage);
        }
        if self.is_for(&["spirv", "glsl"]) {
            out.quad_slopes = has(w, sym, a.quad_slopes);
            out.reconverges = has(w, sym, a.reconverges);
        }
        Ok(out)
    }
    /// A primitive needs a number for each of its vertices. The targets take any type here, and then draw something else.
    fn check_indices(
        &mut self,
        w: &mut World,
        s: Sym,
        types: &[TypeId],
        gives: Primitive,
    ) -> Res<()> {
        let table = &self.module.types;
        let found = types.iter().enumerate().find_map(|(k, &t)| {
            let Type::Outlet {
                of,
                kind: Outlet::Indices,
            } = table.get(t)
            else {
                return None;
            };
            match table.get(of) {
                Type::Array { elem, len, .. } => Some((k, len, table.get(elem).width()?)),
                _ => None,
            }
        });
        let needs = gives.vertices();
        let Some((k, len, has)) = found.filter(|f| f.2 != needs) else {
            return Ok(());
        };
        let sig = w.sig(s)?;
        let p = &w.sig_table[sig].params[k];
        let (name, primitive) = (w.name(p.name), gives.name());
        let (elem, corners) = match needs {
            1 => (text!("uint"), text!("one vertex")),
            n => (text!("uint{n}"), text!("{n} vertices")),
        };
        let d = Diag::new(
            Severity::Error,
            INDICES,
            p.span,
            text!("each {primitive} has {corners}, but '{name}' has room for {has}"),
        )
        .help(text!(
            "write 'OutputIndices<{elem}, {len}>', or change '[outputtopology(\"{primitive}\")]'"
        ));
        w.diags.push(d);
        Ok(())
    }
    /// A geometry shader gets one value for each vertex of its primitive.
    /// Most targets take any length here, and then the shader reads values that no vertex has given.
    fn check_corners(
        &mut self,
        w: &mut World,
        s: Sym,
        (k, ty): (usize, TypeId),
        takes: Primitive,
    ) -> Res<()> {
        let has = self.module.types.get(ty);
        let needs = takes.vertices();
        if matches!(has, Type::Array { len, .. } if len == needs) {
            return Ok(());
        }
        let sig = w.sig(s)?;
        let p = &w.sig_table[sig].params[k];
        let name = w.name(p.name);
        let primitive = match takes {
            Primitive::Point => "point has one vertex",
            Primitive::Line => "line has 2 vertices",
            Primitive::LineAdj => "line with its neighbours has 4 vertices",
            Primitive::TriangleAdj => "triangle with its neighbours has 6 vertices",
            _ => "triangle has 3 vertices",
        };
        let what = match has {
            Type::Array { len, .. } => text!("a {primitive}, but '{name}' has room for {len}"),
            Type::RuntimeArray { .. } => text!("a {primitive}, but '{name}' has no length"),
            _ => text!("a {primitive}, but '{name}' is no array"),
        };
        let d = Diag::new(Severity::Error, INDICES, p.span, what);
        w.diags.push(d.help(text!("write '{name}[{needs}]'")));
        Ok(())
    }
    /// How many points a patch of the type `t` has, for which `len` is written.
    /// Without any there is nothing that the shader could read, and an array that no target has.
    pub(crate) fn points(&mut self, w: &mut World, t: TermId, len: i64) -> Res<u32> {
        if let Some(len) = u32::try_from(len).ok().filter(|&len| len > 0) {
            return Ok(len);
        }
        let name = w.show(t);
        let at = self.declared_as(w, t)?;
        let what = text!("a patch has at least one point, but '{name}' has {len}");
        let d = Diag::new(Severity::Error, INDICES, at, what);
        w.diags.push(d.help("write how many points each patch has"));
        Ok(1)
    }
    /// Whether the target is one of those with these names.
    fn is_for(&mut self, names: &[&str]) -> bool {
        self.uses_target = true;
        let target = self.program.target.has.only_target();
        names.iter().any(|n| target == Cap::find(n))
    }
    /// Warns that only compute shaders can ask for a number of lanes on the target.
    ///
    /// On Vulkan the host asks for it when it makes the pipeline, whatever the stage is.
    fn check_no_lanes(&mut self, w: &mut World, s: Sym, stage: Stage) {
        let attr = w.attrs.lane;
        if !has(w, s, attr) || !self.is_for(&["metal", "hlsl", "wgsl"]) {
            return;
        }
        let what = text!(
            "'WaveSize' has no effect in {} on this target",
            stage.title()
        );
        let d = Diag::warning(56113, name_of(w, s, attr), what)
            .here("the device chooses the number of lanes, and WaveGetLaneCount() tells it")
            .help("write the shader so that it works with any number of lanes");
        w.diags.push(d);
    }
    /// How many lanes each wave has to have.
    fn lanes(&mut self, w: &mut World, f: (Sym, ListId)) -> Res<Lanes> {
        let attr = w.attrs.lane;
        if !has(w, f.0, attr) {
            return Ok(Lanes::Any);
        }
        let mut numbers = List::new();
        while let Some(n) = self.number_at(w, f, attr, numbers.len())? {
            numbers.push((i64::from(n), self.at));
        }
        let at = name_of(w, f.0, attr);
        let lanes = attributes::lanes(&numbers, at, &mut w.diags);
        if lanes == Lanes::Any {
            return Ok(lanes);
        }
        if self.is_for(&["metal"]) {
            let d = Diag::warning(56113, at, "'WaveSize' has no effect on the target 'metal'")
                .here("the device chooses the number of lanes, and WaveGetLaneCount() tells it")
                .help("write the shader so that it works with any number of lanes");
            w.diags.push(d);
            return Ok(Lanes::Any);
        }
        if !self.is_for(&["wgsl"]) {
            return Ok(lanes);
        }
        let Lanes::Exactly(n) = lanes else {
            let what = "WGSL can ask only for one number of lanes, so 'WaveSize' has no effect";
            let d = Diag::warning(56113, at, what)
                .here("the device chooses the number of lanes, and WaveGetLaneCount() tells it")
                .help("write a single number, or write the shader so that it works with any number of lanes");
            w.diags.push(d);
            return Ok(Lanes::Any);
        };
        let [across, ..] = self.threads(w, f.0, f.1)?;
        // WebGPU checks a number that the host sets when it makes the pipeline.
        if let Some(across) = across.known()
            && !across.is_multiple_of(n)
        {
            let what = text!(
                "a group with {across} threads in the direction of x cannot have waves of {n} lanes in WGSL"
            );
            let d = Diag::error(56114, at, what)
                .help("make the first number of 'numthreads' a multiple of 'WaveSize'");
            w.diags.push(d);
        }
        Ok(lanes)
    }
    /// Copies the function that a hull shader names for what a patch has only once.
    fn patch_function(&mut self, w: &mut World, s: Sym) -> Res<Option<FuncId>> {
        let Some(func) = w.patch_function(s)? else {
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
