//! The words in `layout(...)`, which GLSL has where Slang has attributes.

use crate::blocks::BlockKind;
use crate::check::Fx;
use crate::glsl::ray_space;
use crate::threads::ThreadCount;
use crate::tree::NodeKind;
use crate::world::*;
use slag_base::{Code, Diag, Name, Severity, Span, Text, text};
use slag_ir::{Format, Sym, Term, TermId};
use slag_syntax::{Ast, DeclId, DeclKind, ExprId, ModKind, Modifier, Word, WordPlace};

/// Words that take a number.
const WITH_NUMBER: [&str; 13] = [
    "binding",
    "set",
    "offset",
    "input_attachment_index",
    "location",
    "index",
    "constant_id",
    "local_size_x",
    "local_size_y",
    "local_size_z",
    "local_size_x_id",
    "local_size_y_id",
    "local_size_z_id",
];
/// Words that stand alone.
const ALONE: [&str; 9] = [
    "derivative_group_quadsNV",
    "derivative_group_linearNV",
    "early_fragment_tests",
    "push_constant",
    "shaderRecordNV",
    "shaderRecordEXT",
    "std140",
    "std430",
    "scalar",
];

/// A word that upstream accepts and ignores, although the block is in other memory by the rules of GLSL.
const WITHOUT_EFFECT: Code = Code::own(203);
/// A variable with the name of a built-in one that has nothing to do with it.
const ORDINARY: Code = Code::own(204);
/// `invariant name;` about something that no stage gives to the next one.
const NOT_GIVEN: Code = Code::own(210);

/// The direction of a word such as `local_size_x`, and whether it takes the number of a specialization constant.
fn direction(word: &str) -> Option<(usize, bool)> {
    let word = word.strip_prefix("local_size_")?;
    let (axis, is_constant) = match word.strip_suffix("_id") {
        Some(axis) => (axis, true),
        None => (word, false),
    };
    Some((
        ["x", "y", "z"].iter().position(|a| *a == axis)?,
        is_constant,
    ))
}

impl World {
    /// Reports a word of `layout(...)` that nobody would take notice of.
    pub(crate) fn check_layout(&mut self, unit: UnitId, ast: &Ast, d: DeclId, m: &Modifier) {
        let word = self.names.get(m.name);
        let at = Span::at(m.span.start, word.len());
        const PLACES: [&str; 3] = ["push_constant", "shaderRecordNV", "shaderRecordEXT"];
        if PLACES.contains(&word) && BlockKind::of(ast, d) == BlockKind::Storage {
            let what = text!(
                "'{word}' has no effect at a 'buffer' block, so the host has to bind '{}' like any other buffer",
                self.name(ast.decls[d].name)
            );
            let mut found = Diag::new(Severity::Warning, WITHOUT_EFFECT, at, what)
                .help("write 'uniform' instead of 'buffer'");
            let buffer = |m: &&Modifier| m.kind == ModKind::Word(Word::Buffer);
            if let Some(m) = ast.mods(d).iter().find(buffer) {
                found = found.fix(m.span, "uniform");
            }
            self.diags.push(found);
            return;
        }
        let is_number = WITH_NUMBER.contains(&word);
        let found = if m.args.is_empty() {
            // Some words stand behind the parentheses.
            if ray_space(word).is_some() {
                let place = WordPlace::of(ast, d, self.units[unit].options.glsl);
                if !place.allows(Word::HitAttribute) {
                    let word = Text::from(word);
                    self.misplaced_word(&word, Word::HitAttribute, at, place, true);
                }
                return;
            }
            if ALONE.contains(&word) || Format::from_name(word).is_some() {
                return;
            }
            match is_number {
                true => Diag::error(31217, at, text!("'{word}' needs a number")).help(text!(
                    "write 'layout({word} = 0)' with the number that you want"
                )),
                false => unknown(31217, at, word),
            }
        } else if !is_number {
            unknown(31216, at, word)
        } else if word == "offset" && ast.decls[d].kind == DeclKind::Var && self.is_member(ast, d) {
            let what = "'offset' of 'layout(...)' is not allowed at a member";
            let number = self.sources.text(ast.expr_spans[ast.args(m.args)[0]]);
            Diag::error(31201, at, what)
                .help(text!("write '[[vk::offset({number})]]' before the member"))
        } else {
            return;
        };
        self.diags.push(found);
    }
    /// Warns about an `in` or `out` variable that a shader declares although GLSL has a built-in one with this name.
    ///
    /// Upstream gives it a location like any other, so `out float gl_ClipDistance[1];` clips nothing.
    pub(crate) fn check_built_in_name(&mut self, ast: &Ast, d: DeclId) {
        const MEANINGS: [(&str, &str); 7] = [
            ("gl_ClipDistance", "SV_ClipDistance"),
            ("gl_CullDistance", "SV_CullDistance"),
            ("gl_SampleMask", "SV_Coverage"),
            ("gl_SampleMaskIn", "SV_Coverage"),
            ("gl_TessCoord", "SV_DomainLocation"),
            ("gl_TessLevelInner", "SV_InsideTessFactor"),
            ("gl_TessLevelOuter", "SV_TessFactor"),
        ];
        let decl = &ast.decls[d];
        let name = self.name(decl.name);
        let is_meant = ast.mods(d).iter().any(|m| m.kind == ModKind::Semantic);
        if decl.kind != DeclKind::Var
            || !name.starts_with("gl_")
            || !(ast.has(d, Word::In) || ast.has(d, Word::Out))
            || is_meant
        {
            return;
        }
        let help = match MEANINGS.iter().find(|m| m.0 == name) {
            Some((_, meaning)) => text!("write ': {meaning}' after it to get what GLSL means"),
            None => text!("remove the declaration to use the built-in one, or choose another name"),
        };
        let what = text!(
            "'{name}' is a variable like any other here, although GLSL has a built-in one with this name"
        );
        let found = Diag::new(Severity::Warning, ORDINARY, decl.name_span, what);
        self.diags.push(found.help(help));
    }
    /// Checks the names in `invariant gl_Position;`.
    pub(crate) fn check_said_later(&mut self, s: Sym, ast: &Ast, d: DeclId) -> Res<()> {
        for &e in ast.args(ast.decls[d].bases) {
            let mut fx = Fx::for_decl(self, s)?;
            let n = fx.undecided(e)?;
            let node = fx.t.nodes[n];
            let variable = match node.kind {
                NodeKind::Global(t) => self.head(t).map(|(g, _)| g),
                _ => None,
            };
            let is_given = |g| self.ast_of(g).has(self.syms[g].decl, Word::Out);
            if node.ty.is_error() || variable.is_some_and(is_given) {
                continue;
            }
            let what = "only a variable that a stage gives to the next one can be 'invariant'";
            let d = Diag::new(Severity::Error, NOT_GIVEN, ast.expr_spans[e], what);
            self.diags.push(d.help(
                "write the name of a built-in variable such as 'gl_Position', or of one with 'out'",
            ));
        }
        Ok(())
    }
    /// Whether the file of an entry point says `invariant name;`.
    pub fn is_said_invariant(&self, entry: Sym, name: Name) -> bool {
        self.invariant.contains(&(self.syms[entry].parent, name))
    }
    fn is_member(&self, ast: &Ast, d: DeclId) -> bool {
        let parent = ast.decls[d].parent.map(|p| ast.decls[p].kind);
        matches!(parent, Some(DeclKind::Block | DeclKind::Struct))
    }
    /// Finds a word in the declarations `layout(...) in;` beside a function, which say something about every entry point there.
    pub(crate) fn stage_word(&self, s: Sym, word: &str) -> bool {
        self.stage_words(s, |_, m| self.name(m.name) == word)
            .is_some()
    }
    /// The first of these words for which `take` holds, with the symbol of its declaration.
    ///
    /// They are about what comes in. Upstream takes no notice of the same words before `out;`.
    pub(crate) fn stage_words(
        &self,
        s: Sym,
        take: impl Fn(&Ast, &Modifier) -> bool,
    ) -> Option<(Sym, Modifier)> {
        for &o in self.children_of(self.syms[s].parent) {
            if self.kind(o) != Kind::Other {
                continue;
            }
            let ast = &self.units[self.syms[o].unit].ast;
            let d = self.syms[o].decl;
            if ast.decls[d].kind != DeclKind::Modifiers || !ast.has(d, Word::In) {
                continue;
            }
            let mut words = ast.mods(d).iter().filter(|m| m.kind == ModKind::Layout);
            if let Some(m) = words.find(|m| take(ast, m)) {
                return Some((o, *m));
            }
        }
        None
    }
    /// The number of threads in one direction that `layout(local_size_x = 8) in;` gives to the entry points beside it, with its place.
    pub(crate) fn local_size(
        &mut self,
        s: Sym,
        axis: usize,
    ) -> Res<Option<(ThreadCount, ExprId, Sym)>> {
        // As in upstream, a later number wins, but a 1 changes nothing.
        let mut found = None;
        let mut seen = slag_base::Set::new();
        while let Some((o, m)) = self.stage_words(s, |ast, m| {
            direction(self.name(m.name)).is_some_and(|(a, _)| a == axis)
                && !m.args.is_empty()
                && !seen.contains(&ast.args(m.args)[0])
        }) {
            let e = self.ast_of(o).args(m.args)[0];
            seen.insert(e);
            let (_, is_constant) = direction(self.name(m.name)).expect("the search asks for it");
            let mut n = self.thread_count(o, e)?;
            if let (ThreadCount::Value(v), true) = (n, is_constant)
                && let Some(id) = self.terms.as_int(v)
            {
                n = match self.constant_with(s, id as u32)? {
                    Some(t) => ThreadCount::Constant(t),
                    None => ThreadCount::Number(id as u32),
                };
            }
            let is_one = matches!(n, ThreadCount::Value(v) if self.terms.as_int(v) == Some(1));
            if found.is_none() || !is_one {
                found = Some((n, e, o));
            }
        }
        Ok(found)
    }
    /// The specialization constant with this number beside a function.
    fn constant_with(&mut self, s: Sym, number: u32) -> Res<Option<TermId>> {
        let all = slag_base::List::from(self.children_of(self.syms[s].parent));
        for g in all {
            if self.is_specialized(g) && self.constant_number(g)? == Some(number) {
                let t = Term::Ref {
                    sym: g,
                    args: slag_ir::ListId::EMPTY,
                };
                return Ok(Some(self.terms.add(t)));
            }
        }
        Ok(None)
    }
}

/// What to write for a word that only GLSL has.
const WAYS: [(&str, &str); 35] = [
    (
        "component",
        "declare one variable for all values at the location, such as a 'vec4', and use its components",
    ),
    (
        "row_major",
        "write 'column_major' before the type of the matrix, because Slang counts the rows of a matrix where GLSL counts its columns",
    ),
    (
        "column_major",
        "write 'row_major' before the type of the matrix, because Slang counts the rows of a matrix where GLSL counts its columns",
    ),
    (
        "buffer_reference",
        "remove it, and use a pointer such as 'Block *p' where GLSL has the name of the block",
    ),
    (
        "buffer_reference_align",
        "remove it, and use a pointer such as 'Block *p' where GLSL has the name of the block",
    ),
    (
        "vertices",
        "write '[outputcontrolpoints(3)]' before the entry point, with this number",
    ),
    (
        "max_vertices",
        "write '[maxvertexcount(3)]' before a geometry shader, with this number, or give a mesh shader a parameter such as 'out vertices T vertices[3]'",
    ),
    (
        "max_primitives",
        "give the entry point a parameter such as 'out indices uint3 triangles[1]', with this number",
    ),
    (
        "points",
        "say it at a parameter, as in 'point T vertices[1]' or 'inout PointStream<T> stream', or write '[outputtopology(\"point\")]' before a mesh shader",
    ),
    (
        "lines",
        "say it at a parameter, as in 'line T vertices[2]', or write '[outputtopology(\"line\")]' before a mesh shader",
    ),
    (
        "lines_adjacency",
        "say it at a parameter, as in 'lineadj T vertices[4]'",
    ),
    (
        "triangles",
        "say it at a parameter, as in 'triangle T vertices[3]', or write '[domain(\"tri\")]' before a domain shader and '[outputtopology(\"triangle\")]' before a mesh shader",
    ),
    (
        "triangles_adjacency",
        "say it at a parameter, as in 'triangleadj T vertices[6]'",
    ),
    (
        "line_strip",
        "say it at a parameter, as in 'inout LineStream<T> stream'",
    ),
    (
        "triangle_strip",
        "say it at a parameter, as in 'inout TriangleStream<T> stream'",
    ),
    (
        "invocations",
        "write '[instance(2)]' before the entry point, with this number",
    ),
    ("quads", "write '[domain(\"quad\")]' before the entry point"),
    (
        "isolines",
        "write '[domain(\"isoline\")]' before the entry point",
    ),
    (
        "equal_spacing",
        "write '[partitioning(\"integer\")]' before the hull shader",
    ),
    (
        "fractional_even_spacing",
        "write '[partitioning(\"fractional_even\")]' before the hull shader",
    ),
    (
        "fractional_odd_spacing",
        "write '[partitioning(\"fractional_odd\")]' before the hull shader",
    ),
    (
        "cw",
        "write '[outputtopology(\"triangle_cw\")]' before the hull shader",
    ),
    (
        "ccw",
        "write '[outputtopology(\"triangle_ccw\")]' before the hull shader",
    ),
    (
        "point_mode",
        "write '[outputtopology(\"point\")]' before the hull shader",
    ),
    (
        "depth_less",
        "write the depth to a result with the semantic 'SV_DepthLessEqual'",
    ),
    (
        "depth_greater",
        "write the depth to a result with the semantic 'SV_DepthGreaterEqual'",
    ),
    (
        "depth_any",
        "remove it, because it says what happens anyway",
    ),
    (
        "origin_upper_left",
        "remove it, because it says what happens anyway",
    ),
    (
        "post_depth_coverage",
        "write '[postdepthcoverage]' before the entry point",
    ),
    (
        "full_quads",
        "write '[RequireFullQuads]' before the entry point",
    ),
    (
        "quad_derivatives",
        "write '[QuadDerivatives]' before the entry point",
    ),
    (
        "pixel_interlock_ordered",
        "remove it, because 'beginInvocationInterlock()' keeps the order by itself",
    ),
    (
        "xfb_buffer",
        "remove it, and write the values to a storage buffer",
    ),
    (
        "xfb_offset",
        "remove it, and write the values to a storage buffer",
    ),
    (
        "xfb_stride",
        "remove it, and write the values to a storage buffer",
    ),
];

fn unknown(code: u32, at: Span, word: &str) -> Diag {
    let d = Diag::error(code, at, text!("'layout(...)' knows no '{word}'"));
    let way = WAYS.iter().find(|w| w.0 == word);
    d.help(way.map_or(
        "remove it, or use the attribute that Slang has for it",
        |w| w.1,
    ))
}
