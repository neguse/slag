//! Compares what an entry point exchanges with the hardware with what the library says about it.
//!
//! The library has a `semantic` for each value of the hardware, with the stages that read it, those that give it, and the types that fit.

use crate::check::Fx;
use crate::entry::EntryPoint;
use crate::library::semantic_key;
use crate::world::*;
use slag_base::{Diag, List, Name, Span, Text, text};
use slag_ir::{Cap, Pass, Stage, Sym, System, Term, TermId};
use slag_syntax::{Ast, DeclId, DeclKind, Expr, ModKind};

/// A signature with more values than this has too many for every target.
const MOST: usize = 1000;

/// Something that a stage reads or gives: a parameter, a result, or a field of one.
#[derive(Clone, Copy)]
struct Value {
    /// The declaration in whose file the words stand.
    of: Sym,
    decl: DeclId,
    /// Where messages point.
    at: Span,
    ty: TermId,
    output: bool,
    /// The place of a mesh shader for vertices or for their numbers.
    for_vertices: bool,
    in_array: bool,
    /// Whether the function that runs once for a patch gives it.
    of_patch: bool,
}

enum Step {
    Open(Value),
    /// The fields of the value have been looked at.
    Close(Value),
}

/// A depth that a fragment shader gives.
type Depth = (Name, Span);

/// What the values of an entry point are together.
#[derive(Default)]
struct Found {
    depths: List<Depth>,
    gives_something: bool,
    gives_position: bool,
}

impl World {
    pub(crate) fn check_semantics(&mut self, e: EntryPoint, sym: Sym, sig: &Sig) -> Res<()> {
        let mut found = Found::default();
        for p in sig.params.iter() {
            let Some(decl) = p.decl else { continue };
            let word = self.magic_of(p.ty);
            let content = word
                .starts_with("outlet ")
                .then(|| self.first_type(p.ty))
                .flatten();
            if content.is_some() && !matches!(e.stage, Stage::Geometry | Stage::Mesh) {
                // The parameter itself cannot be in this stage.
                continue;
            }
            let ways: &[bool] = match p.pass {
                _ if content.is_some() => &[true],
                Pass::Out => &[true],
                Pass::InOut | Pass::Ref => &[false, true],
                _ => &[false],
            };
            for &output in ways {
                found.gives_something |= output;
                let value = Value {
                    of: sym,
                    decl,
                    at: p.span,
                    ty: content.unwrap_or(p.ty),
                    output,
                    for_vertices: matches!(&*word, "outlet vertices" | "outlet indices"),
                    in_array: false,
                    of_patch: false,
                };
                self.check_exchanged(e.stage, value, &mut found)?;
            }
        }
        self.check_exchanged(e.stage, self.result_of(sym, sig), &mut found)?;
        if e.stage == Stage::Hull {
            self.check_patch(sym, &mut found)?;
        }
        if let [(first, _), (second, at), ..] = found.depths[..]
            && e.stage == Stage::Fragment
        {
            let (first, second) = (self.name(first), self.name(second));
            self.diags.push(
                Diag::error(
                    30705,
                    at,
                    text!(
                        "a fragment shader gives one depth, but '{second}' comes after '{first}'"
                    ),
                )
                .help("keep the one that says most about the depth"),
            );
        }
        found.gives_something |= sig.result != TermId::VOID;
        // GLSL gives the position through a variable, and such a shader seems to give nothing.
        if e.stage == Stage::Vertex && found.gives_something && !found.gives_position {
            let name = text!("{}", self.sym_name(sym));
            let what = text!("the vertex shader '{name}' gives no 'SV_Position'");
            self.diags.push(
                Diag::warning(38052, self.syms[sym].span, what)
                    .help("give the position with this semantic, unless a stage between this one and the rasterizer does so"),
            );
        }
        Ok(())
    }
    fn result_of(&self, func: Sym, sig: &Sig) -> Value {
        Value {
            of: func,
            decl: self.syms[func].decl,
            at: self.syms[func].span,
            ty: sig.result,
            output: true,
            for_vertices: false,
            in_array: false,
            of_patch: false,
        }
    }
    /// Checks what the function gives that runs once for each patch of a hull shader.
    fn check_patch(&mut self, hull: Sym, found: &mut Found) -> Res<()> {
        let Some(func) = self.patch_function(hull)? else {
            return Ok(());
        };
        let Term::Ref { sym, args } = self.terms.get(func) else {
            return Ok(());
        };
        let sig = self.sig(sym)?;
        let sig = self.fill_sig(sig, args)?;
        let result = Value {
            of_patch: true,
            ..self.result_of(sym, &sig)
        };
        self.check_exchanged(Stage::Hull, result, found)?;
        // It can also give its values through parameters.
        for p in sig.params.iter() {
            let is_given = matches!(p.pass, Pass::Out | Pass::InOut | Pass::Ref);
            let Some(decl) = p.decl.filter(|_| is_given) else {
                continue;
            };
            let value = Value {
                decl,
                at: p.span,
                ty: p.ty,
                ..result
            };
            self.check_exchanged(Stage::Hull, value, found)?;
        }
        Ok(())
    }
    fn check_exchanged(&mut self, stage: Stage, v: Value, found: &mut Found) -> Res<()> {
        let mut todo = List::from([Step::Open(v)]);
        let mut count = 0;
        while let Some(step) = todo.pop() {
            let mut v = match step {
                Step::Close(v) => {
                    self.check_one(stage, v, found)?;
                    continue;
                }
                Step::Open(v) => v,
            };
            count += 1;
            if count > MOST {
                // Another check reports so many values.
                return Ok(());
            }
            v.ty = self.without_condition(v.ty);
            todo.push(Step::Close(v));
            let (mut ty, mut in_array) = (v.ty, v.in_array);
            while let Some((elem, _)) = self.as_array(ty) {
                (ty, in_array) = (self.without_condition(elem), true);
            }
            let Some((sym, args)) = self.head(ty) else {
                continue;
            };
            if self.kind(sym) != Kind::Struct || self.magic.contains_key(&sym) {
                continue;
            }
            for f in self.written_fields(sym).into_iter().rev() {
                let ty = self.type_of(f)?;
                todo.push(Step::Open(Value {
                    of: f,
                    decl: self.syms[f].decl,
                    at: self.syms[f].span,
                    ty: self.fill(ty, args)?,
                    in_array,
                    ..v
                }));
            }
        }
        Ok(())
    }
    fn check_one(&mut self, stage: Stage, v: Value, found: &mut Found) -> Res<()> {
        let is_drawing = matches!(
            stage,
            Stage::Vertex
                | Stage::Hull
                | Stage::Domain
                | Stage::Geometry
                | Stage::Mesh
                | Stage::Fragment
        );
        // An array of them has several, and an optional one is there or not.
        let mut inner = v.ty;
        while let Some(t) = self
            .as_array(inner)
            .map(|(t, _)| t)
            .or_else(|| self.optional_content(inner))
        {
            inner = self.without_condition(t);
        }
        if is_drawing && let Term::Dyn(i) = self.terms.get(inner) {
            let (name, i) = (text!("{}", self.sym_name(v.of)), self.show(i));
            let what = text!(
                "'{name}' cannot be passed between stages, because the interface '{i}' does not say which numbers it has"
            );
            let help =
                "use a type that conforms to it, or pass its fields and make the value again";
            self.diags.push(Diag::error(39028, v.at, what).help(help));
            return Ok(());
        }
        let ast = self.ast_of(v.of);
        let mut mods = ast.mods(v.decl).iter();
        let Some(m) = mods.find(|m| m.kind == ModKind::Semantic) else {
            return Ok(());
        };
        let system = System::from_semantic(self.name(m.name));
        // No target can pass factors in another form, so this holds whatever the library says about the semantic.
        // The patch has them where the function for it gives them, and where the domain shader takes them.
        let has_factors = v.of_patch || stage == Stage::Domain && !v.output;
        let is_factor = matches!(system, Some(System::TessFactor | System::InsideTessFactor));
        if has_factors && is_factor && !self.is_list_of_numbers(v.ty) {
            let name = Text::from(self.name(m.name));
            let is = self.show(v.ty);
            self.diags.push(
                Diag::error(
                    30701,
                    v.at,
                    text!("'{name}' has the type 'float' or 'float[]', and not '{is}'"),
                )
                .help("write an array of 'float' with one number for each part of the patch"),
            );
            return Ok(());
        }
        if v.of_patch {
            // Upstream checks nothing here.
            return Ok(());
        }
        let is_depth = matches!(
            system,
            Some(System::Depth | System::DepthGreaterEqual | System::DepthLessEqual)
        );
        if v.output && is_depth {
            found.depths.push((m.name, m.span));
        }
        found.gives_position |= v.output && system == Some(System::Position);
        let of_primitive = matches!(
            system,
            Some(
                System::CullPrimitive
                    | System::PrimitiveId
                    | System::RenderTargetArrayIndex
                    | System::ViewportArrayIndex
                    | System::ShadingRate
            )
        );
        let name = Text::from(self.name(m.name));
        if stage == Stage::Mesh && v.for_vertices && of_primitive {
            self.diags.push(
                Diag::error(
                    30703,
                    v.at,
                    text!("each primitive of a mesh has one '{name}', so it cannot stand among the vertices"),
                )
                .help("move it into the struct of an 'out primitives' parameter"),
            );
        }
        // The elements of an array can belong to several vertices, and other rules hold for them.
        if v.in_array || self.ignores_needs || !is_of_hardware(&name) {
            return Ok(());
        }
        let Some((unit, d)) = self.semantic(m.name) else {
            self.diags.push(
                Diag::error(49999, v.at, text!("the hardware has no value '{name}'"))
                    .help("write a name such as 'SV_Position', or one without 'SV_' for a value of the program"),
            );
            return Ok(());
        };
        self.check_use(stage, v, &name, unit, d)
    }
    /// Compares one value with what the library says about the semantic.
    fn check_use(
        &mut self,
        stage: Stage,
        v: Value,
        name: &str,
        unit: UnitId,
        d: DeclId,
    ) -> Res<()> {
        let ast = self.units[unit].ast.clone();
        let accessors = ast.members(ast.decls[d].members);
        if accessors.is_empty() {
            return Ok(());
        }
        let way = match v.output {
            true => DeclKind::Set,
            false => DeclKind::Get,
        };
        let is = self.plain_type(v.ty);
        let mut wanted = List::new();
        for &a in accessors {
            let decl = &ast.decls[a];
            let mut words = required_words(self, &ast, a).into_iter();
            let fits = |w: Name| Stage::from_name(self.name(w)) == Some(stage);
            let Some(ty) = decl.ty.filter(|_| decl.kind == way && words.any(fits)) else {
                continue;
            };
            let scope = self.modules[self.units[unit].module].root;
            let ty = Fx::for_scope(self, unit, scope).value_type(ty)?;
            if self.fits_semantic(is, ty) {
                return Ok(());
            }
            wanted.push(ty);
        }
        let stage = stage.name();
        let Some(&first) = wanted.first() else {
            let verb = match v.output {
                true => "give",
                false => "read",
            };
            self.diags.push(
                Diag::error(
                    30702,
                    v.at,
                    text!("a shader of the '{stage}' stage cannot {verb} '{name}'"),
                )
                .help("a value that only the program uses needs a name without 'SV_'"),
            );
            return Ok(());
        };
        let mut all = Text::new();
        for (i, &t) in wanted.iter().enumerate() {
            all.push_str(match i {
                0 => "",
                i if i + 1 == wanted.len() => " or ",
                _ => ", ",
            });
            all.push_str(&text!("'{}'", self.show(t)));
        }
        // The type with as many numbers needs the fewest other changes.
        let size = |t: TermId| self.as_vector(t).map(|v| v.1);
        let mut same_size = wanted.iter().filter(|&&t| size(t) == size(is));
        let first = self.show(*same_size.next().unwrap_or(&first));
        let is = self.show(v.ty);
        let code = match name.eq_ignore_ascii_case("SV_DispatchThreadID") {
            true => 38024,
            false => 30701,
        };
        self.diags.push(
            Diag::error(
                code,
                v.at,
                text!("'{name}' has the type {all}, and not '{is}'"),
            )
            .help(text!("write '{first}' and convert the value")),
        );
        Ok(())
    }
    /// Whether a type is a number, a vector, or an array of numbers.
    fn is_list_of_numbers(&self, t: TermId) -> bool {
        if let Some((elem, _)) = self.as_vector(t) {
            return elem.as_scalar().is_some();
        }
        let mut t = t;
        while let Some((elem, _)) = self.as_array(t) {
            t = self.without_condition(elem);
        }
        let one = match self.as_vector(t) {
            Some((elem, n)) if self.terms.as_int(n) == Some(1) => elem,
            _ => t,
        };
        one.as_scalar().is_some() || one.is_error()
    }
    /// Whether a value of the hardware can have a type of the program: numbers of the same kind, and as many of them.
    fn fits_semantic(&self, is: TermId, wanted: TermId) -> bool {
        if let Some((elem, _)) = self.as_array(wanted) {
            return match self.as_array(is) {
                Some((is, _)) => self.fits_semantic(self.without_condition(is), elem),
                None => false,
            };
        }
        let parts = |t: TermId| match self.as_vector(t) {
            Some((elem, n)) => Some((elem.as_scalar()?, self.terms.as_int(n)?)),
            None => Some((t.as_scalar()?, 1)),
        };
        let kind = |s: slag_ir::Scalar| (s.is_float(), s == slag_ir::Scalar::Bool);
        match (parts(is), parts(wanted)) {
            (Some((a, n)), Some((b, m))) => n == m && kind(a) == kind(b),
            // Something is wrong with the type, and that has been reported.
            _ => is.is_error(),
        }
    }
    /// The type that a `Conditional` has when it is there.
    pub(crate) fn without_condition(&self, t: TermId) -> TermId {
        match &*self.magic_of(t) {
            "conditional" => self.first_type(t).unwrap_or(t),
            _ => t,
        }
    }
    pub(crate) fn first_type(&self, t: TermId) -> Option<TermId> {
        match self.terms.get(t) {
            Term::Ref { args, .. } => self.terms.list(args).first().copied(),
            _ => None,
        }
    }
    /// What a value of the hardware needs besides the stage.
    pub(crate) fn needs_of_semantic(&mut self, name: Name) -> List<Cap> {
        let mut out = List::new();
        if !is_of_hardware(self.name(name)) {
            return out;
        }
        let Some((unit, d)) = self.semantic(name) else {
            return out;
        };
        let ast = self.units[unit].ast.clone();
        for &a in ast.members(ast.decls[d].members) {
            for w in required_words(self, &ast, a) {
                let w = self.name(w);
                if Stage::from_name(w).is_none() && w != NODE {
                    out.extend(Cap::find(w));
                }
            }
        }
        out
    }
}

/// The stage of work graphs, which is none of [`Stage`].
const NODE: &str = "node";

fn is_of_hardware(semantic: &str) -> bool {
    semantic_key(semantic).starts_with("sv_")
}

/// The names in the `[require(...)]` before an accessor of a semantic.
fn required_words(w: &World, ast: &Ast, d: DeclId) -> List<Name> {
    let mods = ast.mods(d).iter();
    let requires = mods.filter(|m| m.kind == ModKind::Attribute && m.name == w.attrs.require);
    let args = requires.flat_map(|m| ast.args(m.args));
    args.filter_map(|&e| match ast.exprs[e] {
        Expr::Name(n) => Some(n),
        _ => None,
    })
    .collect()
}
