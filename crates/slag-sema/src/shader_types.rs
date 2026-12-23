//! Shaders of ray tracing that are types, as the module `slang.raytracing.portable` of the library has them.
//!
//! A struct that conforms to one of its interfaces is a shader, and gets everything that it can ask from the device in one parameter.
//! That parameter has no data, so nothing but the device can make one, and no variable can keep it.

use crate::check::Fx;
use crate::world::*;
use slag_base::{Diag, List, Span, Text, text};
use slag_ir::{Stage, Sym, Term, TermId};
use slag_syntax::{Ast, DeclId, Expr, ExprId, Word};

/// What a declaration of the library is for these shaders. `[KnownBuiltin("...")]` says it there.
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

const ROLES: &[(&str, Role)] = &[
    (
        "RayTracingClosestHitShader",
        Role::Shader(Stage::ClosestHit),
    ),
    ("RayTracingAnyHitShader", Role::Shader(Stage::AnyHit)),
    (
        "RayTracingIntersectionShader",
        Role::Shader(Stage::Intersection),
    ),
    ("RayTracingMissShader", Role::Shader(Stage::Miss)),
    ("RayTracingCallableShader", Role::Shader(Stage::Callable)),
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
    ("RayTracingProgramDescriptor", Role::Table),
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

impl World {
    /// Remembers what a declaration of the library is. Declarations of programs cannot say this about themselves.
    pub(crate) fn note_role(&mut self, ast: &Ast, d: DeclId, s: Sym) {
        let Some(m) = ast.attr(d, self.attrs.known_builtin) else {
            return;
        };
        let Some(Expr::Str(name)) = ast.args(m.args).first().map(|&e| ast.exprs[e]) else {
            return;
        };
        let name = self.names.get(name);
        if let Some(&(_, role)) = ROLES.iter().find(|r| r.0 == name) {
            self.roles.insert(s, role);
        }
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
    fn check_kept(&mut self, t: TermId, at: Span, token: Span) {
        let Some(role) = self.kept_role(t) else {
            return;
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
    }
    /// Reports `Optional` around something that has no value to put there when there is none.
    ///
    /// Gives back whether the type can be used.
    pub(crate) fn check_optional(&mut self, t: TermId, at: Span, token: Span) -> Res<bool> {
        let Some(inner) = self.optional_content(t) else {
            return Ok(true);
        };
        if !self.holds_resources(inner)? {
            return Ok(true);
        }
        let inner = self.show(inner);
        let what = text!("'Optional' cannot hold '{inner}', because a resource cannot be absent");
        self.diags.push(
            Diag::error(30902, at, what)
                .token(token)
                .help("pass a 'bool' next to the resource that says whether to use it"),
        );
        Ok(false)
    }
    fn check_written(&mut self, ast: &Ast, e: ExprId, t: TermId) -> Res<bool> {
        self.check_optional(t, ast.expr_spans[e], ast.expr_tokens[e])
    }
    /// Checks the types that a declaration gives to variables, parameters and results.
    pub(crate) fn check_usable_types(&mut self, s: Sym) -> Res<()> {
        let data = self.syms[s];
        if data.flags & (flag::LIBRARY | flag::MADE) != 0 {
            return Ok(());
        }
        let ast = self.ast_of(s);
        let decl = ast.decls[data.decl];
        match data.kind {
            Kind::Field | Kind::Global | Kind::Property => {
                let t = match data.kind {
                    Kind::Property => {
                        let sig = self.sig(s)?;
                        self.sig_table[sig].result
                    }
                    _ => self.type_of(s)?,
                };
                let Some(e) = decl.ty.filter(|_| !self.terms.has_error(t)) else {
                    return Ok(());
                };
                if !self.check_written(&ast, e, t)? {
                    return Ok(());
                }
                match data.kind {
                    Kind::Property => self.check_kept(t, ast.expr_spans[e], ast.expr_tokens[e]),
                    _ => self.check_kept(t, data.span, data.span),
                }
                if data.kind == Kind::Global {
                    self.check_static(s, t)?;
                }
            }
            Kind::Func | Kind::Ctor | Kind::Subscript => {
                let sig = self.sig(s)?;
                let sig = self.sig_table[sig].clone();
                for p in &sig.params {
                    self.check_param(&ast, p)?;
                }
                if let Some(e) = decl.ty.filter(|_| data.kind != Kind::Ctor)
                    && self.check_written(&ast, e, sig.result)?
                {
                    self.check_kept(sig.result, ast.expr_spans[e], ast.expr_tokens[e]);
                }
            }
            _ => {}
        }
        Ok(())
    }
    fn check_param(&mut self, ast: &Ast, p: &Param) -> Res<()> {
        let Some(d) = p.decl else {
            return Ok(());
        };
        if let Some(e) = ast.decls[d].ty
            && !self.check_written(ast, e, p.ty)?
        {
            return Ok(());
        }
        let is_input = matches!(self.role_of(p.ty), Some(Role::Input(_)));
        // The host gives the values of uniform parameters, and it has none of these.
        if !is_input || p.pass != slag_ir::Pass::In || ast.has(d, Word::Uniform) {
            self.check_kept(p.ty, p.span, p.span);
        }
        Ok(())
    }
    /// Checks the type of a local variable. `has_init` says whether something is copied into it.
    pub(crate) fn check_local(&mut self, t: TermId, at: Span, is_static: bool, has_init: bool) {
        let is_input = matches!(self.role_of(t), Some(Role::Input(_)));
        if !is_input || is_static || !has_init {
            self.check_kept(t, at, at);
        }
    }
    /// Reports a variable that all functions of a shader share, if there is no memory for what it would hold.
    ///
    /// Each target has a way to choose between textures or buffers of one kind while the shader runs, but not between other resources.
    fn check_static(&mut self, s: Sym, t: TermId) -> Res<()> {
        let is_mutable = self.has(s, flag::STATIC)
            && !self.has(s, flag::CONST)
            // This is wrong by itself, which has been reported.
            && !self.has_attr(s, self.attrs.push_constant)
            && matches!(
                self.kind(self.syms[s].parent),
                Kind::Module | Kind::Namespace
            );
        if !is_mutable || !self.holds_resources(t)? {
            return Ok(());
        }
        let mut elem = t;
        while let Some((inner, n)) = self.as_array(elem) {
            // An array without a length is reported on its own.
            if n == TermId::UNSIZED {
                return Ok(());
            }
            elem = inner;
        }
        let (code, why) = match &*self.kind_of_resource(elem) {
            "texture" | "sampler" | "structured" | "bytes" => return Ok(()),
            "block" => (30088, "is only a place where the host binds something"),
            _ => (30076, "holds a resource that no variable can keep"),
        };
        // The state of a search for hits is memory like any other.
        let is_state = |w: &World, t| matches!(&*w.magic_of(t), "ray_query" | "hit_object");
        let found = self.search_type(elem, |w, t| {
            let is_part = w.head_read(t).is_some_and(|(s, _)| {
                w.magic.contains_key(&s) || w.kind(s) != Kind::Struct || w.is_given_by_host(t)
            });
            let is_found = is_part && !is_state(w, t) && w.holds_resources(t)?;
            Ok(is_found.then_some(()))
        })?;
        if found.is_none() {
            return Ok(());
        }
        let (name, t) = (text!("{}", self.sym_name(s)), self.show(t));
        let what = text!("'{name}' cannot be a 'static' variable, because '{t}' {why}");
        let mut d = Diag::error(code, self.syms[s].span, what);
        if self.decl(s).init.is_none() {
            let at = self.syms[s].span;
            d = d.note(at, "without 'static' it is a parameter that the host sets");
        }
        self.diags.push(d);
        Ok(())
    }
    /// What the library calls a resource. Buffers whose number of elements changes and textures with a sampler consist of two resources, so they have other names here.
    fn kind_of_resource(&self, t: TermId) -> Text {
        let word = self.magic_of(t);
        let mut parts = word.split(' ');
        let first = parts.next().unwrap_or("");
        let is_double = match first {
            "structured" => parts.any(|p| matches!(p, "append" | "consume")),
            "texture" => self.is_combined_texture(t),
            _ => false,
        };
        match is_double {
            true => text!("two"),
            false => Text::from(first),
        }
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

impl Fx<'_> {
    /// The same for an `Optional` that an expression makes.
    pub(crate) fn can_be_absent(&mut self, optional: TermId, span: Span) -> Res<bool> {
        if self.quiet {
            return Ok(true);
        }
        let token = self.token_of(span);
        self.w.check_optional(optional, span, token)
    }
}
