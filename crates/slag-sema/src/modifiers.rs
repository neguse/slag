//! Checks the words before a declaration.

use crate::attributes::Computed;
use crate::check::Fx;
use crate::world::*;
use slag_base::{Diag, List, Name, Span, Text, text};
use slag_ir::{Cap, Format, Need, Op, Scalar, Sym};
use slag_syntax::{
    Ast, DeclId, DeclKind, Expr, ExprId, IntSuffix, ModKind, Modifier, UnaryOp, Word,
};

/// Words with which upstream's core library says that the compiler knows what a declaration means.
const MAGIC: [&str; 6] = [
    "__builtin_requirement",
    "__builtin_type",
    "__intrinsic_op",
    "__intrinsic_type",
    "__magic_enum",
    "__magic_type",
];

/// The word with which a function without a body names an instruction of upstream.
const INSTRUCTION: &str = "__intrinsic_op";

/// The word with which a type names one of upstream's.
const INTRINSIC_TYPE: &str = "__intrinsic_type";

/// The instructions of upstream that compute numbers from numbers, with the ones that do the same here and the number of their operands.
///
/// Programs name some of them to declare functions that other languages have.
const INSTRUCTIONS: [(&str, Op, usize); 23] = [
    // The number 0 stands for no instruction, so the value stays what it is and only gets another type.
    ("0", Op::BitCast, 1),
    ("add", Op::Add, 2),
    ("sub", Op::Sub, 2),
    ("mul", Op::Mul, 2),
    ("div", Op::Div, 2),
    ("irem", Op::Rem, 2),
    ("frem", Op::Rem, 2),
    ("neg", Op::Neg, 1),
    ("shl", Op::Shl, 2),
    ("shr", Op::Shr, 2),
    ("and", Op::BitAnd, 2),
    ("or", Op::BitOr, 2),
    ("xor", Op::BitXor, 2),
    ("bitnot", Op::BitNot, 1),
    ("logicalAnd", Op::And, 2),
    ("logicalOr", Op::Or, 2),
    ("cmpEQ", Op::Eq, 2),
    ("cmpNE", Op::Ne, 2),
    ("cmpLT", Op::Lt, 2),
    ("cmpLE", Op::Le, 2),
    ("cmpGT", Op::Gt, 2),
    ("cmpGE", Op::Ge, 2),
    ("BuiltinCast", Op::Cast, 1),
];

/// The class of upstream whose objects are arrays with a length of their own. As with functions, only calls of its members need to know what they do.
const ARRAY_OBJECT: &str = "RuntimeArrayObject";

/// What upstream calls the types of numbers. A struct that names one is such a number, with the methods that it declares.
const NUMBERS: [(&str, Scalar); 12] = [
    ("Bool", Scalar::Bool),
    ("Int8", Scalar::I8),
    ("Int16", Scalar::I16),
    ("Int", Scalar::I32),
    ("Int64", Scalar::I64),
    ("UInt8", Scalar::U8),
    ("UInt16", Scalar::U16),
    ("UInt", Scalar::U32),
    ("UInt64", Scalar::U64),
    ("Half", Scalar::F16),
    ("Float", Scalar::F32),
    ("Double", Scalar::F64),
];

/// The start of the name under which the program knows what such a struct is.
const NUMBER: &str = "number ";

/// A number that is written out, perhaps with signs before it.
#[derive(Clone, Copy)]
pub(crate) enum Written {
    Int(i64),
    Float(f64),
}

/// Reads a number where nothing has a value yet, so that no name and no calculation can stand there.
///
/// Like upstream, signs belong to the number, but parentheses are a calculation.
pub(crate) fn written(ast: &Ast, e: ExprId) -> Option<Written> {
    match ast.exprs[e] {
        Expr::Int(n, ..) => Some(i64::try_from(n).map_or(Written::Float(n as f64), Written::Int)),
        Expr::Float(bits, _) => Some(Written::Float(f64::from_bits(bits))),
        Expr::Unary { op, arg } => {
            let n = written(ast, arg)?;
            Some(match (op, n) {
                (UnaryOp::Plus, n) => n,
                (UnaryOp::Neg, Written::Int(n)) => Written::Int(n.wrapping_neg()),
                (UnaryOp::Neg, Written::Float(x)) => Written::Float(-x),
                (UnaryOp::BitNot, Written::Int(n)) => Written::Int(match is_unsigned(ast, arg) {
                    true => i64::from(!(n as u32)),
                    false => !n,
                }),
                _ => return None,
            })
        }
        _ => None,
    }
}

/// Whether the number behind some signs is a `uint`.
fn is_unsigned(ast: &Ast, e: ExprId) -> bool {
    match ast.exprs[e] {
        Expr::Unary { arg, .. } => is_unsigned(ast, arg),
        Expr::Int(_, suffix, _) => suffix == IntSuffix::U,
        _ => false,
    }
}

pub(crate) fn written_number(ast: &Ast, e: ExprId) -> Option<i64> {
    match written(ast, e)? {
        Written::Int(n) => Some(n),
        Written::Float(_) => None,
    }
}

impl World {
    /// The instruction that a function of the program stands for, with the number of its operands.
    pub fn named_instruction(&self, s: Sym) -> Option<(Op, usize)> {
        let name = self.instruction_name(s)?;
        let known = INSTRUCTIONS.iter().find(|(n, ..)| *n == name)?;
        Some((known.1, known.2))
    }
    /// Whether a function of the program stands for calls of a function for every element of an array, and whether it reads these from another array.
    pub fn reads_elements(&self, s: Sym) -> Option<bool> {
        match self.instruction_name(s)? {
            "mapComposite" => Some(true),
            "generateComposite" => Some(false),
            _ => None,
        }
    }
    fn instruction_name(&self, s: Sym) -> Option<&str> {
        let ast = self.ast_of(s);
        let decl = &ast.decls[self.syms[s].decl];
        let is_other = self.has(s, flag::LIBRARY) || self.is_made(s);
        if decl.kind != DeclKind::Func || decl.body.is_some() || is_other {
            return None;
        }
        let mut mods = ast.mods(self.syms[s].decl).iter();
        let m =
            mods.rfind(|m| m.kind == ModKind::Library && self.names.get(m.name) == INSTRUCTION)?;
        let [name] = ast.args(m.args) else {
            return None;
        };
        match ast.exprs[*name] {
            Expr::Name(name) => Some(self.names.get(name)),
            Expr::Int(0, ..) => Some("0"),
            _ => None,
        }
    }
    /// The number that a struct of the program names, unless it has fields, which a number does not.
    fn names_number(&self, ast: &Ast, d: DeclId) -> Option<Scalar> {
        let mut mods = ast.mods(d).iter();
        let name = mods.find_map(|m| self.named_by(ast, m, INTRINSIC_TYPE))?;
        let number = NUMBERS.iter().find(|n| n.0 == name)?.1;
        let is_field = |&m: &DeclId| {
            let mut words = ast.mods(m).iter();
            matches!(ast.decls[m].kind, DeclKind::Var | DeclKind::Let)
                && !words.any(|m| m.kind == ModKind::Word(Word::Static))
        };
        (!ast.members(ast.decls[d].members).iter().any(is_field)).then_some(number)
    }
    /// Notes that a struct of the program is a number.
    pub(crate) fn note_number(&mut self, ast: &Ast, d: DeclId, s: Sym) {
        if self.kind(s) == Kind::Struct
            && let Some(n) = self.names_number(ast, d)
        {
            let word = text!("{NUMBER}{}", n.name());
            let word = self.names.add(&word);
            self.magic.insert(s, word);
        }
    }
    /// What a struct of the program is when it is a number with methods of its own.
    pub fn as_number(&self, s: Sym) -> Option<Scalar> {
        let name = self.name(*self.magic.get(&s)?).strip_prefix(NUMBER)?;
        Scalar::ALL.into_iter().find(|n| n.name() == name)
    }
    /// Whether something outside of the program says what a function does: an instruction of the target, or another library.
    pub fn is_defined_outside(&self, s: Sym) -> bool {
        let ast = self.ast_of(s);
        let d = self.syms[s].decl;
        let names = [self.attrs.instruction, self.attrs.from_library];
        ast.mods(d).iter().any(|m| m.kind == ModKind::Library)
            || names.iter().any(|&n| ast.attr(d, n).is_some())
    }
    /// Reports words before a variable outside of functions that leave open who gives it its value.
    pub(crate) fn check_constant(&mut self, s: Sym) {
        let data = self.syms[s];
        if data.flags & flag::LIBRARY != 0 {
            return;
        }
        let ast = self.ast_of(s);
        let at = |w: Word| {
            let all = ast.mods(data.decl).iter();
            let mut found = all.filter(|m| m.kind == ModKind::Word(w));
            found.next().map(|m| m.span)
        };
        let has = |w: Word| at(w).is_some();
        let constant = at(Word::Const).or(at(Word::ConstExpr));
        let (is_static, is_const) = (has(Word::Static), constant.is_some());
        let has_value = ast.decls[data.decl].init.is_some();
        let name = text!("{}", self.sym_name(s));
        if (has(Word::Extern) || has(Word::Export)) && is_static != is_const {
            let (word, word_at, other) = match is_static {
                true => ("static", at(Word::Static), "const"),
                false => ("const", constant, "static"),
            };
            let word_at = word_at.unwrap_or(data.span);
            let d = Diag::error(
                31223,
                data.span,
                text!(
                    "modules can share constants and parameters, but '{name}' is neither: it has '{word}' without '{other}'"
                ),
            );
            self.diags.push(
                d.help(text!("write 'static const' for a constant, or remove '{word}' for a parameter that the host sets"))
                    .fix(word_at, "static const"),
            );
        }
        let is_global = matches!(self.kind(data.parent), Kind::Module | Kind::Namespace);
        let is_specialized = self.specializer(&ast, data.decl).is_some();
        if is_global
            && (is_const || has(Word::Uniform))
            && !is_static
            && has_value
            && !is_specialized
            && !self.units[data.unit].options.glsl
        {
            let d = Diag::error(
                31224,
                data.span,
                text!(
                    "'{name}' is a parameter that the host sets, so it cannot have an initial value"
                ),
            )
            .help("write 'static const' for a constant, or remove the value");
            self.diags.push(match (constant, has(Word::Uniform)) {
                (Some(at), false) => d.fix(at, "static const"),
                _ => d,
            });
        }
        if is_static
            && is_const
            && !has_value
            && !has(Word::Extern)
            && self.kind(data.parent) != Kind::Interface
        {
            let d = Diag::error(
                31225,
                data.span,
                text!("the constant '{name}' has no value"),
            );
            self.diags
                .push(d.help("write one after '=', or write 'extern' if another module gives it"));
        }
    }
    /// Reports modifiers that do not do what they say at a declaration outside of the bodies of functions.
    ///
    /// `scope` is what the declaration stands in.
    pub(crate) fn check_modifiers(
        &mut self,
        unit: UnitId,
        ast: &Ast,
        scope: Sym,
        d: DeclId,
    ) -> Res<()> {
        for c in self.check_plain_modifiers(unit, ast, d)? {
            Fx::for_attributes(self, unit, scope)?.check_computed(d, c)?;
        }
        Ok(())
    }
    /// Gives back the attributes that are not checked yet, because only the code around the declaration knows all names in them.
    pub(crate) fn check_plain_modifiers(
        &mut self,
        unit: UnitId,
        ast: &Ast,
        d: DeclId,
    ) -> Res<List<Computed>> {
        let mut computed = List::new();
        if self.modules[self.units[unit].module].library {
            return Ok(computed);
        }
        self.check_pointer_modifiers(ast, d);
        if self.units[unit].options.glsl {
            self.check_built_in_name(ast, d);
        }
        self.check_words(unit, ast, d);
        self.refuse_place_of_local(ast, d);
        for m in ast.mods(d) {
            let found = match (m.kind, &ast.decls[d].kind) {
                // They have been checked at the type. Like upstream, nobody asks whether a variable could have them as well.
                (ModKind::Attribute | ModKind::Unread, _) if ast.decls[d].is_behind_type => {
                    continue;
                }
                (ModKind::Attribute | ModKind::Unread, _) => {
                    computed.extend(self.check_attribute(unit, ast, d, m)?);
                    if m.name == self.attrs.require {
                        self.check_require(ast, m);
                    } else if m.name == self.attrs.shader {
                        self.check_stage(ast, m);
                    } else if m.name == self.attrs.removed {
                        self.check_removed(ast, m);
                    } else if m.name == self.attrs.format {
                        self.check_format(ast, m);
                    }
                    continue;
                }
                (ModKind::Layout, _) => {
                    self.check_layout(unit, ast, d, m);
                    continue;
                }
                (ModKind::Word(Word::ConstExpr), DeclKind::Param) => continue,
                (
                    ModKind::Word(Word::ConstExpr),
                    DeclKind::Var | DeclKind::Let | DeclKind::CBuffer | DeclKind::TBuffer,
                ) => Diag::warning(31227, m.span, "'constexpr' only means 'const' here")
                    .help("write 'const'")
                    .fix(m.span, "const"),
                (
                    ModKind::Word(Word::ConstExpr),
                    DeclKind::Func
                    | DeclKind::Ctor
                    | DeclKind::Subscript
                    | DeclKind::Get
                    | DeclKind::Set,
                ) => Diag::warning(31228, m.span, "'constexpr' has no effect here")
                    .help("remove it")
                    .fix(m.span, ""),
                (ModKind::Library, _)
                    if self.is_node_mark(ast, m) || self.is_ray_mark(ast, d, m) =>
                {
                    continue;
                }
                // Only calls need to know what the function does.
                (
                    ModKind::Library,
                    DeclKind::Func | DeclKind::Ctor | DeclKind::Get | DeclKind::Set | DeclKind::Ref,
                ) if self.names.get(m.name) == INSTRUCTION => continue,
                (ModKind::Library, DeclKind::Class)
                    if self.named_by(ast, m, INTRINSIC_TYPE) == Some(ARRAY_OBJECT) =>
                {
                    continue;
                }
                (ModKind::Library, DeclKind::Struct) if self.names_number(ast, d).is_some() => {
                    continue;
                }
                (ModKind::Library, _) if MAGIC.contains(&self.names.get(m.name)) => {
                    let name = self.names.get(m.name);
                    match name == INTRINSIC_TYPE || name == INSTRUCTION {
                        true => Diag::unsupported(
                            m.span,
                            text!("'{name}' outside of the core library"),
                            "use a type or a function of the core library in its place",
                        ),
                        false => {
                            let what = text!("only the core library can use '{name}'");
                            let help =
                                "remove it, and use the type of the core library by its name";
                            let at = self.sources.first_word(m.span);
                            Diag::error(31229, at, what).help(help)
                        }
                    }
                }
                _ => continue,
            };
            self.diags.push(found);
        }
        Ok(computed)
    }
    /// Reads the names in `__require_capability a, b;`. Upstream takes no more from it either.
    pub(crate) fn check_named_capabilities(&mut self, ast: &Ast, d: DeclId) {
        for &e in ast.args(ast.decls[d].bases) {
            if let Expr::Name(name) = ast.exprs[e] {
                self.capability(name, ast.expr_spans[e]);
            }
        }
    }
    /// Reads the names in `[require(...)]`.
    fn check_require(&mut self, ast: &Ast, m: &Modifier) {
        let place = self.sources.first_word(m.span);
        let mut all = Need::default();
        let mut wrong = false;
        for &e in ast.args(m.args) {
            let span = ast.expr_spans[e];
            let Expr::Name(name) = ast.exprs[e] else {
                let d = Diag::error(36106, span, "'[require]' takes names of capabilities");
                self.diags.push(
                    d.token(ast.expr_tokens[e])
                        .help("write a name such as 'spirv' or 'sm_6_0' without quotes"),
                );
                wrong = true;
                continue;
            };
            match self.capability(name, span) {
                Some(cap) => {
                    if cap.is_internal() {
                        self.warn_internal(cap, place);
                    }
                    all = all.and(&cap.need());
                }
                None => wrong = true,
            }
        }
        if all.is_impossible() && !wrong && !self.ignores_needs {
            let d = Diag::error(
                36111,
                place,
                "no target has all the capabilities of this '[require]' together",
            );
            self.diags.push(d.help(
                "write a '[require(...)]' of its own for each target: '[require(hlsl)] [require(spirv)]'",
            ));
        }
    }
    /// Finds a capability by its name in the source, and reports a name that does not exist.
    pub(crate) fn capability(&mut self, name: Name, span: Span) -> Option<Cap> {
        let written = Text::from(self.name(name));
        let found = Cap::find(&written);
        if found.is_none() {
            let d = Diag::error(36105, span, text!("there is no capability '{written}'"));
            self.diags
                .push(d.help("name a target or a version of it, such as 'spirv', 'hlsl' or 'sm_6_0', or a feature such as 'raytracing'"));
        }
        found
    }
    fn warn_internal(&mut self, cap: Cap, span: Span) {
        if self.ignores_needs {
            return;
        }
        let (name, public) = (cap.name(), cap.public_name());
        let mut d = Diag::warning(
            36113,
            span,
            text!("'{name}' is a name for the core library, and it can change"),
        );
        if Cap::find(public).is_some() {
            d = d.help(text!("write '{public}'"));
        }
        self.diags.push(d);
    }
    /// Checks the version in `[RemovedSince(2026, "...")]`.
    fn check_removed(&mut self, ast: &Ast, m: &Modifier) {
        let Some(&e) = ast.args(m.args).first() else {
            return;
        };
        let d = match written_number(ast, e) {
            Some(-1..=9999) => return,
            Some(n) => {
                let what = text!("there is no version {n} of the language");
                let help = "write the version since which the name is gone, or -1 for all versions";
                Diag::error(31209, self.mark_span(m), what)
                    .label(ast.expr_spans[e], "this has to be a number from -1 to 9999")
                    .help(help)
            }
            None => Diag::unsupported(
                ast.expr_spans[e],
                "a version that is no written number",
                "write the number itself",
            ),
        };
        self.diags.push(d);
    }
    /// Reads the name in `[format("...")]`.
    fn check_format(&mut self, ast: &Ast, m: &Modifier) {
        let Some(&e) = ast.args(m.args).first() else {
            return;
        };
        let Expr::Str(name) = ast.exprs[e] else {
            return;
        };
        let name = Text::from(self.name(name));
        if Format::from_name(&name).is_none() {
            let d = Diag::error(
                31101,
                ast.expr_spans[e],
                text!("unknown image format '{name}'"),
            );
            self.diags
                .push(d.help("the name lists the components, their bits and the kind of number, such as 'rgba8', 'r32f' or 'rg16ui'"));
        }
    }
    /// Reads the stage in `[shader("...")]`.
    fn check_stage(&mut self, ast: &Ast, m: &Modifier) {
        let place = self.sources.first_word(m.span);
        let Some(Expr::Str(name)) = ast.args(m.args).first().map(|&e| ast.exprs[e]) else {
            return;
        };
        let Some(cap) = self.capability(name, place) else {
            return;
        };
        if cap.is_internal() {
            self.warn_internal(cap, place);
        }
        if cap.need().common_stages().len() != 1 {
            let d = Diag::error(
                36116,
                place,
                text!("'{}' is no single stage", cap.public_name()),
            );
            self.diags
                .push(d.help("name one stage, such as 'vertex', 'fragment' or 'compute'"));
        }
    }
}
