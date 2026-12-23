//! The attributes that a program can write, how many arguments they take, and what they can stand at.
//!
//! Upstream's core library declares them one by one. Here the checker has a table, because the meaning of each is in the compiler anyway.

use crate::check::Fx;
use crate::convert::Site;
use crate::world::*;
use slag_base::{Diag, List, Name, Span, Text, text};
use slag_ir::{Sym, TermId};
use slag_syntax::{Ast, DeclId, DeclKind, Expr, ModKind, Modifier, Stmt, StmtId};

// What an attribute can stand at. A place can be several of these.
const FUNCTION: u16 = 1;
/// Functions, constructors and accessors.
const CALLABLE: u16 = 1 << 1;
/// Variables, fields and parameters.
const VARIABLE: u16 = 1 << 2;
const STRUCT: u16 = 1 << 3;
const ENUM: u16 = 1 << 4;
const INTERFACE: u16 = 1 << 5;
/// Everything that declares a type with members.
const TYPE: u16 = 1 << 6;
const MODULE: u16 = 1 << 7;
/// Any declaration.
const ANY: u16 = 1 << 8;
const LOOP: u16 = 1 << 9;
const IF: u16 = 1 << 10;
const SWITCH: u16 = 1 << 11;
const FIELD: u16 = 1 << 12;

/// The names of the places, as in a sentence.
const PLACES: [(u16, &str); 13] = [
    (FUNCTION, "a function"),
    (CALLABLE, "a function, a constructor or an accessor"),
    (VARIABLE, "a variable, a field or a parameter"),
    (STRUCT, "a struct"),
    (ENUM, "an enum"),
    (INTERFACE, "an interface"),
    (TYPE, "a type"),
    (MODULE, "the declaration of the module"),
    (ANY, "a declaration"),
    (LOOP, "a loop"),
    (IF, "'if'"),
    (SWITCH, "'switch'"),
    (FIELD, "a field of a struct"),
];

/// The name, the fewest and the most arguments, and the places. The names are sorted.
type Rule = (&'static str, u8, u8, u16);

const RULES: &[Rule] = &[
    ("AutoPyBindCUDA", 0, 0, FUNCTION),
    ("BackwardDerivative", 1, 1, CALLABLE),
    ("BackwardDerivativeOf", 1, 1, CALLABLE),
    ("BackwardDifferentiable", 0, 1, CALLABLE),
    ("COM", 1, 1, INTERFACE),
    ("CUDADeviceExport", 0, 0, FUNCTION),
    ("CUDAHost", 0, 0, FUNCTION),
    ("CUDAKernel", 0, 0, FUNCTION),
    ("CudaDeviceExport", 0, 0, FUNCTION),
    ("CudaHost", 0, 0, FUNCTION),
    ("CudaKernel", 0, 0, FUNCTION),
    ("DerivativeGroupLinear", 0, 0, FUNCTION),
    ("DerivativeGroupQuad", 0, 0, FUNCTION),
    ("DerivativeMember", 1, 1, ANY),
    ("DllExport", 0, 0, FUNCTION),
    ("DllImport", 1, 2, FUNCTION),
    ("ExperimentalModule", 0, 0, MODULE),
    ("Flags", 0, 0, ENUM),
    ("ForceInline", 0, 0, CALLABLE),
    ("ForceUnroll", 0, 1, LOOP),
    ("ForwardDerivative", 1, 1, CALLABLE),
    ("ForwardDerivativeOf", 1, 1, CALLABLE),
    ("ForwardDifferentiable", 0, 0, CALLABLE),
    ("HasTrivialForwardDerivative", 0, 0, ANY),
    ("KnownBuiltin", 1, 1, ANY),
    ("MaxIters", 1, 1, LOOP),
    ("MaximallyReconverges", 0, 0, FUNCTION),
    ("MaybeDifferentiable", 0, 0, ANY),
    ("NoDiffThis", 0, 0, CALLABLE),
    ("NoDiscard", 0, 0, CALLABLE),
    ("NonUniformReturn", 0, 0, CALLABLE),
    ("OverloadRank", 1, 1, CALLABLE),
    ("PreferCheckpoint", 0, 0, CALLABLE),
    ("PreferRecompute", 0, 1, CALLABLE),
    ("PrimalSubstitute", 1, 1, CALLABLE),
    ("PrimalSubstituteOf", 1, 1, CALLABLE),
    ("PyExport", 1, 1, TYPE),
    ("QuadDerivatives", 0, 0, FUNCTION),
    ("RemovedSince", 2, 2, ANY),
    ("RequireFullQuads", 0, 0, FUNCTION),
    ("RequirePrelude", 2, 2, TYPE),
    ("Shader64BitIndexing", 0, 0, FUNCTION),
    ("Specialize", 0, 0, INTERFACE),
    ("TorchEntryPoint", 0, 0, FUNCTION),
    ("TreatAsDifferentiable", 0, 0, ANY),
    ("UnscopedEnum", 0, 0, ENUM),
    ("ValueTypeOnly", 0, 0, INTERFACE),
    ("WaveSize", 1, 1, FUNCTION),
    ("__AlwaysFoldIntoUseSiteAttribute", 0, 0, ANY),
    ("__AttributeUsage", 1, 1, STRUCT),
    ("__AutoDiffBuiltin", 0, 0, ANY),
    ("__FunctionInterface", 0, 0, INTERFACE),
    ("__GLSLRequireShaderInputParameter", 1, 1, CALLABLE),
    ("__NoSideEffect", 0, 0, CALLABLE),
    ("__NonCopyableType", 0, 0, TYPE),
    ("__extern", 0, 0, ANY),
    ("__readNone", 0, 0, CALLABLE),
    ("__ref", 0, 0, CALLABLE),
    ("__requiresNVAPI", 0, 0, ANY),
    ("__unsafeForceInlineEarly", 0, 0, CALLABLE),
    ("__vulkanCallablePayload", 0, 1, VARIABLE),
    ("__vulkanHitAttributes", 0, 0, VARIABLE),
    ("__vulkanHitObjectAttributes", 0, 1, VARIABLE),
    ("__vulkanRayPayload", 0, 1, VARIABLE),
    ("allow", 1, 1, ANY),
    ("allow_uav_condition", 0, 0, LOOP),
    ("anyValueSize", 1, 1, INTERFACE),
    ("branch", 0, 0, IF | SWITCH),
    ("builtin", 0, 0, ANY),
    ("call", 0, 0, SWITCH),
    ("constref", 0, 0, CALLABLE),
    ("deprecated", 1, 1, ANY),
    ("disable_array_flattening", 0, 0, VARIABLE),
    ("domain", 1, 1, FUNCTION),
    ("earlydepthstencil", 0, 0, FUNCTION),
    ("fastopt", 0, 0, LOOP),
    ("flatten", 0, 0, IF),
    ("forcecase", 0, 0, SWITCH),
    ("instance", 1, 1, FUNCTION),
    ("loop", 0, 0, LOOP),
    ("maxtessfactor", 1, 1, FUNCTION),
    ("maxvertexcount", 1, 1, FUNCTION),
    ("mutating", 0, 0, CALLABLE),
    ("noRefInline", 0, 0, FUNCTION),
    ("noinline", 0, 0, CALLABLE),
    ("nonmutating", 0, 0, CALLABLE),
    ("numthreads", 1, 3, FUNCTION),
    ("open", 0, 0, TYPE),
    ("outputcontrolpoints", 1, 1, FUNCTION),
    ("outputtopology", 1, 1, FUNCTION),
    ("partitioning", 1, 1, FUNCTION),
    ("patchconstantfunc", 1, 1, FUNCTION),
    ("postdepthcoverage", 0, 0, FUNCTION),
    ("raypayload", 0, 0, STRUCT),
    ("require", 1, 255, ANY),
    ("sealed", 0, 0, TYPE),
    ("shader", 1, 1, FUNCTION),
    ("spv_target_env_1_3", 0, 0, FUNCTION),
    ("unroll", 0, 1, LOOP),
    ("vk::aliased_pointer", 0, 0, VARIABLE),
    ("vk::binding", 1, 2, ANY),
    ("vk::constant_id", 1, 1, VARIABLE),
    ("vk::image_format", 1, 1, VARIABLE),
    ("vk::index", 1, 1, VARIABLE),
    ("vk::input_attachment_index", 1, 1, VARIABLE),
    ("vk::invariant", 0, 0, VARIABLE),
    ("vk::location", 1, 1, VARIABLE),
    ("vk::offset", 1, 1, FIELD),
    ("vk::push_constant", 0, 0, VARIABLE),
    ("vk::restrict_pointer", 0, 0, VARIABLE),
    ("vk::shader_record", 0, 0, VARIABLE),
    ("vk::specialization_constant", 0, 0, VARIABLE),
    ("vk::spirv_instruction", 1, 2, FUNCTION),
];

/// Attributes that change what a program does and that the compiler does not follow yet, with what they belong to.
const LATER: &[(&str, &str)] = &[
    ("RequirePrelude", "text in front of the output"),
    (
        "__GLSLRequireShaderInputParameter",
        "functions that take only inputs of the stage",
    ),
    ("__vulkanCallablePayload", "ray tracing"),
    ("__vulkanHitAttributes", "ray tracing"),
    ("__vulkanHitObjectAttributes", "ray tracing"),
    ("__vulkanRayPayload", "ray tracing"),
];

/// Each attribute with the fewest and the most arguments and with the names of its places, for a test that compares them with upstream's.
pub fn attributes() -> impl Iterator<Item = (&'static str, u8, u8, List<&'static str>)> {
    RULES.iter().map(|&(name, least, most, at)| {
        let places = PLACES.iter().filter(move |p| p.0 & at != 0);
        (name, least, most, places.map(|p| p.1).collect())
    })
}

fn rule(name: &str) -> Option<&'static Rule> {
    let at = RULES.binary_search_by(|r| r.0.cmp(name)).ok()?;
    Some(&RULES[at])
}

fn places_of(kind: DeclKind) -> u16 {
    ANY | match kind {
        DeclKind::Func => FUNCTION | CALLABLE,
        DeclKind::Ctor | DeclKind::Deinit | DeclKind::Get | DeclKind::Set | DeclKind::Ref => {
            CALLABLE
        }
        DeclKind::Var
        | DeclKind::Let
        | DeclKind::Param
        | DeclKind::ValueParam
        | DeclKind::CBuffer
        | DeclKind::TBuffer
        | DeclKind::Block => VARIABLE,
        DeclKind::Struct => STRUCT | TYPE,
        DeclKind::Class => TYPE,
        DeclKind::Enum => ENUM | TYPE,
        DeclKind::Interface => INTERFACE | TYPE,
        DeclKind::ModuleName => MODULE,
        _ => 0,
    }
}

/// The places in a sentence: `a loop or 'if'`.
fn show_places(at: u16) -> Text {
    let mut out = Text::new();
    for (_, name) in PLACES.iter().filter(|p| p.0 & at != 0) {
        let gap = if out.is_empty() { "" } else { " or " };
        out.push_str(gap);
        out.push_str(name);
    }
    out
}

impl World {
    /// Reports an attribute that nobody knows, that cannot stand here, or that lacks arguments.
    pub(crate) fn check_attribute(&mut self, unit: UnitId, ast: &Ast, d: DeclId, m: &Modifier) {
        let mut here = places_of(ast.decls[d].kind);
        let around = ast.decls[d].parent.map(|p| ast.decls[p].kind);
        if here & VARIABLE != 0
            && matches!(
                around,
                Some(DeclKind::Struct | DeclKind::CBuffer | DeclKind::TBuffer)
            )
        {
            here |= FIELD;
        }
        self.check_attribute_at(unit, ast, here, Some(d), m);
    }
    fn check_attribute_at(
        &mut self,
        unit: UnitId,
        ast: &Ast,
        here: u16,
        d: Option<DeclId>,
        m: &Modifier,
    ) {
        let known = Text::from(self.name(m.name));
        let place = self.name_of_attribute(m);
        let Some(&(_, least, most, at)) = rule(&known) else {
            return self.check_own_attribute(unit, ast, d, m, &known);
        };
        // Some have several names, and the messages use the one that is written.
        let name = Text::from(self.sources.text(place));
        let args = List::from(ast.args(m.args));
        if args.len() < least as usize || args.len() > most as usize {
            let wanted = match (least, most) {
                (0, 0) => "no arguments".into(),
                (1, 1) => "one argument".into(),
                (a, b) if a == b => text!("{a} arguments"),
                (_, 255) => "at least one argument".into(),
                (a, b) => text!("{a} to {b} arguments"),
            };
            let given = match args.len() {
                0 => "none is".into(),
                1 => "one is".into(),
                n => text!("{n} are"),
            };
            let what = text!("'[{name}]' takes {wanted}, but {given} given");
            let help = match &*known {
                "require" => "name a capability, as in '[require(spirv)]'",
                _ if most == 0 => "remove them",
                _ => "write as many as it takes",
            };
            self.diags.push(Diag::error(31001, place, what).help(help));
            return;
        }
        if here & at == 0 {
            let d = Diag::error(31002, place, text!("'[{name}]' has no meaning here"));
            self.diags
                .push(d.help(text!("write it before {}, or remove it", show_places(at))));
            return;
        }
        if let Some((_, what)) = LATER.iter().find(|l| l.0 == &*known) {
            let what = text!("the attribute '[{name}]' ({what})");
            self.diags.push(Diag::unsupported(place, what));
            return;
        }
        let Some(&first) = args.first() else {
            return;
        };
        let (is_text, is_number) = match ast.exprs[first] {
            Expr::Str(_) => (true, false),
            Expr::Int(..) | Expr::Float(..) => (false, true),
            _ => (false, false),
        };
        let d = match &*known {
            "domain" | "outputtopology" | "partitioning" | "patchconstantfunc" if !is_text => {
                Diag::error(31005, place, text!("'[{name}]' takes one text"))
                    .help(text!("write it in quotes, as in '[{name}(\"...\")]'"))
            }
            "outputcontrolpoints" if is_text => {
                Diag::error(31004, place, text!("'[{name}]' takes one whole number"))
                    .help("write it without quotes")
            }
            "maxtessfactor" if is_text => Diag::error(31009, place, "'[maxtessfactor]' takes one number")
                .help("write it without quotes"),
            "shader" | "deprecated" | "allow" | "vk::image_format" | "COM" | "DllImport"
                if is_number =>
            {
                let at = ast.expr_spans[first];
                Diag::error(33071, at, text!("'[{name}]' takes a text"))
                    .help("write it in quotes")
            }
            "vk::spirv_instruction" if is_text => {
                Diag::error(31007, place, "the first argument of '[vk::spirv_instruction]' is the number of an instruction")
                    .help("write the number from the specification of SPIR-V")
            }
            "vk::spirv_instruction"
                if args.len() > 1 && !matches!(ast.exprs[args[1]], Expr::Str(_)) =>
            {
                Diag::error(31008, place, "the second argument of '[vk::spirv_instruction]' is the name of a set of instructions")
                    .help("write it in quotes, as in '\"GLSL.std.450\"'")
            }
            "__AttributeUsage" if usage(self, ast, m).is_none() => {
                Diag::error(31120, place, "'[__AttributeUsage]' names what the attribute can stand at")
                    .help("write '_AttributeTargets.Struct', '.Var', '.Function' or '.Param'")
            }
            _ => return,
        };
        self.diags.push(d);
    }
    /// Checks an attribute that the program declares itself: `[Color(1)]` is a value of the struct `ColorAttribute`.
    fn check_own_attribute(
        &mut self,
        unit: UnitId,
        ast: &Ast,
        d: Option<DeclId>,
        m: &Modifier,
        name: &str,
    ) {
        let place = self.name_of_attribute(m);
        let Some(s) = self.own_attribute(name) else {
            let d = Diag::warning(
                31000,
                place,
                text!("there is no attribute '{name}', so it is ignored"),
            );
            let help = match name.contains("::") {
                true => "remove it".into(),
                false => text!(
                    "remove it, or declare it as '[__AttributeUsage(...)] struct {name}Attribute'"
                ),
            };
            self.diags.push(d.help(help));
            return;
        };
        let usages = self.ast_of(s);
        let own = self.syms[s].decl;
        let kind = d.map(|d| ast.decls[d].kind);
        let mut targets = List::new();
        for m in usages.mods(own) {
            if m.kind == ModKind::Attribute && self.name(m.name) == "__AttributeUsage" {
                targets.extend(usage(self, &usages, m));
            }
        }
        let fits = targets.iter().any(|t| match t {
            Target::Struct => kind == Some(DeclKind::Struct),
            Target::Var => matches!(kind, Some(DeclKind::Var | DeclKind::Let)),
            Target::Function => kind == Some(DeclKind::Func),
            Target::Param => kind == Some(DeclKind::Param),
        });
        if !fits {
            let d = Diag::error(31002, place, text!("'[{name}]' has no meaning here"))
                .label(self.syms[s].span, "the attribute is declared here")
                .help("its '[__AttributeUsage]' says what it can stand at");
            self.diags.push(d);
            return;
        }
        let fields = self.children_of(s).iter().copied();
        let fields: List<Sym> = fields
            .filter(|&f| self.kind(f) == Kind::Field && !self.has(f, flag::STATIC))
            .collect();
        let args = List::from(ast.args(m.args));
        let least = fields.iter().filter(|&&f| {
            let d = self.syms[f];
            self.units[d.unit].ast.decls[d.decl].init.is_none()
        });
        if args.len() < least.count() || args.len() > fields.len() {
            let what = text!(
                "the number of arguments of '[{name}]' is {}, but its struct has {} fields",
                args.len(),
                fields.len()
            );
            let d = Diag::error(31001, place, what)
                .label(self.syms[s].span, "the attribute is declared here")
                .help("write a value for each field of the struct");
            self.diags.push(d);
            return;
        }
        let root = self.modules[self.units[unit].module].root;
        for (&e, &f) in args.iter().zip(&fields) {
            // A mistake in the type of the field is reported where it is declared.
            let Ok(ty) = self.type_of(f) else { return };
            let mut fx = Fx::for_scope(self, unit, root);
            fx.quiet = false;
            if let Ok(n) = fx.expr(e) {
                let _ = fx.convert(n, ty, Site::Implicit);
            }
        }
    }
    /// The place of the name of an attribute, with its scope and without the arguments.
    fn name_of_attribute(&self, m: &Modifier) -> Span {
        let text = self.sources.text(m.span);
        let name = text.split('(').next().unwrap_or(text).trim_end();
        Span::at(m.span.start, name.len())
    }
    /// The struct behind an attribute of the program.
    fn own_attribute(&mut self, name: &str) -> Option<Sym> {
        let full = text!("{name}Attribute");
        let full = self.names.add(&full);
        self.read_everywhere(slag_image::Table::Declared, full);
        let usage = self.names.add("__AttributeUsage");
        let mut all = self.syms.iter();
        all.find(|(_, d)| {
            d.kind == Kind::Struct
                && d.name == full
                && self.units[d.unit].ast.attr(d.decl, usage).is_some()
        })
        .map(|(s, _)| s)
    }
    /// Checks the number of lanes that a function asks for.
    ///
    /// One that depends on generic parameters is checked again when these are known.
    pub(crate) fn check_lanes(&mut self, s: Sym) -> Res<()> {
        let (ast, d) = (self.ast_of(s), self.syms[s].decl);
        let Some(m) = ast.attr(d, self.attrs.lane) else {
            return Ok(());
        };
        for &e in ast.args(m.args) {
            let mut fx = Fx::for_decl(self, s)?;
            fx.quiet = true;
            let v = fx.constant(e, TermId::scalar(slag_ir::Scalar::I32))?;
            let lanes = self.terms.as_int(v);
            if let Some(n) = lanes.filter(|n| !matches!(n, 4 | 8 | 16 | 32 | 64 | 128)) {
                self.diags.push(wrong_lanes(n, ast.expr_spans[e]));
            }
        }
        Ok(())
    }
}

/// What is wrong with the number in `[WaveSize]`.
pub fn wrong_lanes(n: i64, at: Span) -> Diag {
    Diag::error(31103, at, text!("a wave cannot have {n} lanes"))
        .help("write 4, 8, 16, 32, 64 or 128")
}

/// What an attribute of the program can stand at.
#[derive(Clone, Copy)]
enum Target {
    Struct,
    Var,
    Function,
    Param,
}

/// Reads the argument of `[__AttributeUsage]`.
fn usage(w: &World, ast: &Ast, m: &Modifier) -> Option<Target> {
    let &e = ast.args(m.args).first()?;
    let name: Name = match ast.exprs[e] {
        Expr::Member { name, .. } => name,
        Expr::Name(name) => name,
        _ => return None,
    };
    Some(match w.name(name) {
        "Struct" => Target::Struct,
        "Var" => Target::Var,
        "Function" => Target::Function,
        "Param" => Target::Param,
        _ => return None,
    })
}

impl Fx<'_> {
    /// Checks the attributes before a statement.
    pub(crate) fn check_attributes(&mut self, mods: &[Modifier], body: StmtId) {
        let mut inner = body;
        while let Stmt::Label { body, .. } | Stmt::Attributed { body, .. } = self.ast.stmts[inner] {
            inner = body;
        }
        let here = match self.ast.stmts[inner] {
            Stmt::For { .. }
            | Stmt::ForIn { .. }
            | Stmt::While { .. }
            | Stmt::DoWhile { .. }
            | Stmt::CompileTimeFor { .. } => LOOP,
            Stmt::If { .. } => IF,
            Stmt::Switch { .. } => SWITCH,
            _ => 0,
        };
        let ast = self.ast.clone();
        for m in mods.iter().filter(|m| m.kind == ModKind::Attribute) {
            self.w.check_attribute_at(self.unit, &ast, here, None, m);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_table_can_be_searched() {
        assert!(RULES.is_sorted_by(|a, b| a.0 < b.0));
        assert!(LATER.iter().all(|l| rule(l.0).is_some()));
    }
}
