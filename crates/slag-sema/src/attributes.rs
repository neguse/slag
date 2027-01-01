//! The attributes that a program can write, how many arguments they take, and what they can stand at.
//!
//! Upstream's core library declares them one by one. Here the checker has a table, because the meaning of each is in the compiler anyway.

use crate::check::Fx;
use crate::glsl::ray_attribute;
use crate::modifiers::{written, written_number};
use crate::own_attributes::USAGE;
use crate::registers::{OVERLAP, names_overlap};
use crate::spirv_asm::nearest;
use crate::world::*;
use slag_base::{Diag, Diags, List, Severity, Span, Text, text};
use slag_ir::{Lanes, Sym, TermId};
use slag_syntax::{Ast, DeclId, DeclKind, Expr, ModKind, Modifier, Stmt, StmtId, Word, WordPlace};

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
    ("WaveSize", 1, 3, FUNCTION),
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
const LATER: &[(&str, &str)] = &[(
    "__GLSLRequireShaderInputParameter",
    "functions that take only inputs of the stage",
)];

/// Each attribute with the fewest and the most arguments and with the names of its places.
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

/// Whether the compiler knows an attribute, so that the program did not declare it itself.
pub(crate) fn is_built_in(name: &str) -> bool {
    rule(name).is_some()
}

/// The attribute that is probably meant by a name that nobody knows, among those that can stand at a place.
///
/// The result replaces the last word of the name, which is `written`.
pub(crate) fn meant_by(name: &str, written: &str, here: u16) -> Option<Text> {
    let fits = RULES
        .iter()
        .filter(|r| r.3 & here != 0 && !r.0.starts_with('_'));
    let names = fits.map(|r| r.0);
    if let Some(near) = nearest(name, names.clone()) {
        let word = near.strip_prefix("vk::").unwrap_or(near);
        return Some(match written.starts_with("vk_") {
            true => text!("vk_{word}"),
            false => word.into(),
        });
    }
    // Others write `[[binding(0)]]`.
    let bare = names.filter_map(|n| n.strip_prefix("vk::"));
    nearest(name, bare).map(|n| text!("vk::{n}"))
}

fn places_of(kind: DeclKind) -> u16 {
    ANY | match kind {
        DeclKind::Func | DeclKind::FuncExtension => FUNCTION | CALLABLE,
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

/// What upstream also takes a declaration for when it looks at attributes, although they mean nothing there.
fn mistaken_for(kind: DeclKind) -> u16 {
    match kind {
        DeclKind::AssocType => TYPE,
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

/// The declarations that upstream's compiler finds by `[KnownBuiltin("...")]`, which can also give the number that a name has in this list.
///
/// Only some of them mean something here.
const KNOWN_TO_COMPILER: &str = "GeometryStreamAppend GeometryStreamRestart GetAttributeAtVertex DispatchMesh \
saturated_cooperation saturated_cooperation_using IDifferentiable IDifferentiablePtr IForwardDifferentiable \
IBackwardDifferentiable IBwdCallable NullDifferential OperatorAddressOf WaveIsFirstLane WaveReadLaneFirst CallShader \
ReportHit RayTracingClosestHitInput RayTracingAnyHitInput RayTracingIntersectionInput RayTracingMissInput \
RayTracingCallableInput RayTracingProgramHitGroups RayTracingProgramMissShaders RayTracingProgramCallableShaders IEnumerable";

/// An attribute whose arguments are calculated, and the places that its declaration counts as.
#[derive(Clone, Copy)]
pub(crate) struct Computed {
    pub attribute: Modifier,
    pub here: u16,
}

impl World {
    /// Reports an attribute that cannot stand here, or that lacks arguments.
    ///
    /// Gives it back if its arguments have to be calculated, which [`Fx::check_computed`] does with the names around the declaration.
    pub(crate) fn check_attribute(
        &mut self,
        unit: UnitId,
        ast: &Ast,
        d: DeclId,
        m: &Modifier,
    ) -> Res<Option<Computed>> {
        let kind = ast.decls[d].kind;
        let mut here = match kind {
            // `invariant gl_Position;` is about variables.
            DeclKind::Modifiers if !ast.decls[d].bases.is_empty() => VARIABLE,
            kind => places_of(kind),
        };
        let around = ast.decls[d].parent.map(|p| ast.decls[p].kind);
        if here & VARIABLE != 0
            && matches!(
                around,
                Some(DeclKind::Struct | DeclKind::CBuffer | DeclKind::TBuffer)
            )
        {
            here |= FIELD;
        }
        let known = Text::from(self.name(m.name));
        match rule(&known) {
            Some(rule) => {
                if !self.check_known(ast, here, mistaken_for(kind), rule, m) {
                    return Ok(None);
                }
                match rule.0 {
                    name if ray_attribute(name).is_some() => {
                        let place = WordPlace::of(ast, d, self.units[unit].options.glsl);
                        if !place.allows(Word::HitAttribute) {
                            let (name, at) = self.name_of_attribute(m);
                            let what = text!("'[{name}]' has no meaning here");
                            let d = Diag::warning(31002, at, what);
                            self.diags.push(d.help(place.help(Word::HitAttribute)));
                        }
                    }
                    "patchconstantfunc" => self.check_patch_function(unit, ast, d, m)?,
                    USAGE | "KnownBuiltin" => {
                        return Ok(Some(Computed {
                            attribute: *m,
                            here,
                        }));
                    }
                    _ => {}
                }
            }
            // These connect the modules that come with the compiler with it, and no program has them.
            None if [self.attrs.magic, self.attrs.op].contains(&m.name)
                && self.modules[self.units[unit].module].image.is_some() => {}
            None => {
                return Ok(Some(Computed {
                    attribute: *m,
                    here,
                }));
            }
        }
        Ok(None)
    }
    /// Checks that `[patchconstantfunc("f")]` names one function, also when no program starts the hull shader.
    ///
    /// Like upstream, it is no error where no hull shader can be: at the shader of another stage, and in an interface.
    /// Of several such attributes only the first one counts.
    fn check_patch_function(
        &mut self,
        unit: UnitId,
        ast: &Ast,
        d: DeclId,
        m: &Modifier,
    ) -> Res<()> {
        let Some(&e) = ast.args(m.args).first() else {
            return Ok(());
        };
        let Expr::Str(text) = ast.exprs[e] else {
            return Ok(());
        };
        let name = Text::from(self.name(text));
        // An empty text cannot be read as an expression, which would say something about that instead.
        if !name.trim().is_empty()
            && self
                .function_named(self.units[unit].module, &name)?
                .is_some()
        {
            return Ok(());
        }
        let stage = ast.attr(d, self.attrs.shader);
        let stage = stage.and_then(|m| ast.args(m.args).first());
        let is_other =
            stage.is_some_and(|&e| !matches!(ast.exprs[e], Expr::Str(s) if self.name(s) == "hull"));
        let is_asked = ast.decls[d]
            .parent
            .is_some_and(|p| ast.decls[p].kind == DeclKind::Interface);
        let is_first = ast.attr(d, m.name).is_some_and(|f| f.span == m.span);
        let mut found =
            self.no_patch_function(self.units[unit].module, name.trim(), ast.expr_spans[e]);
        if is_other || is_asked || !is_first {
            found.severity = Severity::Warning;
        }
        self.diags.push(found);
        Ok(())
    }
    /// Does the same for one that the compiler knows, and says whether it is fine.
    ///
    /// At the places in `mistaken` it means nothing either, but upstream lets it through.
    fn check_known(
        &mut self,
        ast: &Ast,
        here: u16,
        mistaken: u16,
        rule: &Rule,
        m: &Modifier,
    ) -> bool {
        let &(known, least, most, at) = rule;
        // Some have several names, and the messages use the one that is written.
        let (name, place) = self.name_of_attribute(m);
        let args = List::from(ast.args(m.args));
        let is_unread = m.kind == ModKind::Unread;
        let is_short = args.len() < least as usize;
        if is_short || args.len() > most as usize {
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
            let effect = match is_unread {
                true => ", so it does nothing",
                false => "",
            };
            let what = text!("'[{name}]' takes {wanted}, but {given} given{effect}");
            let help = match known {
                "require" => "name a capability, as in '[require(spirv)]'",
                _ if most == 0 => "remove them",
                _ => "write as many as it takes",
            };
            let d = match (is_short, most) {
                (true, _) if is_unread => Diag::warning(31001, place, what),
                (true, _) => Diag::error(31001, place, what),
                (false, _) if known == USAGE => Diag::error(31120, place, what),
                (false, _) if known == "vk::spirv_instruction" => Diag::error(31001, place, what),
                (false, 0) => Diag::error(39999, place, what),
                // Upstream says nothing about the others.
                _ => Diag::warning(39999, place, what),
            };
            let is_error = d.severity == Severity::Error;
            self.diags.push(d.help(help));
            if is_error {
                return false;
            }
        }
        if here & at == 0 {
            let what = text!("'[{name}]' has no meaning here");
            let d = match mistaken & at == 0 {
                true => Diag::error(31002, place, what),
                false => Diag::warning(31002, place, what),
            };
            self.diags
                .push(d.help(text!("write it before {}, or remove it", show_places(at))));
            return false;
        }
        if is_unread {
            // Of those with enough arguments, only these are ignored.
            if !is_short && args.len() <= most as usize {
                let what = text!(
                    "the function for this derivative was not found, so '[{name}]' does nothing"
                );
                let d = Diag::warning(31148, place, what);
                self.diags.push(d.help("name a function in this attribute"));
            }
            return false;
        }
        if let Some((_, what)) = LATER.iter().find(|l| l.0 == known) {
            let what = text!("the attribute '[{name}]' ({what})");
            self.diags
                .push(Diag::unsupported(place, what, "leave the attribute out"));
            return false;
        }
        let Some(&first) = args.first() else {
            return true;
        };
        let is_text = matches!(ast.exprs[first], Expr::Str(_));
        let d = match known {
            "domain" | "outputtopology" | "partitioning" | "patchconstantfunc" if !is_text => {
                Diag::error(31005, place, text!("'[{name}]' takes one text"))
                    .help(text!("write it in quotes, as in '[{name}(\"...\")]'"))
            }
            "outputcontrolpoints" if is_text => {
                Diag::error(31004, place, text!("'[{name}]' takes one whole number"))
                    .help("write it without quotes")
            }
            "instance" | "maxvertexcount" if is_text => {
                let at = ast.expr_spans[first];
                Diag::error(30019, at, text!("'[{name}]' takes one whole number"))
                    .help("write it without quotes")
            }
            "maxtessfactor" if written(ast, first).is_none() => Diag::error(31009, place, "'[maxtessfactor]' takes one number")
                .help("write the number itself, as in '[maxtessfactor(64.0)]'"),
            "shader" | "deprecated" | "allow" | "vk::image_format" | "COM" | "DllImport"
                if !is_text =>
            {
                let at = ast.expr_tokens[first];
                Diag::error(33071, at, text!("'[{name}]' takes a text"))
                    .help("write it in quotes")
            }
            "KnownBuiltin"
                if let Expr::Str(t) = ast.exprs[first]
                    && !names_of_compiler().any(|n| n == self.name(t)) =>
            {
                let given = self.name(t);
                let at = ast.expr_spans[first];
                let what = text!("the compiler looks for no declaration called '{given}'");
                let d = Diag::error(31166, at, what);
                match nearest(given, names_of_compiler()) {
                    Some(near) => d
                        .help(text!("did you mean '{near}'?"))
                        .fix(at, text!("\"{near}\"")),
                    None => d.help("remove the attribute, which is for modules that come with a compiler"),
                }
            }
            // Without a word nobody would notice that the warning still comes.
            "allow" if let Expr::Str(t) = ast.exprs[first]
                && !names_overlap(self.name(t)) =>
            {
                let what = text!("'[allow]' has no effect on '{}'", self.name(t));
                Diag::warning(31111, ast.expr_spans[first], what)
                    .help(text!("it is only for '{}'; other warnings are turned off with '#pragma warning(disable: ...)'", OVERLAP))
            }
            "vk::spirv_instruction" if written_number(ast, first).is_none() => {
                Diag::error(31007, place, "the first argument of '[vk::spirv_instruction]' is the number of an instruction")
                    .help("write the number from the specification of SPIR-V")
            }
            "vk::spirv_instruction"
                if args.len() > 1 && !matches!(ast.exprs[args[1]], Expr::Str(_)) =>
            {
                Diag::error(31008, place, "the second argument of '[vk::spirv_instruction]' is the name of a set of instructions")
                    .help("write it in quotes, as in '\"GLSL.std.450\"'")
            }
            _ => return true,
        };
        self.diags.push(d);
        false
    }
    /// The name of an attribute as it is written, without the arguments, and the place of its last word.
    pub(crate) fn name_of_attribute(&self, m: &Modifier) -> (Text, Span) {
        let word = self.mark_span(m);
        let name = match self.sources.text(Span::new(m.span.start, word.end)) {
            // A macro has put it together.
            "" => self.name(m.name),
            written => written,
        };
        (name.into(), word)
    }
    /// Checks the numbers that attributes of a function ask for.
    ///
    /// Only entry points use them, but a mistake in one is a mistake whoever starts the function.
    /// One that depends on generic parameters is checked again when these are known.
    pub(crate) fn check_lanes(&mut self, s: Sym) -> Res<()> {
        let (ast, d) = (self.ast_of(s), self.syms[s].decl);
        let a = self.attrs;
        for name in [a.max_vertices, a.instances, a.control_points] {
            let m = ast.attr(d, name);
            if let Some(&e) = m.and_then(|m| ast.args(m.args).first())
                && !matches!(ast.exprs[e], Expr::Str(_))
            {
                let i32 = TermId::scalar(slag_ir::Scalar::I32);
                self.fact(|w| Fx::for_decl(w, s)?.constant(e, i32))?;
            }
        }
        let Some(m) = ast.attr(d, self.attrs.lane) else {
            return Ok(());
        };
        let word = self.sources.first_word(m.span);
        let numbers = self.lane_numbers(s)?;
        if let (1, Some(&e)) = (numbers.len(), ast.args(m.args).get(1)) {
            let what =
                "a number of lanes is not known while compiling, so only the first one counts";
            let d = Diag::warning(31103, ast.expr_spans[e], what);
            let d = d.help("write 4, 8, 16, 32, 64 or 128");
            self.diags
                .push(d.label(word, "this attribute asks for them"));
        }
        // A number that depends on a parameter still leaves the ones before it.
        let known = numbers.iter();
        let known = known.map_while(|&(v, at)| Some((self.terms.as_int(v)?, at)));
        let known: List<(i64, Span)> = known.collect();
        lanes(&known, word, &mut self.diags);
        Ok(())
    }
    /// The numbers in `[WaveSize(...)]`, which can depend on generic parameters.
    ///
    /// Upstream looks only at the first one. So if another one is not known, it stands alone.
    pub fn lane_numbers(&mut self, s: Sym) -> Res<List<(TermId, Span)>> {
        let ast = self.ast_of(s);
        let mut out = List::new();
        let Some(m) = ast.attr(self.syms[s].decl, self.attrs.lane) else {
            return Ok(out);
        };
        let i32 = TermId::scalar(slag_ir::Scalar::I32);
        for &e in ast.args(m.args).iter().take(3) {
            let is_first = out.is_empty();
            let v = self.fact(|w| {
                let mut fx = Fx::for_decl(w, s)?;
                match is_first {
                    true => fx.constant(e, i32).map(Some),
                    false => fx.try_constant(e, i32),
                }
            })?;
            let Some(v) = v else {
                out.truncate(1);
                break;
            };
            out.push((v, ast.expr_spans[e]));
        }
        Ok(out)
    }
}

pub(crate) fn names_of_compiler() -> impl Iterator<Item = &'static str> {
    KNOWN_TO_COMPILER.split_ascii_whitespace()
}

/// What the numbers in `[WaveSize]` say. The second one is the most lanes, and the third is the best number for the shader.
///
/// After a mistake in the first one the shader asks for nothing. Upstream reads no other, so after a mistake there it asks for exactly the first.
pub fn lanes(numbers: &[(i64, Span)], attr: Span, diags: &mut Diags) -> Lanes {
    let wrong = |n: &i64| !matches!(n, 4 | 8 | 16 | 32 | 64 | 128);
    let any = "write 4, 8, 16, 32, 64 or 128";
    let Some((&(first, at), others)) = numbers.split_first() else {
        return Lanes::Any;
    };
    if wrong(&first) {
        let d = Diag::error(31103, at, text!("a wave cannot have {first} lanes"));
        diags.push(d.help(any).label(attr, "this attribute asks for them"));
        return Lanes::Any;
    }
    let fewest = first as u32;
    let most = others.first().map_or(first, |n| n.0);
    let found = match (others.iter().find(|(n, _)| wrong(n)), others.get(1)) {
        (Some(&(n, at)), _) => Some((at, text!("a wave cannot have {n} lanes"), any)),
        _ if most < first => Some((
            others[0].1,
            text!("a wave cannot have {first} lanes at least and {most} at most"),
            "write the smaller number first",
        )),
        (None, Some(&(best, at))) if !(first..=most).contains(&best) => Some((
            at,
            text!("{best} lanes cannot be the best for a wave of {first} to {most}"),
            "choose a number in the range",
        )),
        _ => None,
    };
    if let Some((at, what, help)) = found {
        let d = Diag::warning(31103, at, text!("{what}, so only the first number counts"));
        diags.push(d.help(help).label(attr, "this attribute asks for them"));
        return Lanes::Exactly(fewest);
    }
    match first == most {
        true => Lanes::Exactly(fewest),
        false => Lanes::Within(fewest, most as u32, others.get(1).map(|n| n.0 as u32)),
    }
}

impl Fx<'_> {
    /// Checks the attributes and words before a statement.
    pub(crate) fn check_attributes(&mut self, mods: &[Modifier], body: StmtId) -> Res<()> {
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
        let is_value = matches!(self.ast.stmts[inner], Stmt::Expr(_));
        self.check_marks(mods, here, is_value, "a statement")
    }
    /// Checks what stands before something in a function that declares nothing. `here` are the attributes that it can have.
    ///
    /// Upstream overlooks all words there, but not an attribute that belongs elsewhere.
    pub(crate) fn check_marks(
        &mut self,
        mods: &[Modifier],
        here: u16,
        is_value: bool,
        what: &str,
    ) -> Res<()> {
        let ast = self.ast.clone();
        for m in mods {
            if !matches!(m.kind, ModKind::Attribute | ModKind::Unread) {
                // `no_diff f();` is a mark on the call, and has a check of its own.
                if !is_value || m.kind != ModKind::Word(Word::NoDiff) {
                    self.w.idle_word(m, what);
                }
                continue;
            }
            match rule(self.w.name(m.name)) {
                Some(rule) => {
                    self.w.check_known(&ast, here, 0, rule, m);
                }
                None => {
                    let place = self.w.name_of_attribute(m).1;
                    self.other_attribute(None, here, m, place)?;
                }
            }
        }
        Ok(())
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
