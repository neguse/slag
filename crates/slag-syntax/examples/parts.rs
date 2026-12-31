//! Takes programs apart for `tools/mixed.py`, which makes others of what it gets.
//!
//!     parts < <paths, one on each line>
//!
//! Gives a line for each file: its path, and then its parts with a tab in front of each.
//! A part is a letter, its first byte, its end, the number of the function around it or -1, and a word about it.
//!
//! | Letter | Part | Word |
//! |---|---|---|
//! | `e` `t` `a` | an expression, a type, an argument between `<` and `>` | |
//! | `o` | an operator | `unary`, `binary` or `assign` |
//! | `m` | the name of a member | |
//! | `r` | an argument of a call | its place and how many there are, as in `0/2` |
//! | `s` | a statement | `block` for one in braces |
//! | `d` `p` `g` | a declaration, a parameter, a generic parameter | what it declares and its name, as in `Func:main` |
//! | `n` | the name in one of these | the same |
//! | `w` `h` | a modifier, a constraint | |
//!
//! A program with macros, includes or mistakes is left out, because its text does not show what the parser reads.

use slag_base::{Diags, Meter, Name, Names, SourceId, Sources, Span, Stop, Text};
use slag_syntax::{
    Ast, Context, DeclKind, Dialect, Expr, ExprId, Files, Kind, NameClass, Options, Oracle, Stmt,
    parse_body, parse_module, preprocess,
};
use std::collections::{HashMap, HashSet};
use std::fmt::Write;
use std::io::BufRead;

struct NoFiles;

impl Files for NoFiles {
    fn include(
        &mut self,
        _: &str,
        _: bool,
        _: SourceId,
        _: &mut Context,
    ) -> Result<Option<SourceId>, Stop> {
        Ok(None)
    }
    fn identity(&self, source: SourceId) -> u64 {
        source.0.into()
    }
}

/// Names of the library that take arguments between `<` and `>`. Without them, the parser would find comparisons there.
const GENERIC: &str = "Array Optional Ptr vector matrix Buffer StructuredBuffer RWStructuredBuffer ConstantBuffer \
    ParameterBlock Tuple Atomic DescriptorHandle RWBuffer Texture2D RWTexture2D Texture1D Texture3D RWTexture1D \
    RWTexture3D TextureCube Texture2DArray Texture2DMS RWTexture2DArray AppendStructuredBuffer ConsumeStructuredBuffer \
    DifferentialPair DifferentialPtrPair InputPatch OutputPatch TriangleStream LineStream PointStream CoopVec CoopMat \
    NativeRef RasterizerOrderedStructuredBuffer TextureBuffer OutputVertices OutputIndices OutputPrimitives \
    SamplerTexture2D Sampler2D ImmutablePtr Result Func IFunc IMutatingFunc Conditional InlineVector makeTuple \
    bit_cast reinterpret makeOptional diffPair ConstBufferPointer List Dictionary Slice Span";

/// What names mean, as far as the parser asks. The checker is not there to answer.
#[derive(Default)]
struct Known(HashMap<Name, NameClass>);

impl Oracle for Known {
    fn classify(&mut self, name: Name) -> Option<NameClass> {
        self.0.get(&name).copied()
    }
}

/// Whether this is a number, a vector or a matrix of the library, such as `uint16_t3`.
fn is_plain_type(name: &str) -> bool {
    let stem = name.trim_end_matches(|c: char| c.is_ascii_digit() || c == 'x');
    let words = ["int", "uint", "float", "bool", "half", "double", "void"];
    let sized = |s: &str| s.ends_with("_t") && s.starts_with(|c| "iuf".contains(c));
    words.contains(&stem) || sized(stem) || name.starts_with("min16")
}

struct Parts {
    /// Where the text starts among all sources, and its length.
    start: usize,
    len: usize,
    bodies: Vec<Span>,
    seen: HashSet<(char, usize, usize)>,
    line: String,
}

impl Parts {
    fn add(&mut self, letter: char, span: Span, word: &str) {
        let (start, end) = (span.start.0 as usize, span.end.0 as usize);
        // What the parser has added has no text of its own.
        if start < self.start || end > self.start + self.len || start >= end {
            return;
        }
        if self.seen.insert((letter, start, end)) {
            let is_around = |b: &Span| b.start.0 <= span.start.0 && span.end.0 <= b.end.0;
            let body = self.bodies.iter().rposition(is_around);
            let body = body.map_or(-1, |n| n as i32);
            let (start, end) = (start - self.start, end - self.start);
            write!(self.line, "\t{letter} {start} {end} {body} {word}").unwrap();
        }
    }

    fn add_tree(&mut self, ast: &Ast, names: &Names) {
        let types = types_of(ast);
        for (id, e) in ast.exprs.iter() {
            let (span, token) = (ast.expr_spans[id], ast.expr_tokens[id]);
            if matches!(e, Expr::Error | Expr::InferredType) {
                continue;
            }
            self.add(if types.contains(&id) { 't' } else { 'e' }, span, "");
            match e {
                Expr::Unary { .. } => self.add('o', token, "unary"),
                Expr::Binary { .. } => self.add('o', token, "binary"),
                Expr::Assign { .. } => self.add('o', token, "assign"),
                Expr::Member { .. } => self.add('m', token, ""),
                Expr::Call { args, .. } | Expr::Index { args, .. } => {
                    let args = ast.args(*args);
                    for (n, &a) in args.iter().enumerate() {
                        self.add('r', ast.expr_spans[a], &format!("{n}/{}", args.len()));
                    }
                }
                Expr::Generic { args, .. } => {
                    for &a in ast.args(*args) {
                        self.add('a', ast.expr_spans[a], "");
                    }
                }
                _ => {}
            }
        }
        for (id, s) in ast.stmts.iter() {
            let word = if matches!(s, Stmt::Block(_)) {
                "block"
            } else {
                ""
            };
            self.add('s', ast.stmt_spans[id], word);
        }
        for (id, d) in ast.decls.iter() {
            use DeclKind as K;
            let letter = match d.kind {
                K::Module | K::Scope | K::Error => continue,
                K::Param => 'p',
                K::TypeParam | K::ValueParam | K::TypePackParam | K::ValuePackParam => 'g',
                _ => 'd',
            };
            // The words of a part have a space between them.
            let name = names.get(d.name).replace(char::is_whitespace, "_");
            let word = format!("{:?}:{name}", d.kind);
            self.add(letter, d.span, &word);
            if d.name_span != d.span {
                self.add('n', d.name_span, &word);
            }
            for m in ast.mods(id) {
                self.add('w', m.span, "");
            }
        }
        for (_, w) in ast.wheres.iter() {
            self.add('h', w.span, "");
        }
    }
}

/// The expressions at places where only a type can be.
fn types_of(ast: &Ast) -> HashSet<ExprId> {
    let mut found = HashSet::new();
    for (_, d) in ast.decls.iter() {
        found.extend(d.throws);
        if d.kind != DeclKind::Attribute {
            found.extend(d.ty);
        }
        if !matches!(d.kind, DeclKind::RequireCapability | DeclKind::Modifiers) {
            found.extend(ast.args(d.bases));
        }
    }
    for (_, e) in ast.exprs.iter() {
        if let Expr::Cast { ty, .. }
        | Expr::Is { ty, .. }
        | Expr::As { ty, .. }
        | Expr::New { ty, .. } = *e
        {
            found.insert(ty);
        }
    }
    found
}

/// The parts of a program, or nothing if its text does not show them.
fn apart(path: &str, source: &str) -> Option<String> {
    let mut directives = source
        .lines()
        .map(str::trim_start)
        .filter(|l| l.starts_with('#'));
    let is_harmless = |l: &str| {
        ["#pragma", "#version", "#lang"]
            .iter()
            .any(|h| l.starts_with(h))
    };
    if !directives.all(is_harmless) {
        return None;
    }
    let (mut names, mut sources) = (Names::default(), Sources::new());
    let (mut diags, mut meter) = (Diags::default(), Meter::default());
    let file = sources.add_file("test.slang", Text::from(source));
    let mut cx = Context {
        names: &mut names,
        sources: &mut sources,
        diags: &mut diags,
        meter: &mut meter,
    };
    let tokens = preprocess(file, &[], &mut NoFiles, &mut cx).ok()?.tokens;
    let options = Options {
        version: 2025,
        glsl: false,
        hlsl: path.ends_with(".hlsl"),
        library: false,
        experimental: true,
        dialect: Dialect::NONE,
    };
    let ast = parse_module(&tokens, options, &mut cx).ok()?;
    let mut known = Known::default();
    for name in GENERIC.split_whitespace() {
        let class = NameClass {
            is_type: true,
            is_generic: true,
        };
        known.0.insert(cx.names.add(name), class);
    }
    for (_, d) in ast.decls.iter() {
        use DeclKind as K;
        let has_members = matches!(d.kind, K::Struct | K::Class | K::Interface | K::Enum);
        let is_alias = matches!(d.kind, K::TypeAlias | K::AssocType | K::GlobalTypeParam);
        let is_param = matches!(d.kind, K::TypeParam | K::TypePackParam);
        if !matches!(d.kind, K::Param | K::Var | K::Let) {
            let class = NameClass {
                is_type: has_members || is_alias || is_param,
                is_generic: !d.generics.is_empty() || has_members || d.kind == K::Func,
            };
            known.0.insert(d.name, class);
        }
    }
    for (_, t) in tokens.iter() {
        if t.kind == Kind::Ident && is_plain_type(cx.names.get(t.text)) {
            known.0.entry(t.text).or_insert(NameClass {
                is_type: true,
                is_generic: false,
            });
        }
    }
    let mut bodies = Vec::new();
    for (_, d) in ast.decls.iter() {
        use DeclKind as K;
        let is_code = matches!(
            d.kind,
            K::Func | K::Ctor | K::Deinit | K::Get | K::Set | K::Ref | K::FuncExtension
        );
        if let Some(range) = d.body.filter(|_| is_code) {
            // A module decides which version of the language its bodies have.
            let options = Options {
                version: ast.version,
                ..options
            };
            let (tree, _) = parse_body(&tokens, range, options, &mut known, &mut cx).ok()?;
            let all = tokens.slice(range);
            let (start, end) = (all.first()?.loc, all.last()?.span().end);
            bodies.push((Span { start, end }, tree));
        }
    }
    if diags.has_errors() {
        return None;
    }
    let mut parts = Parts {
        start: sources.start_of(file).0 as usize,
        len: source.len(),
        bodies: bodies.iter().map(|b| b.0).collect(),
        seen: HashSet::new(),
        line: path.to_string(),
    };
    parts.add_tree(&ast, &names);
    for (_, tree) in &bodies {
        parts.add_tree(tree, &names);
    }
    Some(parts.line)
}

fn main() {
    for path in std::io::stdin().lock().lines().map_while(Result::ok) {
        // A file that is no text has no parts either.
        if let Ok(source) = std::fs::read_to_string(&path)
            && let Some(line) = apart(&path, &source)
        {
            println!("{line}");
        }
    }
}
