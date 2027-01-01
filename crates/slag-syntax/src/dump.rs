//! The tree as text, for tests and for people.
//!
//! Every node becomes a list in parentheses. A declaration writes only the fields that it uses, each with a mark in front of it:
//! `[...]` modifiers, `<...>` generic parameters, `:` bases, `(...)` parameters, `->` or the bare type, `=` the value, `where`, `{...}` members.

use crate::asm::*;
use crate::ast::*;
use slag_base::{List, Name, Names, Range, Text, text};

/// The declarations of a module, one in each line.
pub fn dump(ast: &Ast, names: &Names) -> Text {
    let mut out = Text::new();
    let Some(root) = ast.root else {
        return out;
    };
    for &d in ast.members(ast.decls[root].members) {
        out.push_str(&write(ast, names, Part::Decl(d)));
        out.push('\n');
    }
    out
}

/// A statement of a body, with everything inside it.
pub fn dump_stmt(ast: &Ast, s: StmtId, names: &Names) -> Text {
    write(ast, names, Part::Stmt(s))
}

pub fn dump_expr(ast: &Ast, e: ExprId, names: &Names) -> Text {
    write(ast, names, Part::Expr(e))
}

/// Something that is still to be written.
enum Part {
    /// An opening bracket. No space follows.
    Open(&'static str),
    /// A closing bracket. No space precedes it.
    Close(&'static str),
    Word(&'static str),
    Name(Name),
    Text(Text),
    Expr(ExprId),
    Stmt(StmtId),
    Decl(DeclId),
}

struct Writer<'a> {
    ast: &'a Ast,
    names: &'a Names,
    /// The parts of the current node, in order.
    parts: List<Part>,
}

/// Chains of operators can be as long as the source, so the nodes wait in a list and not on the stack.
fn write(ast: &Ast, names: &Names, whole: Part) -> Text {
    let mut out = Text::new();
    let mut w = Writer {
        ast,
        names,
        parts: List::new(),
    };
    let mut waiting = List::new();
    waiting.push(whole);
    let mut after_open = true;
    while let Some(part) = waiting.pop() {
        let is_open = matches!(part, Part::Open(_));
        let is_node = matches!(part, Part::Expr(_) | Part::Stmt(_) | Part::Decl(_));
        if !is_node && !after_open && !matches!(part, Part::Close(_)) {
            out.push(' ');
        }
        match part {
            Part::Open(s) | Part::Close(s) | Part::Word(s) => out.push_str(s),
            Part::Name(n) if n.is_none() => out.push('_'),
            Part::Name(n) => out.push_str(names.get(n)),
            Part::Text(t) => out.push_str(&t),
            Part::Expr(e) => w.expr(e),
            Part::Stmt(s) => w.stmt(s),
            Part::Decl(d) => w.decl(d),
        }
        if !is_node {
            after_open = is_open;
        }
        while let Some(part) = w.parts.pop() {
            waiting.push(part);
        }
    }
    out
}

impl Writer<'_> {
    fn open(&mut self, what: &'static str) {
        self.parts.push(Part::Open("("));
        self.word(what);
    }
    fn close(&mut self) {
        self.parts.push(Part::Close(")"));
    }
    fn word(&mut self, s: &'static str) {
        self.parts.push(Part::Word(s));
    }
    fn name(&mut self, n: Name) {
        self.parts.push(Part::Name(n));
    }
    fn exprs(&mut self, all: impl IntoIterator<Item = ExprId>) {
        self.parts.extend(all.into_iter().map(Part::Expr));
    }
    fn args(&mut self, r: Range<ArgId>) {
        let ast = self.ast;
        self.exprs(ast.args(r).iter().copied());
    }
    fn stmts(&mut self, all: impl IntoIterator<Item = StmtId>) {
        self.parts.extend(all.into_iter().map(Part::Stmt));
    }
    fn decls(&mut self, r: Range<MemberId>) {
        let ast = self.ast;
        self.parts
            .extend(ast.members(r).iter().map(|&d| Part::Decl(d)));
    }

    /// A node that consists of a word and expressions.
    fn node(&mut self, what: &'static str, inner: impl IntoIterator<Item = ExprId>) {
        self.open(what);
        self.exprs(inner);
        self.close();
    }

    fn node_with(
        &mut self,
        what: &'static str,
        first: impl IntoIterator<Item = ExprId>,
        rest: Range<ArgId>,
    ) {
        self.open(what);
        self.exprs(first);
        self.args(rest);
        self.close();
    }

    /// `(spirv_asm (result : ($$ int) = OpIAdd ($ a) %b))`
    fn asm(&mut self, block: AsmId) {
        let ast = self.ast;
        let b = ast.asm.blocks[block];
        self.open("spirv_asm");
        if b.assume_valid {
            self.word("assume_valid");
        }
        for i in ast.asm.insts.slice(b.insts) {
            self.parts.push(Part::Open("("));
            if let Some(r) = &i.result {
                self.asm_operand(r);
                if let Some(ty) = &i.ty {
                    self.word(":");
                    self.asm_operand(ty);
                }
                self.word("=");
            }
            self.asm_operand(&i.opcode);
            for o in ast.asm.operands.slice(i.operands) {
                self.asm_operand(o);
            }
            self.close();
        }
        self.close();
    }

    fn asm_operand(&mut self, o: &AsmOperand) {
        use AsmOperandKind as K;
        if o.is_joined {
            self.word("|");
        }
        match o.kind {
            K::Result => self.word("result"),
            K::Id(n) => {
                let text = text!("%{}", self.names.get(n));
                self.parts.push(Part::Text(text));
            }
            K::Word(n) => self.name(n),
            K::Int(n) => self.parts.push(Part::Text(text!("{n}"))),
            K::Str(n) => {
                let text = text!("{:?}", self.names.get(n));
                self.parts.push(Part::Text(text));
            }
            K::Value(e) => self.node("$", [e]),
            K::Address(e) => self.node("&", [e]),
            K::Immediate(e) => self.node("!", [e]),
            K::Type(e) => self.node("$$", [e]),
            K::SampledType(e) => self.node("sampled_type", [e]),
            K::ImageType(e) => self.node("image_type", [e]),
            K::SampledImageType(e) => self.node("sampled_image_type", [e]),
            K::ConvertTexel(e) => self.node("convert_texel", [e]),
            K::Truncate => self.word("truncate"),
            K::EntryPoint => self.word("entry_point"),
            K::BuiltIn { name, ty } => {
                self.open("built_in");
                self.name(name);
                self.exprs([ty]);
                self.close();
            }
            K::Glsl450 => self.word("glsl450"),
            K::DebugPrintf => self.word("debug_printf"),
            K::Location(what, e) => {
                let what = match what {
                    AsmLocation::Payload => "payload_at",
                    AsmLocation::Attribute => "attribute_at",
                    AsmLocation::Callable => "callable_at",
                };
                self.node(what, [e]);
            }
        }
    }

    fn expr(&mut self, e: ExprId) {
        match self.ast.exprs[e] {
            Expr::Error => self.word("<error>"),
            Expr::Name(n) => self.name(n),
            Expr::GlobalName(n) => {
                self.open("::");
                self.name(n);
                self.close();
            }
            Expr::Int(value, suffix, radix) => {
                let suffix = match suffix {
                    IntSuffix::None => "",
                    IntSuffix::U => "u",
                    IntSuffix::L => "l",
                    IntSuffix::UL => "ul",
                    IntSuffix::LL => "ll",
                    IntSuffix::ULL => "ull",
                    IntSuffix::Z => "z",
                    IntSuffix::UZ => "uz",
                };
                self.parts.push(Part::Text(match radix {
                    Radix::Decimal | Radix::Character => text!("{value}{suffix}"),
                    Radix::Other => text!("{value:#x}{suffix}"),
                }));
            }
            Expr::Float(bits, suffix) => {
                let suffix = match suffix {
                    FloatSuffix::None => "",
                    FloatSuffix::Half => "h",
                    FloatSuffix::Float => "f",
                    FloatSuffix::Double => "lf",
                };
                let value = f64::from_bits(bits);
                self.parts.push(Part::Text(text!("{value:?}{suffix}")));
            }
            Expr::Str(n) => {
                let text = text!("{:?}", self.names.get(n));
                self.parts.push(Part::Text(text));
            }
            Expr::Bool(true) => self.word("true"),
            Expr::Bool(false) => self.word("false"),
            Expr::Null => self.word("nullptr"),
            Expr::None => self.word("none"),
            Expr::This => self.word("this"),
            Expr::ThisType => self.word("This"),
            Expr::ReturnVal => self.word("__return_val"),
            Expr::Member {
                base, name, via, ..
            } => {
                self.open(match via {
                    Via::Dot => ".",
                    Via::Arrow => "->",
                    Via::Scope => "::",
                });
                self.exprs([base]);
                self.name(name);
                self.close();
            }
            Expr::Index { base, args } => self.node_with("index", [base], args),
            Expr::Call { func, args } => self.node_with("call", [func], args),
            Expr::Generic { base, args } => self.node_with("<>", [base], args),
            Expr::Unary { op, arg } => {
                let what = match op {
                    UnaryOp::PostInc => "post++",
                    UnaryOp::PostDec => "post--",
                    _ => op.text(),
                };
                self.node(what, [arg]);
            }
            Expr::Binary { op, left, right } => self.node(op.text(), [left, right]),
            Expr::Assign { op, left, right } => {
                self.open("=");
                if let Some(op) = op {
                    self.word(op.text());
                }
                self.exprs([left, right]);
                self.close();
            }
            Expr::Select { cond, yes, no } => self.node("?", [cond, yes, no]),
            Expr::Cast { ty, value } => self.node("cast", [ty, value]),
            Expr::Paren(e) => self.node("paren", [e]),
            Expr::Tuple { args } => self.node_with("tuple", [], args),
            Expr::List { args } => self.node_with("list", [], args),
            Expr::Lambda { body, owner } => {
                let call = self.ast.members(self.ast.decls[owner].members)[0];
                let params = self.ast.decls[call].params;
                self.open("lambda");
                self.parts.push(Part::Open("("));
                self.decls(params);
                self.close();
                self.stmts([body]);
                self.close();
            }
            Expr::Special { what, args } => self.node_with(special(what), [], args),
            Expr::Is { value, ty } => self.node("is", [value, ty]),
            Expr::As { value, ty } => self.node("as", [value, ty]),
            Expr::Try(e) => self.node("try", [e]),
            Expr::NoDiff(e) => self.node("no_diff", [e]),
            Expr::Expand(e) => self.node("expand", [e]),
            Expr::Each(e) => self.node("each", [e]),
            Expr::New { ty, args } => self.node_with("new", [ty], args),
            Expr::SpirvAsm { block, .. } => self.asm(block),
            Expr::Let(d) => self.parts.push(Part::Decl(d)),
            Expr::PtrType(e) => self.node("ptr", [e]),
            Expr::FuncType { params, result } => {
                self.open("functype");
                self.parts.push(Part::Open("("));
                self.args(params);
                self.close();
                self.exprs([result]);
                self.close();
            }
            Expr::ModType { mods, base } => {
                self.open("type");
                self.mods(mods);
                self.exprs([base]);
                self.close();
            }
            Expr::SomeType(e) => self.node("some", [e]),
            Expr::DynType(e) => self.node("dyn", [e]),
            Expr::InferredType => self.word("auto"),
        }
    }

    fn stmt(&mut self, s: StmtId) {
        let ast = self.ast;
        match ast.stmts[s] {
            Stmt::Error => self.word("<error>"),
            Stmt::Empty => self.word(";"),
            Stmt::Block(items) => {
                self.parts.push(Part::Open("{"));
                self.stmts(ast.items(items).iter().copied());
                self.parts.push(Part::Close("}"));
            }
            Stmt::Expr(e) => self.exprs([e]),
            Stmt::Decl(decls) => self.decls(decls),
            Stmt::If { cond, yes, no } => {
                self.open("if");
                self.exprs([cond]);
                self.stmts([yes]);
                self.stmts(no);
                self.close();
            }
            Stmt::Switch { value, cases } => {
                self.open("switch");
                self.exprs([value]);
                self.cases(cases);
            }
            Stmt::TargetSwitch(cases) => {
                self.open("target_switch");
                self.cases(cases);
            }
            Stmt::StageSwitch(cases) => {
                self.open("stage_switch");
                self.cases(cases);
            }
            Stmt::For {
                init,
                cond,
                step,
                body,
            } => {
                self.open("for");
                match init {
                    Some(s) => self.stmts([s]),
                    None => self.word("_"),
                }
                for part in [cond, step] {
                    match part {
                        Some(e) => self.exprs([e]),
                        None => self.word("_"),
                    }
                }
                self.stmts([body]);
                self.close();
            }
            Stmt::ForIn {
                var,
                sequence,
                body,
            } => {
                self.open("for-in");
                self.name(ast.decls[var].name);
                self.exprs([sequence]);
                self.stmts([body]);
                self.close();
            }
            Stmt::While { cond, body } => {
                self.open("while");
                self.exprs([cond]);
                self.stmts([body]);
                self.close();
            }
            Stmt::DoWhile { body, cond } => {
                self.open("do");
                self.stmts([body]);
                self.exprs([cond]);
                self.close();
            }
            Stmt::Break(label) => self.jump("break", label),
            Stmt::Continue => self.jump("continue", Name::NONE),
            Stmt::Return(value) => self.node("return", value),
            Stmt::Discard => self.node("discard", None),
            Stmt::Defer(s) => {
                self.open("defer");
                self.stmts([s]);
                self.close();
            }
            Stmt::Throw(e) => self.node("throw", [e]),
            Stmt::Catch {
                body,
                param,
                handler,
            } => {
                self.open("catch");
                self.stmts([body]);
                self.parts.extend(param.map(Part::Decl));
                self.stmts([handler]);
                self.close();
            }
            Stmt::Label { name, body } => {
                self.open("label");
                self.name(name);
                self.stmts([body]);
                self.close();
            }
            Stmt::CompileTimeFor {
                name,
                first,
                last,
                body,
            } => {
                self.open("$for");
                self.name(name);
                self.exprs(first);
                self.exprs([last]);
                self.stmts([body]);
                self.close();
            }
            Stmt::GpuForeach {
                device,
                dims,
                param,
                call,
            } => {
                self.open("gpu_foreach");
                self.exprs([device, dims]);
                self.parts.push(Part::Decl(param));
                self.exprs([call]);
                self.close();
            }
            Stmt::IntrinsicAsm(args) => self.node_with("intrinsic_asm", [], args),
            Stmt::RequireCapability(args) => self.node_with("require_capability", [], args),
            Stmt::Attributed { mods, body } => {
                self.open("with");
                self.mods(mods);
                self.stmts([body]);
                self.close();
            }
        }
    }

    fn jump(&mut self, what: &'static str, label: Name) {
        self.open(what);
        if !label.is_none() {
            self.name(label);
        }
        self.close();
    }

    /// The cases of a `switch`, with the parenthesis that closes it.
    fn cases(&mut self, cases: Range<CaseId>) {
        let ast = self.ast;
        for case in ast.cases.slice(cases) {
            self.open("case");
            self.mods(case.mods);
            self.args(case.values);
            if case.default {
                self.word("default");
            }
            self.parts.push(Part::Open("{"));
            self.stmts(ast.items(case.body).iter().copied());
            self.parts.push(Part::Close("}"));
            self.close();
        }
        self.close();
    }

    fn mods(&mut self, mods: Range<ModId>) {
        if mods.is_empty() {
            return;
        }
        self.parts.push(Part::Open("["));
        for m in self.ast.mods.slice(mods) {
            let what = match m.kind {
                ModKind::Word(_) if m.args.is_empty() => {
                    self.name(m.name);
                    continue;
                }
                ModKind::Word(w) => w.text(),
                ModKind::Idle(_) => "idle",
                ModKind::Attribute => "@",
                ModKind::Unread => "unread",
                ModKind::Semantic => ":",
                ModKind::Register => "register",
                ModKind::PackOffset => "packoffset",
                ModKind::BitField => "bits",
                ModKind::PayloadRead => "read",
                ModKind::PayloadWrite => "write",
                ModKind::Layout => "layout",
                ModKind::Library => "library",
            };
            self.open(what);
            if !matches!(m.kind, ModKind::Word(_)) && !m.name.is_none() {
                self.name(m.name);
            }
            let has_number = matches!(
                m.kind,
                ModKind::Semantic | ModKind::Register | ModKind::PackOffset | ModKind::BitField
            );
            if has_number && m.data != Modifier::NO_NUMBER {
                self.parts.push(Part::Text(text!("{}", m.data)));
            }
            self.args(m.args);
            self.close();
        }
        self.parts.push(Part::Close("]"));
    }

    fn decl(&mut self, id: DeclId) {
        let ast = self.ast;
        let d = ast.decls[id];
        self.open(kind(d.kind));
        // These have a name that nobody can write.
        let has_own_name = !matches!(
            d.kind,
            DeclKind::Ctor | DeclKind::Deinit | DeclKind::Subscript
        );
        if has_own_name && !d.name.is_none() {
            self.name(d.name);
        }
        self.mods(d.mods);
        if !d.generics.is_empty() {
            self.parts.push(Part::Open("<"));
            self.decls(d.generics);
            self.parts.push(Part::Close(">"));
        }
        if !d.bases.is_empty() {
            self.word(":");
            self.args(d.bases);
        }
        let is_function = matches!(
            d.kind,
            DeclKind::Func | DeclKind::Ctor | DeclKind::Subscript | DeclKind::FuncExtension
        );
        if is_function || !d.params.is_empty() {
            self.parts.push(Part::Open("("));
            self.decls(d.params);
            self.close();
            if d.ty.is_some() {
                self.word("->");
            }
        }
        self.exprs(d.ty);
        if let Some(e) = d.throws {
            self.word("throws");
            self.exprs([e]);
        }
        if let Some(e) = d.init {
            self.word("=");
            self.exprs([e]);
        }
        for w in ast.wheres.slice(d.wheres) {
            self.open("where");
            if w.optional {
                self.word("optional");
            }
            self.word(match w.kind {
                WhereKind::Conforms => ":",
                WhereKind::Equal => "==",
                WhereKind::Convert => "from",
                WhereKind::ConvertImplicit => "from implicit",
                WhereKind::NonEmpty => "nonempty",
                WhereKind::SameCount => "countof",
                WhereKind::HasDiffInfo => "has_diff_info",
            });
            self.exprs([w.left]);
            self.args(w.right);
            self.close();
        }
        if !d.members.is_empty() {
            self.parts.push(Part::Open("{"));
            self.decls(d.members);
            self.parts.push(Part::Close("}"));
        } else if d.body.is_some() {
            // The body of a function is not read yet, so nobody can say that it is empty.
            self.word("{}");
        }
        self.close();
    }
}

fn kind(kind: DeclKind) -> &'static str {
    match kind {
        DeclKind::Module => "module",
        DeclKind::Scope => "scope",
        DeclKind::Namespace => "namespace",
        DeclKind::Struct => "struct",
        DeclKind::Class => "class",
        DeclKind::Interface => "interface",
        DeclKind::Enum => "enum",
        DeclKind::EnumCase => "case",
        DeclKind::Extension => "extension",
        DeclKind::TypeAlias => "typealias",
        DeclKind::AssocType => "associatedtype",
        DeclKind::Func => "func",
        DeclKind::Ctor => "init",
        DeclKind::Deinit => "deinit",
        DeclKind::Subscript => "subscript",
        DeclKind::Property => "property",
        DeclKind::Get => "accessor",
        DeclKind::Set => "accessor",
        DeclKind::Ref => "accessor",
        DeclKind::Var => "var",
        DeclKind::Let => "let",
        DeclKind::Param => "param",
        DeclKind::CBuffer => "cbuffer",
        DeclKind::TBuffer => "tbuffer",
        DeclKind::Block => "block",
        DeclKind::TypeParam => "type",
        DeclKind::ValueParam => "value",
        DeclKind::TypePackParam => "types",
        DeclKind::ValuePackParam => "values",
        DeclKind::GlobalTypeParam => "type_param",
        DeclKind::GlobalValueParam => "value_param",
        DeclKind::Import => "import",
        DeclKind::Include => "include",
        DeclKind::ModuleName => "module",
        DeclKind::Implementing => "implementing",
        DeclKind::Using => "using",
        DeclKind::RequireCapability => "require_capability",
        DeclKind::Syntax => "syntax",
        DeclKind::Attribute => "attribute",
        DeclKind::FuncExtension => "func_extension",
        DeclKind::Semantic => "semantic",
        DeclKind::Modifiers => "modifiers",
        DeclKind::Other => "constraint",
        DeclKind::Error => "<error>",
    }
}

fn special(what: Special) -> &'static str {
    match what {
        Special::SizeOf => "sizeof",
        Special::AlignOf => "alignof",
        Special::CountOf => "countof",
        Special::First => "first",
        Special::Last => "last",
        Special::TrimFirst => "trim_first",
        Special::TrimLast => "trim_last",
        Special::ShapeConcat => "shape_concat",
        Special::ShapePermute => "shape_permute",
        Special::ShapeSwap => "shape_swap",
        Special::ShapeReduce => "shape_reduce",
        Special::PackBranch => "pack_branch",
        Special::AddressOf => "address_of",
        Special::FloatAsInt => "float_as_int",
        Special::FuncAsType => "func_as_type",
        Special::FuncTypeOf => "functype_of",
        Special::FwdDiff => "fwd_diff",
        Special::BwdDiff => "bwd_diff",
        Special::ApplyForBwd => "apply_for_bwd",
        Special::DispatchKernel => "dispatch_kernel",
    }
}
