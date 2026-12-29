//! Work graphs: the attributes with which a function says that it is a node, and what its launch mode asks of it.
//!
//! The module `experimental.workgraph` declares these attributes with `attribute_syntax`, so a program has them only after the import.
//! What they mean is in the compiler, which knows them by the class that such a declaration names.

use crate::check::Fx;
use crate::entry::EntryPoint;
use crate::world::*;
use slag_base::{Diag, List, Name, Span, Text, text};
use slag_ir::{Grid, Launch, Node, NodeId, NodeKind, Op, Port, Scalar, Stage, Sym, TermId};
use slag_syntax::{Ast, DeclId, DeclKind, Expr, ModKind, Modifier, attribute_key, token};

/// What an attribute is about.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum About {
    Launch,
    Grid,
    /// The largest grid that a record may ask for.
    Limit,
    MaxRecords,
    Id,
    ProgramEntry,
    ArraySize,
    Sparse,
}

const CLASSES: [(&str, About); 8] = [
    ("NodeLaunchAttribute", About::Launch),
    ("NodeDispatchGridAttribute", About::Grid),
    ("NodeMaxDispatchGridAttribute", About::Limit),
    ("MaxRecordsAttribute", About::MaxRecords),
    ("NodeIDAttribute", About::Id),
    ("NodeIsProgramEntryAttribute", About::ProgramEntry),
    ("NodeArraySizeAttribute", About::ArraySize),
    ("AllowSparseNodesAttribute", About::Sparse),
];

/// How a program gets the attributes.
pub(crate) const IMPORT: &str =
    "write 'import experimental.workgraph;' at the start of the file, which declares it";

/// Whether an attribute with this name is one of work graphs.
pub(crate) fn is_attribute(name: &str) -> bool {
    let mut names = CLASSES.iter().filter_map(|c| c.0.strip_suffix("Attribute"));
    names.any(|n| n == name)
}

/// The attribute that every node has.
const LAUNCH: &str = "NodeLaunch";

/// An argument of an attribute.
#[derive(Clone, Copy, Debug)]
enum Given {
    Text(Name),
    Number(u32),
}

/// An attribute without a mistake in it.
#[derive(Clone, Debug)]
struct Worded {
    about: About,
    given: List<Given>,
    modifier: Modifier,
}

impl Worded {
    fn number(&self, k: usize) -> u32 {
        match self.given.get(k) {
            Some(Given::Number(n)) => *n,
            _ => 0,
        }
    }
    fn id(&self) -> Option<NodeId> {
        match self.given.first() {
            Some(&Given::Text(name)) => Some(NodeId {
                name,
                index: self.number(1),
            }),
            _ => None,
        }
    }
}

/// The word by which the compiler knows a type of work graphs starts with this.
const MAGIC: &str = "node ";

/// What stands before a type in upstream's module instead.
const INTRINSIC_TYPE: &str = "__intrinsic_type";

/// The word with which upstream's module names an instruction.
const INTRINSIC_OP: &str = "__intrinsic_op";

/// The instructions that upstream's module names, with the ones that do the same here.
///
/// The last two turn flags into the names that HLSL has for them. Here the emitter does that, and they give the number.
const INSTRUCTIONS: [(&str, Op); 3] = [
    ("nodeOutputRecordGetElementPtr", Op::NodeRecord),
    ("getEnumBarrierMemoryTypeFlags", Op::Cast),
    ("getEnumBarrierSemanticFlags", Op::Cast),
];

/// The code of HLSL that methods in upstream's module consist of, with the instructions that do the same.
const METHODS: [(&str, Op, u32); 10] = [
    (".Get", Op::NodeRecord, 0),
    (".Count", Op::NodeCount, 0),
    (".operator[]", Op::NodeElem, 0),
    (".IsValid", Op::NodeIsValid, 0),
    (".GetThreadNodeOutputRecords", Op::NodeAllocate, 0),
    (".GetGroupNodeOutputRecords", Op::NodeAllocate, 0),
    (".ThreadIncrementOutputCount", Op::NodeIncrement, 0),
    (".GroupIncrementOutputCount", Op::NodeIncrement, 1),
    (".OutputComplete", Op::NodeComplete, 0),
    ("Barrier", Op::MemoryBarrier, 0),
];

/// The function of upstream's module around the last of them. Names that start like this are not for programs.
const BARRIER: &str = "__Barrier_hlsl";

/// The name of the class after the colon of `attribute_syntax`.
fn class_of(ast: &Ast, d: DeclId) -> Name {
    match ast.decls[d].ty.map(|e| ast.exprs[e]) {
        Some(Expr::Name(n)) => n,
        _ => Name::NONE,
    }
}

impl Fx<'_> {
    /// Checks an attribute that is not built into the language: one that a module declares, or a struct of the program.
    ///
    /// `here` says what it stands at in the terms of the attributes that are built in, in case one of them is meant.
    pub(crate) fn other_attribute(
        &mut self,
        kind: Option<DeclKind>,
        here: u16,
        m: &Modifier,
        place: Span,
    ) -> Res<()> {
        match self.declared_attribute(m.name)? {
            Some(s) => {
                if self.notes() {
                    self.note_struct(s, place)?;
                }
                self.check_declared_attribute(s, kind, m, place);
            }
            None => _ = self.own_attribute(kind, here, m, place)?,
        }
        Ok(())
    }
    /// The attribute with this name that a module declares and the scope can see.
    fn declared_attribute(&mut self, name: Name) -> Res<Option<Sym>> {
        let key = attribute_key(self.w.name(name));
        let key = self.w.names.add(&key);
        let Err(found) = self.lookup(key, Span::NONE)? else {
            return Ok(None);
        };
        Ok(found.first().map(|c| c.sym))
    }
    /// Checks where such an attribute stands and how many arguments it has. `place` is that of its name.
    fn check_declared_attribute(
        &mut self,
        s: Sym,
        kind: Option<DeclKind>,
        m: &Modifier,
        place: Span,
    ) {
        if let Some(d) = self.misplaced(s, kind, m, place) {
            self.report(d);
        }
    }
    /// What the class of a declared attribute means.
    fn about(&self, s: Sym) -> Option<About> {
        let class = class_of(&self.w.ast_of(s), self.w.syms[s].decl);
        let class = self.w.name(class);
        CLASSES.iter().find(|c| c.0 == class).map(|c| c.1)
    }
    /// Why an attribute cannot stand where it does or as it does.
    fn misplaced(&self, s: Sym, kind: Option<DeclKind>, m: &Modifier, place: Span) -> Option<Diag> {
        let (theirs, d) = (self.w.ast_of(s), self.w.syms[s].decl);
        let (name, declared) = (self.w.name(m.name), self.w.syms[s].span);
        let params = theirs.members(theirs.decls[d].params);
        let (given, most) = (m.args.len(), params.len());
        let least = params.iter().filter(|&&p| theirs.decls[p].init.is_none());
        if given < least.count() || given > most {
            let s = if most == 1 { "" } else { "s" };
            let what = text!("'[{name}]' takes {most} argument{s}, and not {given}");
            return Some(
                Diag::error(31001, place, what)
                    .label(declared, "the attribute is declared here")
                    .help("write a value for each parameter of the attribute"),
            );
        }
        let mut targets = theirs.mods(d).iter().flat_map(|t| {
            let is_target =
                t.kind == ModKind::Library && self.w.name(t.name) == "__attributeTarget";
            let args = if is_target { theirs.args(t.args) } else { &[] };
            args.iter().filter_map(|&e| match theirs.exprs[e] {
                Expr::Name(n) => Some(self.w.name(n)),
                _ => None,
            })
        });
        let wanted = match kind {
            Some(DeclKind::Func) => "FuncDecl",
            Some(DeclKind::Param) => "ParamDecl",
            _ => "",
        };
        if !targets.any(|t| t == wanted) {
            return Some(
                Diag::error(31002, place, text!("'[{name}]' has no meaning here"))
                    .label(declared, "the attribute is declared here")
                    .help("write it before a function that is a node or before one of its parameters, or remove it"),
            );
        }
        if self.about(s).is_some() {
            return None;
        }
        let class = self.w.name(class_of(&theirs, d));
        let d = Diag::unsupported(
            place,
            text!("an attribute of the class '{class}'"),
            "leave the attribute out",
        );
        Some(d.label(declared, "the attribute is declared here"))
    }
    /// The values in an attribute of work graphs. `None` for other attributes, and for one with a mistake.
    ///
    /// Mistakes of [`Fx::check_declared_attribute`] are not reported again.
    fn worded(&mut self, kind: DeclKind, m: &Modifier) -> Res<Option<Worded>> {
        let Some(s) = self.declared_attribute(m.name)? else {
            return Ok(None);
        };
        let Some(about) = self.about(s) else {
            return Ok(None);
        };
        if self.misplaced(s, Some(kind), m, Span::NONE).is_some() {
            return Ok(None);
        }
        let (theirs, d) = (self.w.ast_of(s), self.w.syms[s].decl);
        let ast = self.ast.clone();
        let args = ast.args(m.args);
        let name = Text::from(self.w.name(m.name));
        let int = TermId::scalar(Scalar::I32);
        let (mut given, mut is_right) = (List::new(), true);
        for (k, &p) in theirs.members(theirs.decls[d].params).iter().enumerate() {
            let wants_text = matches!(theirs.decls[p].ty.map(|e| theirs.exprs[e]),
                Some(Expr::Name(n)) if self.w.name(n) == "String");
            let Some(&e) = args.get(k) else {
                let Some(init) = theirs.decls[p].init else {
                    continue;
                };
                let v = Fx::for_decl(self.w, s)?.constant(init, int)?;
                given.push(Given::Number(self.w.terms.as_int(v).unwrap_or(0) as u32));
                continue;
            };
            if wants_text {
                match ast.exprs[e] {
                    Expr::Str(n) => given.push(Given::Text(n)),
                    _ => {
                        let at = ast.expr_tokens[e];
                        let d = Diag::error(33071, at, text!("'[{name}]' takes a text"));
                        self.report(d.help("write it in quotes"));
                        is_right = false;
                    }
                }
                continue;
            }
            let v = self.constant(e, int)?;
            match self.w.terms.as_int(v) {
                Some(n) => given.push(Given::Number(n as u32)),
                None => {
                    if !v.is_error() {
                        self.not_known_here(39999, e, v, "a number that the graph uses");
                    }
                    is_right = false;
                }
            }
        }
        Ok(is_right.then_some(Worded {
            about,
            given,
            modifier: *m,
        }))
    }
}

impl World {
    /// The names of the attributes that a module and those it imports declare.
    pub fn declared_attributes(&mut self, m: ModuleId) -> List<Text> {
        let root = self.modules[m].root;
        let mut out: List<Text> = List::new();
        for scope in core::iter::once(root).chain(self.continued(root)) {
            for name in self.names_in(scope) {
                let name = self.name(name).strip_prefix('[');
                if let Some(name) = name.and_then(|n| n.strip_suffix(']'))
                    && !out.iter().any(|n| **n == *name)
                {
                    out.push(text!("{name}"));
                }
            }
        }
        out
    }
    /// The name in parentheses after a word of the library, such as `__intrinsic_type(NodeOutput)`.
    pub(crate) fn named_by<'a>(&'a self, ast: &Ast, m: &Modifier, word: &str) -> Option<&'a str> {
        let &[e] = ast.args(m.args) else { return None };
        match ast.exprs[e] {
            Expr::Name(n) if m.kind == ModKind::Library && self.name(m.name) == word => {
                Some(self.name(n))
            }
            _ => None,
        }
    }
    /// Whether a word of the library is one that upstream's module needs, and that [`World::node_marks`] understands.
    pub(crate) fn is_node_mark(&self, ast: &Ast, m: &Modifier) -> bool {
        let ty = self.named_by(ast, m, INTRINSIC_TYPE);
        ty.is_some_and(|n| NodeKind::from_name(n).is_some())
            || self.named_instruction_of_nodes(ast, m).is_some()
    }
    fn named_instruction_of_nodes(&self, ast: &Ast, m: &Modifier) -> Option<Op> {
        let name = self.named_by(ast, m, INTRINSIC_OP)?;
        INSTRUCTIONS.iter().find(|i| i.0 == name).map(|i| i.1)
    }
    /// Notes what a declaration of upstream's module `workgraph` is, so that it means the same as one of the library's own module.
    pub(crate) fn node_marks(&mut self, ast: &Ast, d: DeclId, s: Sym) {
        let mut mods = ast.mods(d).iter();
        let found = match self.kind(s) {
            Kind::Struct => {
                let mut types = mods.filter_map(|m| self.named_by(ast, m, INTRINSIC_TYPE));
                if let Some(k) = types.find_map(NodeKind::from_name) {
                    let word = text!("{MAGIC}{}", k.name());
                    let word = self.names.add(&word);
                    self.magic.insert(s, word);
                }
                return;
            }
            Kind::Func | Kind::RefGet => {
                let named = mods.find_map(|m| self.named_instruction_of_nodes(ast, m));
                named
                    .map(|op| (op, 0))
                    .or_else(|| self.method_of_nodes(ast, d, s))
            }
            _ => return,
        };
        if let Some(op) = found {
            self.ops.insert(s, op);
        }
    }
    /// The instruction for a function whose body is only the name of a method of HLSL.
    fn method_of_nodes(&self, ast: &Ast, d: DeclId, s: Sym) -> Option<(Op, u32)> {
        let is_barrier = self.sym_name(s) == BARRIER;
        let around = self.magic.get(&self.syms[s].parent);
        if !is_barrier && !around.is_some_and(|&m| self.name(m).starts_with(MAGIC)) {
            return None;
        }
        let tokens = &self.units[self.syms[s].unit].tokens;
        let body = tokens.slice(ast.decls[d].body?);
        let mut texts = body.windows(2).filter(|t| {
            t[0].kind == token::Kind::Ident
                && t[1].kind == token::Kind::Str
                && self.name(t[0].text) == "__intrinsic_asm"
        });
        let text = self.name(texts.next()?[1].text).trim_matches('"');
        if texts.next().is_some() {
            return None;
        }
        let all = METHODS.iter();
        let mut fitting = all.filter(|m| m.0 == text && m.0.starts_with('.') != is_barrier);
        fitting.next().map(|m| (m.1, m.2))
    }
    /// The attributes of work graphs before a function `s`, or before one of its parameters.
    fn node_words(&mut self, s: Sym, d: DeclId, is_quiet: bool) -> Res<List<Worded>> {
        let ast = self.ast_of(s);
        let mut out = List::new();
        for m in ast.mods(d) {
            let is_known = crate::attributes::is_built_in(self.name(m.name));
            if m.kind != ModKind::Attribute || is_known {
                continue;
            }
            let found = self.fact(|w| {
                let mut fx = Fx::for_decl(w, s)?;
                fx.quiet = is_quiet;
                fx.worded(ast.decls[d].kind, m)
            })?;
            out.extend(found);
        }
        Ok(out)
    }
    /// Whether [`World::check_node_words`] reports an attribute of this function or of a parameter.
    pub(crate) fn has_wrong_node_words(&mut self, s: Sym) -> Res<bool> {
        let (ast, d) = (self.ast_of(s), self.syms[s].decl);
        let params = ast.members(ast.decls[d].params).iter().copied();
        for d in core::iter::once(d).chain(params) {
            let marks = ast.mods(d).iter();
            let marks = marks.filter(|m| m.kind == ModKind::Attribute);
            let mut known = 0;
            for m in marks {
                let is_ours = self.fact(|w| {
                    let mut fx = Fx::for_decl(w, s)?;
                    let found = fx.declared_attribute(m.name)?;
                    Ok(found.is_some_and(|s| fx.about(s).is_some()))
                })?;
                known += is_ours as usize;
            }
            if self.node_words(s, d, true)?.len() < known {
                return Ok(true);
            }
        }
        Ok(false)
    }
    /// Checks these attributes before a function and its parameters.
    pub(crate) fn check_node_words(&mut self, s: Sym, ast: &Ast, d: DeclId) -> Res<()> {
        let params = ast.members(ast.decls[d].params).iter().copied();
        for d in core::iter::once(d).chain(params) {
            let words = self.node_words(s, d, false)?;
            for (k, w) in words.iter().enumerate() {
                let group = |a: About| if a == About::Limit { About::Grid } else { a };
                let mut before = words[..k].iter();
                if let Some(other) = before.find(|o| group(o.about) == group(w.about)) {
                    self.report_both(&other.modifier, &w.modifier);
                }
                if w.about == About::Launch && self.launch(w).is_none() {
                    let what = text!("a node cannot start in the way that '[{LAUNCH}]' names");
                    let help = "write 'broadcasting', 'coalescing' or 'thread'";
                    let d = Diag::error(31113, self.mark_span(&w.modifier), what);
                    self.diags.push(d.help(help));
                }
            }
        }
        Ok(())
    }
    /// The launch mode, whose name can have large and small letters.
    fn launch(&self, w: &Worded) -> Option<Launch> {
        let Some(&Given::Text(name)) = w.given.first() else {
            return None;
        };
        let name = self.name(name);
        let mut all = Launch::ALL.iter();
        all.find(|l| l.name().eq_ignore_ascii_case(name)).copied()
    }
    /// What a function says about itself as a node. `None` when it does not say how records start it, which has been reported.
    pub fn node_of(&mut self, s: Sym) -> Res<Option<Node>> {
        let mut launch = None;
        let mut out = Node {
            launch: Launch::Broadcasting,
            grid: None,
            id: None,
            is_program_entry: false,
            max_records: None,
        };
        for w in self.node_words(s, self.syms[s].decl, true)? {
            match w.about {
                About::Launch => launch = self.launch(&w),
                About::Grid | About::Limit => {
                    out.grid = Some(Grid {
                        size: [w.number(0), w.number(1), w.number(2)],
                        is_limit: w.about == About::Limit,
                    })
                }
                About::MaxRecords => out.max_records = Some(w.number(0)),
                About::Id => out.id = w.id(),
                About::ProgramEntry => out.is_program_entry = true,
                About::ArraySize | About::Sparse => {}
            }
        }
        Ok(launch.map(|launch| Node { launch, ..out }))
    }
    /// What a parameter of the function `s` says about the records that go through it.
    pub fn port_of(&mut self, s: Sym, param: DeclId) -> Res<Port> {
        let mut out = Port::default();
        for w in self.node_words(s, param, true)? {
            match w.about {
                About::MaxRecords => out.max_records = Some(w.number(0)),
                About::Id => out.id = w.id(),
                About::ArraySize => out.array_size = Some(w.number(0)),
                About::Sparse => out.is_sparse = true,
                _ => {}
            }
        }
        Ok(out)
    }
    /// What a type of work graphs stands for.
    pub fn node_kind(&self, t: TermId) -> Option<NodeKind> {
        NodeKind::from_name(self.magic_of(t).strip_prefix(MAGIC)?)
    }
    /// Reports what the launch mode of a node does not go with, and parameters that say something their type cannot.
    pub(crate) fn check_node(&mut self, e: EntryPoint, s: Sym, sig: &Sig) -> Res<()> {
        let (ast, d) = (self.ast_of(s), self.syms[s].decl);
        for p in &sig.params {
            let Some(param) = p.decl else { continue };
            let is_array = self.node_kind(p.ty).is_some_and(|k| k.elem().is_some());
            if is_array || p.ty.is_error() || ast.mods(param).is_empty() {
                continue;
            }
            let words = self.node_words(s, param, true)?;
            if let Some(w) = words.iter().find(|w| w.about == About::Sparse) {
                let at = self.mark_span(&w.modifier);
                let what = "only an array of nodes can have some that are missing in the graph";
                let help = "remove the attribute, or write 'NodeOutputArray<T>' or 'EmptyNodeOutputArray' as the type";
                let d = Diag::error(31118, at, what);
                self.diags
                    .push(d.label(p.span, "this is no such array").help(help));
            }
        }
        if e.stage != Stage::Node {
            return Ok(());
        }
        let (span, name) = (self.syms[s].span, Text::from(self.sym_name(s)));
        // One with a mistake, and one that is unknown because the import is missing, have been reported.
        let mut attributes = ast.mods(d).iter();
        let is_marked =
            attributes.any(|m| m.kind == ModKind::Attribute && self.name(m.name) == LAUNCH);
        if !is_marked {
            let what = text!("the node '{name}' does not say how records start it");
            self.diags.push(Diag::error(31127, span, what).help(
                "write '[NodeLaunch(\"broadcasting\")]' before it, or 'coalescing' or 'thread' instead of 'broadcasting'",
            ));
        }
        let node = self.node_of(s)?;
        let threads = ast.attr(d, self.attrs.numthreads);
        let launch = node.map(|n| n.launch);
        match (launch, threads) {
            (Some(Launch::Thread), Some(m)) => {
                let what = text!("a record starts one thread of the node '{name}', and no group");
                let d = Diag::error(31119, self.mark_span(m), what);
                self.diags
                    .push(d.help("remove '[numthreads]', or choose another launch mode"));
            }
            (Some(Launch::Thread), None) => {}
            (None, None) if is_marked => {}
            (_, None) if self.local_size(s, 0)?.is_none() => {
                let what = text!("the node '{name}' does not say how many threads a group has");
                let d = Diag::error(31128, span, what);
                self.diags
                    .push(d.help("write '[numthreads(X, Y, Z)]' before it"));
            }
            _ => {}
        }
        if node.is_some_and(|n| n.grid.is_some() && n.launch != Launch::Broadcasting) {
            let what = text!("only a broadcasting node has a grid, and '{name}' is none");
            let d = Diag::error(31115, span, what);
            self.diags.push(d.help(
                "remove '[NodeDispatchGrid]' or '[NodeMaxDispatchGrid]', or write '[NodeLaunch(\"broadcasting\")]'",
            ));
        }
        Ok(())
    }
}
