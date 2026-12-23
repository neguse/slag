//! Compares the declarations of the core library with those of upstream.
//!
//! The name and the types of a declaration say which two belong together.
//! Of these, the capabilities that they need are compared.
//!
//! Upstream generates the text of its library, so it is not in its sources as it is.
//! It is what `Session::getCoreLibraryCode`, `getHLSLLibraryCode`, `getGLSLLibraryCode` and `getAutodiffLibraryCode` return.
//! With these texts as `core.slang`, `hlsl.slang`, `glsl.slang` and `diff.slang` in a folder, run
//!
//! ```sh
//! SLAG_UPSTREAM_LIBRARY=<folder> cargo test -p slag-library -- --ignored --nocapture
//! ```

use slag_base::{Diags, Meter, Name, Names, SourceId, Sources, Text};
use slag_ir::{Cap, Need};
use slag_syntax::*;
use std::collections::{BTreeMap, BTreeSet};

/// A declaration, as far as it is compared.
struct Item {
    /// Its name with those of what it stands in, and the types of its parameters. Equal for the same declaration in both libraries.
    signature: String,
    /// The signature without the types.
    name: String,
    need: Need,
    /// The `[require(...)]`s of the declaration itself.
    says: String,
    has_body: bool,
    line: String,
}

struct Reader {
    names: Names,
    sources: Sources,
    diags: Diags,
    meter: Meter,
}

struct NoFiles;

impl Files for NoFiles {
    fn include(
        &mut self,
        _: &str,
        _: bool,
        _: SourceId,
        _: &mut Context,
    ) -> Result<Option<SourceId>, slag_base::Stop> {
        Ok(None)
    }
    fn identity(&self, source: SourceId) -> u64 {
        source.0 as u64
    }
}

fn read(files: &[(String, String)]) -> Vec<Item> {
    let mut r = Reader {
        names: Names::new(),
        sources: Sources::new(),
        diags: Diags::new(),
        meter: Meter::default(),
    };
    let mut out = Vec::new();
    for (name, text) in files {
        let id = r.sources.add_library(name, Text::from(text.as_str()));
        let mut cx = Context {
            names: &mut r.names,
            sources: &mut r.sources,
            diags: &mut r.diags,
            meter: &mut r.meter,
        };
        let options = Options {
            version: 2026,
            glsl: false,
            hlsl: false,
            library: true,
            experimental: true,
        };
        let unit = preprocess(id, &[], &mut NoFiles, &mut cx).unwrap();
        let ast = parse_module(&unit.tokens, options, &mut cx).unwrap();
        let printer = Printer {
            ast: &ast,
            names: &r.names,
            sources: &r.sources,
        };
        let root = ast.root.unwrap();
        printer.members(root, "", &Scope::default(), &Need::default(), &mut out);
    }
    out
}

/// What the names in a type may stand for.
#[derive(Clone, Default)]
struct Scope {
    generic: Vec<Name>,
    aliases: Vec<(Name, ExprId)>,
}

struct Printer<'a> {
    ast: &'a Ast,
    names: &'a Names,
    sources: &'a Sources,
}

impl Printer<'_> {
    fn members(&self, d: DeclId, path: &str, scope: &Scope, around: &Need, out: &mut Vec<Item>) {
        for &m in self.ast.members(self.ast.decls[d].members) {
            self.decl(m, path, scope, around, out);
        }
    }

    fn decl(&self, d: DeclId, path: &str, around: &Scope, outer: &Need, out: &mut Vec<Item>) {
        let decl = &self.ast.decls[d];
        let mut params = around.clone();
        let own = self.ast.members(decl.generics);
        params
            .generic
            .extend(own.iter().map(|&g| self.ast.decls[g].name));
        if decl.kind == DeclKind::Extension {
            for &m in self.ast.members(decl.members) {
                let member = &self.ast.decls[m];
                if let (DeclKind::TypeAlias, Some(ty)) = (member.kind, member.ty) {
                    params.aliases.push((member.name, ty));
                }
            }
        }
        let (own, says) = self.required(d);
        let need = own.and_where_possible(outer);
        let own = match decl.kind {
            DeclKind::Extension => decl.ty.map(|t| self.ty(t, &params, &mut None)),
            DeclKind::Get => Some("get".into()),
            DeclKind::Set => Some("set".into()),
            DeclKind::Ref => Some("ref".into()),
            _ => Some(self.names.get(decl.name).to_string()),
        };
        let name = format!("{path}{}", own.unwrap_or_default());
        let below = format!("{name}.");
        let is_type = matches!(
            decl.kind,
            DeclKind::Struct
                | DeclKind::Class
                | DeclKind::Interface
                | DeclKind::Enum
                | DeclKind::TypeAlias
        );
        let is_function = matches!(
            decl.kind,
            DeclKind::Func
                | DeclKind::Ctor
                | DeclKind::Subscript
                | DeclKind::Property
                | DeclKind::Get
                | DeclKind::Set
                | DeclKind::Ref
        );
        if is_function || is_type && (decl.body.is_some() || decl.kind == DeclKind::TypeAlias) {
            let mut order = Some(Vec::new());
            let types: Vec<String> = self
                .ast
                .members(decl.params)
                .iter()
                .filter(|_| is_function)
                .map(|&p| self.param(p, &params, &mut order))
                .collect();
            let mut types = types.join(", ");
            // Only some name the new value of an accessor.
            if decl.kind == DeclKind::Set {
                types.clear();
            }
            // Some types name themselves in their members.
            let this = path.trim_end_matches('.');
            if this.chars().all(|c| c.is_alphanumeric() || c == '_') {
                types = types.replace("This", this);
            }
            let kind = match decl.kind {
                DeclKind::Subscript | DeclKind::Property => "accessors ",
                _ if is_type => "type ",
                _ => "",
            };
            let place = self.sources.place(decl.name_span.start).unwrap();
            let (path, line) = self.sources.shown(&place);
            out.push(Item {
                signature: format!("{kind}{name}({types})"),
                line: format!("{path}:{line}"),
                name: name.clone(),
                need: need.clone(),
                says,
                has_body: is_function && decl.body.is_some(),
            });
        }
        self.members(d, &below, &params, &need, out);
    }

    /// What the `[require(...)]`s of a declaration say, as the checker reads them.
    fn required(&self, d: DeclId) -> (Need, String) {
        let mut out = Need::default();
        let mut says = String::new();
        for m in self.ast.mods(d) {
            if m.kind != ModKind::Attribute || self.names.get(m.name) != "require" {
                continue;
            }
            let mut one = Need::default();
            let mut names = Vec::new();
            for &e in self.ast.args(m.args) {
                if let Expr::Name(n) = self.ast.exprs[e] {
                    let name = self.names.get(n);
                    names.push(name);
                    let cap = Cap::find(name).unwrap_or_else(|| panic!("no capability '{name}'"));
                    one = one.and(&cap.need());
                }
            }
            out = out.or(&one);
            says += &format!("[require({})]", names.join(", "));
        }
        (out, says)
    }

    fn param(&self, p: DeclId, params: &Scope, order: &mut Option<Vec<Name>>) -> String {
        let decl = &self.ast.decls[p];
        let has = |w| self.ast.has(p, w);
        let pass = match (
            has(Word::InOut),
            has(Word::Out),
            has(Word::In),
            has(Word::Ref),
        ) {
            (true, ..) | (_, true, true, _) => "inout ",
            (_, true, ..) => "out ",
            (.., true) => "ref ",
            _ => "",
        };
        let ty = decl.ty.map(|t| self.ty(t, params, order));
        format!("{pass}{}", ty.unwrap_or_default())
    }

    /// A type, with numbers instead of the names of generic parameters, in the order in which they come.
    ///
    /// Without an order, all of them are called the same.
    fn ty(&self, e: ExprId, params: &Scope, order: &mut Option<Vec<Name>>) -> String {
        let mut list = |r| -> String {
            let all = self.ast.args(r).iter();
            let all: Vec<String> = all.map(|&a| self.ty(a, params, order)).collect();
            all.join(",")
        };
        match self.ast.exprs[e] {
            Expr::Name(n) | Expr::GlobalName(n) if params.generic.contains(&n) => {
                let Some(order) = order else {
                    return "_".into();
                };
                let i = order.iter().position(|&o| o == n);
                let i = i.unwrap_or_else(|| {
                    order.push(n);
                    order.len() - 1
                });
                format!("${i}")
            }
            Expr::Name(n) | Expr::GlobalName(n) => {
                match params.aliases.iter().find(|(name, _)| *name == n) {
                    Some(&(_, ty)) => self.ty(ty, params, order),
                    None => full_name(self.names.get(n)),
                }
            }
            Expr::Int(v, ..) => v.to_string(),
            Expr::Bool(b) => b.to_string(),
            Expr::This | Expr::ThisType => "This".into(),
            Expr::Generic { base, args } => {
                let args = list(args);
                format!("{}<{args}>", self.ty(base, params, order))
            }
            Expr::Index { base, args } => {
                let args = list(args);
                format!("{}[{args}]", self.ty(base, params, order))
            }
            Expr::Call { func, args } => {
                let args = list(args);
                format!("{}({args})", self.ty(func, params, order))
            }
            Expr::Member { base, name, .. } => {
                let base = self.ty(base, params, order);
                format!("{base}.{}", self.names.get(name))
            }
            Expr::Binary { op, left, right } => {
                let left = self.ty(left, params, order);
                format!("{left}{}{}", op.text(), self.ty(right, params, order))
            }
            Expr::Unary { op, arg } => format!("{}{}", op.text(), self.ty(arg, params, order)),
            Expr::Paren(inner) => self.ty(inner, params, order),
            _ => "?".into(),
        }
    }
}

/// The signatures of a method of all textures as if it were declared for each shape by itself.
///
/// Our library has to do that where a location is taken apart.
fn for_each_shape(signature: &str) -> Vec<String> {
    let mut out = Vec::new();
    let shapes = [("1D", 1, 1), ("2D", 2, 2), ("3D", 3, 3), ("Cube", 3, 2)];
    for (shape, dimensions, plane) in shapes {
        for is_array in [0, 1] {
            let count = dimensions + is_array;
            out.push(
                signature
                    .replace(
                        "_Texture<_,_,_,",
                        &format!("_Texture<_,__Shape{shape},{is_array},"),
                    )
                    .replace("$0.dimensions+$1+1", &format!("{}", count + 1))
                    .replace("$0.dimensions+$1", &format!("{count}"))
                    .replace("$0.planeDimensions", &format!("{plane}")),
            );
        }
    }
    out
}

/// One spelling for the types that have several: `float3` is `vector<float,3>`.
fn full_name(name: &str) -> String {
    let base = match name {
        "int32_t" => "int",
        "uint32_t" | "dword" | "UINT" => "uint",
        "float16_t" => "half",
        "float32_t" => "float",
        "float64_t" => "double",
        _ => name,
    };
    let scalars = [
        "bool",
        "int",
        "uint",
        "half",
        "float",
        "double",
        "int8_t",
        "uint8_t",
        "int16_t",
        "uint16_t",
        "int64_t",
        "uint64_t",
        "float16_t",
        "int32_t",
        "uint32_t",
    ];
    for s in scalars {
        let Some(rest) = name.strip_prefix(s) else {
            continue;
        };
        let digit = |c: &str| matches!(c, "1" | "2" | "3" | "4");
        if digit(rest) {
            return format!("vector<{},{rest}>", full_name(s));
        }
        if let Some((n, m)) = rest.split_once('x')
            && digit(n)
            && digit(m)
        {
            return format!("matrix<{},{n},{m}>", full_name(s));
        }
    }
    base.into()
}

/// Declarations that need something else than upstream says, with the reason.
const EXPLAINED: &[(&str, &str)] = &[];

#[test]
#[ignore = "needs the text of upstream's library, see the top of this file"]
fn needs_are_those_of_upstream() {
    let folder = std::env::var("SLAG_UPSTREAM_LIBRARY").expect("SLAG_UPSTREAM_LIBRARY is a folder");
    let theirs = ["core.slang", "hlsl.slang", "glsl.slang", "diff.slang"].map(|name| {
        let path = std::path::Path::new(&folder).join(name);
        (name.to_string(), std::fs::read_to_string(path).unwrap())
    });
    let ours: Vec<_> = slag_library::CORE
        .iter()
        .map(|f| (f.name.to_string(), f.text.to_string()))
        .collect();
    let theirs = read(&theirs);
    let ours = read(&ours);
    let mut by_signature: BTreeMap<String, Vec<&Item>> = BTreeMap::new();
    for i in &theirs {
        let own = i.signature.clone();
        by_signature.entry(own).or_default().push(i);
        if i.signature.contains("_Texture<_,_,_,") {
            for s in for_each_shape(&i.signature) {
                by_signature.entry(s).or_default().push(i);
            }
        }
    }
    let known: BTreeSet<&str> = theirs.iter().map(|i| i.name.as_str()).collect();
    let mut own_by_signature: BTreeMap<&str, Vec<&Item>> = BTreeMap::new();
    for i in &ours {
        own_by_signature.entry(&i.signature).or_default().push(i);
    }
    let alike = |all: &[&Item], need: &Need| all.iter().filter(|p| p.need == *need).count();
    let (mut same, mut inferred, mut wrong, mut alone) = (0, 0, 0, 0);
    for i in &ours {
        let Some(partners) = by_signature.get(&i.signature) else {
            // Names with two underscores are the library's own business.
            let is_own = i.name.split('.').any(|n| n.starts_with("__"));
            if !is_own {
                alone += 1;
                let same_name = known.contains(i.name.as_str());
                let note = if same_name { " (the name exists)" } else { "" };
                println!("alone  {} {}{note}", i.line, i.signature);
            }
            continue;
        };
        // Overloads that differ only in their constraints have the same signature, so each needs a partner of its own.
        let group = &own_by_signature[i.signature.as_str()];
        let found = alike(partners, &i.need);
        if found > 0 && (found >= alike(group, &i.need) || partners.len() < group.len()) {
            same += 1;
            continue;
        }
        if partners.iter().any(|p| p.has_body && p.says.is_empty()) {
            // Upstream's checker takes what these need from their bodies, which are not read here.
            inferred += 1;
            println!("from the body  {} {} {}", i.line, i.signature, i.says);
            continue;
        }
        if EXPLAINED.iter().any(|(s, _)| *s == i.signature) {
            continue;
        }
        wrong += 1;
        println!("wrong  {} {}", i.line, i.signature);
        for p in [i, partners[0]] {
            println!("         {} {} {:?}", p.line, p.says, p.need);
        }
    }
    println!(
        "{same} need the same, {inferred} need what upstream finds in a body, {wrong} need something else, and {alone} have no partner"
    );
    assert_eq!(wrong, 0);
}

#[test]
fn types_have_one_spelling() {
    assert_eq!(full_name("float16_t3x4"), "matrix<half,3,4>");
    assert_eq!(full_name("uint8_t2"), "vector<uint8_t,2>");
    assert_eq!(full_name("uint32_t"), "uint");
    assert_eq!(full_name("Texture2D"), "Texture2D");
}
