//! Shaders of ray tracing that are types, as the module `slang.raytracing.portable` of the library has them.
//!
//! A struct that conforms to one of its interfaces is a shader, and gets everything that it can ask from the device in one parameter.
//! That parameter has no data, so nothing but the device can make one, and no variable can keep it.

use crate::attributes::names_of_compiler;
use crate::check::Fx;
use crate::world::*;
use slag_base::{Diag, List, Span, text};
use slag_ir::{Scalar, Stage, Sym, Term, TermId};
use slag_syntax::{Ast, DeclId, DeclKind, Expr, ModKind, Modifier};

/// What a declaration is for these shaders. A mark before it says so.
///
/// Every module may write these marks, because upstream's module with these shaders is one like others.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum Role {
    /// An interface whose conforming structs are shaders.
    Shader(Stage),
    /// What such a shader gets from the device.
    Input(Stage),
    /// The associated type that lists all shaders of a kind.
    List(&'static str),
    /// A table of shaders of the host.
    Table,
}

/// What `__magic_type(...)` says.
const MAGIC: &[(&str, Role)] = &[
    ("ClosestHitShaderType", Role::Shader(Stage::ClosestHit)),
    ("AnyHitShaderType", Role::Shader(Stage::AnyHit)),
    ("IntersectionShaderType", Role::Shader(Stage::Intersection)),
    ("MissShaderType", Role::Shader(Stage::Miss)),
    ("CallableShaderType", Role::Shader(Stage::Callable)),
    ("TraceProgramDescriptorType", Role::Table),
];

/// What `[KnownBuiltin("...")]` says.
const KNOWN: &[(&str, Role)] = &[
    ("RayTracingClosestHitInput", Role::Input(Stage::ClosestHit)),
    ("RayTracingAnyHitInput", Role::Input(Stage::AnyHit)),
    (
        "RayTracingIntersectionInput",
        Role::Input(Stage::Intersection),
    ),
    ("RayTracingMissInput", Role::Input(Stage::Miss)),
    ("RayTracingCallableInput", Role::Input(Stage::Callable)),
    ("RayTracingProgramHitGroups", Role::List("hit group")),
    ("RayTracingProgramMissShaders", Role::List("miss shader")),
    (
        "RayTracingProgramCallableShaders",
        Role::List("callable shader"),
    ),
];

/// The types that `__intrinsic_type(...)` names there, and what the library calls the same type. Without a name the role says all.
const TYPES: &[(&str, &str)] = &[
    ("RaytracingAccelerationStructure", "accel"),
    ("TraceProgramDescriptor", ""),
];

/// A shader that the host names by its type.
pub(crate) enum Named {
    /// The function that the device calls, and the stage.
    Shader(TermId, Stage),
    /// The type is no such shader, which has been reported.
    Wrong,
    /// The name does not mean a type.
    Other,
}

impl Fx<'_> {
    /// Checks the number in `[KnownBuiltin(number)]` when it is not written as one.
    ///
    /// What a declaration is for is read before anything can be computed, so a number that means something here would have no effect.
    pub(crate) fn check_computed_role(&mut self, m: &Modifier) -> Res<()> {
        let ast = self.ast.clone();
        let &[e] = ast.args(m.args) else {
            return Ok(());
        };
        if matches!(ast.exprs[e], Expr::Str(_) | Expr::Int(..)) {
            return Ok(());
        }
        let number = self.constant(e, TermId::scalar(Scalar::I32))?;
        let number = self
            .w
            .terms
            .as_int(number)
            .and_then(|n| usize::try_from(n).ok());
        let name = number.and_then(|n| names_of_compiler().nth(n));
        if let Some(name) = name.filter(|n| KNOWN.iter().any(|k| k.0 == *n)) {
            let what = text!("'[KnownBuiltin]' with a computed number that stands for '{name}'");
            self.w.diags.push(Diag::unsupported(
                ast.expr_spans[e],
                what,
                "write the number itself",
            ));
        }
        Ok(())
    }
}

impl World {
    /// Remembers what the marks before a declaration say about it.
    pub(crate) fn note_role(&mut self, ast: &Ast, d: DeclId, s: Sym) {
        for m in ast.mods(d) {
            if let Some(role) = self.role_in(ast, d, m) {
                self.roles.insert(s, role);
            }
            if let Some(name) = self.type_in(ast, d, m).filter(|n| !n.is_empty()) {
                let name = self.names.add(name);
                self.magic.insert(s, name);
            }
        }
    }
    /// The role that a mark gives to the declaration behind it.
    fn role_in(&self, ast: &Ast, d: DeclId, m: &Modifier) -> Option<Role> {
        let (name, roles) = match ast.args(m.args) {
            &[e] if m.kind == ModKind::Attribute && m.name == self.attrs.known_builtin => {
                let name = match ast.exprs[e] {
                    Expr::Str(name) => self.names.get(name),
                    Expr::Int(n, ..) => names_of_compiler().nth(usize::try_from(n).ok()?)?,
                    _ => return None,
                };
                (name, KNOWN)
            }
            _ => (self.named_by(ast, m, "__magic_type")?, MAGIC),
        };
        let role = roles.iter().find(|r| r.0 == name)?.1;
        let fits = match role {
            Role::Shader(_) => ast.decls[d].kind == DeclKind::Interface,
            Role::Table => ast.decls[d].kind == DeclKind::Struct,
            Role::Input(_) | Role::List(_) => true,
        };
        fits.then_some(role)
    }
    /// What the library calls the type that a mark names.
    fn type_in(&self, ast: &Ast, d: DeclId, m: &Modifier) -> Option<&'static str> {
        let name = self.named_by(ast, m, "__intrinsic_type")?;
        if ast.decls[d].kind != DeclKind::Struct {
            return None;
        }
        let ty = TYPES.iter().find(|t| t.0 == name)?.1;
        let mut around = ast.mods(d).iter();
        let is_table = around.any(|m| self.role_in(ast, d, m) == Some(Role::Table));
        (is_table || !ty.is_empty()).then_some(ty)
    }
    /// Whether a word of the library says something here that [`World::note_role`] understands.
    pub(crate) fn is_ray_mark(&self, ast: &Ast, d: DeclId, m: &Modifier) -> bool {
        self.role_in(ast, d, m).is_some() || self.type_in(ast, d, m).is_some()
    }
    pub(crate) fn role_of(&self, t: TermId) -> Option<Role> {
        if self.roles.is_empty() {
            return None;
        }
        let t = match self.terms.get(t) {
            Term::Dyn(interface) => interface,
            _ => t,
        };
        self.roles.get(&self.head_read(t)?.0).copied()
    }
    /// Whether nothing but the device or the host can make a value of the type.
    pub(crate) fn is_given_by_host(&self, t: TermId) -> bool {
        matches!(self.role_of(t), Some(Role::Input(_) | Role::Table))
    }
    /// The first interface of a shader or input that a type consists of. Fields of structs are checked where they are declared.
    fn kept_role(&self, t: TermId) -> Option<Role> {
        if self.roles.is_empty() {
            return None;
        }
        if let Some(role @ (Role::Shader(_) | Role::Input(_))) = self.role_of(t) {
            return Some(role);
        }
        if let Term::Pack(items) = self.terms.get(t) {
            return self
                .terms
                .list(items)
                .iter()
                .find_map(|&t| self.kept_role(t));
        }
        let inner = self.as_array(t).map(|(elem, _)| elem);
        let inner = inner.or(self.optional_content(t)).or(self.pointee(t));
        if inner.is_none()
            && let Some((sym, args)) = self.head_read(t)
            && sym == self.known.tuple
        {
            return self.kept_role(*self.terms.list(args).first()?);
        }
        self.kept_role(inner?)
    }
    /// Reports a type that no variable, result or property can have.
    ///
    /// Gives back whether it is one that they can have.
    pub(crate) fn check_kept(&mut self, t: TermId, at: Span, token: Span) -> bool {
        let Some(role) = self.kept_role(t) else {
            return true;
        };
        let t = self.show(t);
        let d = match role {
            Role::Shader(_) => Diag::error(
                20025,
                at,
                text!("there are no values of '{t}', because the device calls shaders by their type"),
            )
            .help("use a generic parameter that conforms to the interface"),
            _ => Diag::error(
                20026,
                at,
                text!("nothing can keep a value of '{t}', which only the device gives to a shader"),
            )
            .help("pass it on as an 'in' parameter, or copy it to a local variable with an initial value"),
        };
        self.diags.push(d.token(token));
        false
    }
    /// Checks what a type has to be that conforms to the interface of a shader.
    pub(crate) fn check_shader(&mut self, s: Sym, base: Sym, interface: Sym) -> Res<()> {
        let Some(Role::Shader(_)) = self.roles.get(&interface) else {
            return Ok(());
        };
        let t = match self.kind(s) {
            Kind::Extension => self.type_of(s)?,
            _ => self.self_ref(s)?,
        };
        let head = self.head(t).map(|(sym, _)| sym);
        let own = head.filter(|s| !self.has(*s, flag::LIBRARY));
        if own.is_some_and(|s| self.kind(s) == Kind::Struct) || self.terms.has_error(t) {
            return Ok(());
        }
        let (at, token) = match own {
            Some(s) => (self.syms[s].span, self.syms[s].span),
            None => (self.syms[base].span, self.base_token(base)),
        };
        let (t, interface) = (self.show(t), text!("{}", self.sym_name(interface)));
        let what = text!("'{t}' cannot be a shader, because it is no struct of the program");
        self.diags.push(
            Diag::error(38091, at, what)
                .token(token)
                .help(text!("declare a struct that conforms to '{interface}'")),
        );
        Ok(())
    }
    /// Reports shaders that a table lists twice, because each has one number there.
    pub(crate) fn check_listed_once(&mut self, s: Sym, asked: Sym, by: Sym) -> Res<()> {
        let Some(&Role::List(kind)) = self.roles.get(&asked) else {
            return Ok(());
        };
        let t = self.type_of(by)?;
        let t = self.norm(t)?;
        let Some((_, args)) = self.head_read(t) else {
            return Ok(());
        };
        let packs = self.terms.list(args).iter().map(|&t| self.terms.get(t));
        let items = packs.filter_map(|t| match t {
            Term::Pack(items) => Some(items),
            _ => None,
        });
        let Some(items) = items.into_iter().next() else {
            return Ok(());
        };
        let mut seen: List<TermId> = List::new();
        for t in List::from(self.terms.list(items)) {
            let t = self.norm(t)?;
            if !seen.iter().any(|&other| self.same_type(other, t)) {
                seen.push(t);
                continue;
            }
            let (t, name) = (self.show(t), text!("{}", self.sym_name(s)));
            let what = text!("'{name}' lists the {kind} '{t}' more than once");
            self.diags.push(
                Diag::error(38074, self.syms[by].span, what)
                    .help("list it once, and let the host use it as often as it needs"),
            );
        }
        Ok(())
    }
    /// Whether a type of another module may only be used, and not be made to conform or inherited from.
    pub(crate) fn check_sealed(&mut self, s: Sym, base: Sym, t: TermId) -> bool {
        let Some((sym, _)) = self.head_read(t) else {
            return true;
        };
        let (own, other) = (self.module_of(s), self.module_of(sym));
        if own == other
            || self.has(s, flag::LIBRARY)
            || !self.has_attr(sym, self.attrs.sealed)
            || self.modules[own].image.is_some()
        {
            return true;
        }
        let module = self.modules[other].name;
        let (t, module) = (self.show(t), text!("{}", self.name(module)));
        let what = text!(
            "only the module '{module}' can have types that conform to '{t}', because it is marked 'sealed'"
        );
        self.diags.push(
            Diag::error(30830, self.syms[base].span, what)
                .token(self.base_token(base))
                .help(text!(
                    "use one of the types of '{module}' that conform to it"
                )),
        );
        false
    }
    /// Whether the module of a struct lets other modules inherit from it.
    pub(crate) fn check_open(&mut self, s: Sym, base: Sym, t: TermId) -> bool {
        let Some((sym, _)) = self.head_read(t) else {
            return true;
        };
        let other = self.module_of(sym);
        if self.module_of(s) == other || self.has_attr(sym, self.attrs.open) {
            return true;
        }
        let module = text!("{}", self.name(self.modules[other].name));
        let t = self.show(t);
        let instead = text!("make a field of type '{t}' instead");
        let (what, help) = match self.has(sym, flag::LIBRARY) {
            true => (
                text!("no struct can inherit from the built-in type '{t}'"),
                instead,
            ),
            false => (
                text!(
                    "only the module '{module}' can have structs that inherit from '{t}', because it is not marked 'open'"
                ),
                text!("{instead}, or write '[open]' before the declaration of '{t}'"),
            ),
        };
        let d = Diag::error(30831, self.syms[base].span, what).token(self.base_token(base));
        self.diags.push(d.help(help));
        false
    }
    /// The shader that the host names by its type, as in `Shader` or `Shader.invoke`.
    pub(crate) fn shader_named(
        &mut self,
        m: ModuleId,
        code: &str,
        asked: Option<Stage>,
    ) -> Res<Named> {
        let root = self.modules[m].root;
        // Such shaders are experimental, and without the option the name is looked for among the functions only.
        if !self.units[self.syms[root].unit].options.experimental {
            return Ok(Named::Other);
        }
        let of_function = code.strip_suffix("invoke").and_then(|c| {
            let c = c.trim_end();
            c.strip_suffix('.').or(c.strip_suffix("::"))
        });
        let mut found = self.type_named(m, code)?;
        if found.is_none()
            && let Some(ty) = of_function
        {
            found = self.type_named(m, ty)?;
        } else if found.is_some() && of_function.is_some() {
            return Ok(Named::Other);
        }
        let Some(ty) = found else {
            return Ok(Named::Other);
        };
        let Some((sym, _)) = self.head(ty) else {
            return Ok(Named::Other);
        };
        if self.kind(sym) != Kind::Struct || self.module_of(sym) != m {
            return Ok(Named::Other);
        }
        // The library has only what somebody has asked for, and maybe nobody has looked at the struct yet.
        self.facets(GenericsId(0), ty)?;
        let interfaces = self.roles.iter().filter_map(|(&s, &role)| match role {
            Role::Shader(stage) => Some((s, stage)),
            _ => None,
        });
        let mut interfaces: List<(Sym, Stage)> = interfaces.collect();
        interfaces.sort_by_key(|&(s, _)| s);
        let mut all: List<(TermId, Stage)> = List::new();
        for (interface, stage) in interfaces {
            let term = self.self_ref(interface)?;
            let Some(proof) = self.find_proof(GenericsId(0), ty, term)? else {
                continue;
            };
            let Some(invoke) = self.names.lookup("invoke") else {
                continue;
            };
            let Some(&asked) = self.named_in(interface, invoke).first() else {
                continue;
            };
            let func = self.terms.add(Term::Proj {
                witness: proof,
                req: asked,
                args: slag_ir::ListId::EMPTY,
            });
            let func = self.norm(func)?;
            if !self.terms.has_error(func) {
                all.push((func, stage));
            }
        }
        let (at, name) = (self.syms[sym].span, self.show(ty));
        let d = match (&all[..], asked) {
            ([], _) if of_function.is_some() => return Ok(Named::Other),
            ([], _) => Diag::error(
                38058,
                at,
                text!("the struct '{name}' cannot start, because it conforms to no interface of a shader"),
            )
            .help("name a function, or make the struct conform to an interface such as 'rt::IMissShader'"),
            (all, Some(stage)) => match all.iter().find(|a| a.1 == stage) {
                Some(&(func, stage)) => return Ok(Named::Shader(func, stage)),
                None => Diag::error(
                    38093,
                    at,
                    text!("'{name}' is no shader for the {} stage", stage.name()),
                )
                .help("request the stage of the interface that it conforms to"),
            },
            (&[(func, stage)], None) => return Ok(Named::Shader(func, stage)),
            _ => Diag::error(
                38055,
                at,
                text!("'{name}' has shaders for several stages, and nothing says which one to start"),
            )
            .help("name the stage in the request, for example with '-stage miss'"),
        };
        self.diags.push(d);
        Ok(Named::Wrong)
    }
    /// Reports a function that the host starts and that asks for what only a type gets that is a shader.
    ///
    /// Gives back whether that is so.
    pub(crate) fn takes_shader_input(&mut self, func: Sym, sig: &Sig) -> bool {
        let ast = self.ast_of(func);
        let written = |d: DeclId| ast.decls[d].ty;
        let result = (written(self.syms[func].decl), sig.result);
        let params = sig.params.iter();
        let params = params.map(|p| (p.decl.and_then(written), p.ty));
        let mut is_wrong = false;
        for (e, t) in params.chain([result]) {
            if !matches!(self.kept_role(t), Some(Role::Input(_))) {
                continue;
            }
            is_wrong = true;
            let (at, token) = match e {
                Some(e) => (ast.expr_spans[e], ast.expr_tokens[e]),
                None => (self.syms[func].span, self.syms[func].span),
            };
            let t = self.show(t);
            let what = text!("a function that the host starts cannot take or return '{t}'");
            self.diags
                .push(Diag::error(38057, at, what).token(token).help(
                    "make it the 'invoke' of a struct that conforms to the interface of the shader",
                ));
        }
        is_wrong
    }
}
