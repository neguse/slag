//! Reads a library into a list of what it declares, with every type in one spelling.

use slag_base::{Diags, Meter, Name, Names, SourceId, Sources, Text};
use slag_ir::{Cap, Need};
use slag_syntax::*;
use std::collections::{BTreeMap, BTreeSet};
use std::fmt;

/// A type or a number. The generic parameters of a declaration are numbered from the outermost one.
#[derive(Clone, PartialEq, Eq, PartialOrd, Ord, Hash, Debug)]
pub enum Term {
    Param(usize),
    /// A name with its arguments. A member is written `.name` and has what it belongs to as its argument.
    Is(String, Vec<Term>),
}

pub fn atom(name: &str) -> Term {
    Term::Is(name.into(), Vec::new())
}

impl Term {
    pub fn with(&self, values: &[Option<Term>]) -> Term {
        match self {
            Term::Param(i) => match values.get(*i) {
                Some(Some(t)) => t.clone(),
                _ => self.clone(),
            },
            Term::Is(name, args) => {
                Term::Is(name.clone(), args.iter().map(|a| a.with(values)).collect())
            }
        }
    }
    pub fn number(&self) -> Option<i64> {
        match self {
            Term::Is(name, args) if args.is_empty() => name.parse().ok(),
            _ => None,
        }
    }
    pub fn mentions(&self, param: usize) -> bool {
        match self {
            Term::Param(i) => *i == param,
            Term::Is(_, args) => args.iter().any(|a| a.mentions(param)),
        }
    }
}

/// A generic parameter.
#[derive(Clone, Debug)]
pub struct Generic {
    pub name: String,
    /// The type of a value.
    pub ty: Option<Term>,
    pub default: Option<Term>,
}

#[derive(Clone, Debug)]
pub struct Param {
    pub pass: &'static str,
    pub ty: Term,
    pub default: Option<Term>,
}

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Debug)]
pub enum Kind {
    Function,
    /// An accessor of a subscript or a property, whose name ends with `get`, `set` or `ref`.
    Accessor,
    Type,
    Alias,
    Associated,
    Case,
    Field,
    /// That a type fulfils an interface. The type is the owner, and the interface the result.
    Conformance,
    /// `syntax`, `attribute_syntax`, `semantic`, and what else speaks to the checker.
    Word,
}

#[derive(Clone, Debug)]
pub struct Item {
    pub kind: Kind,
    pub owner: Option<Term>,
    pub name: String,
    pub generics: Vec<Generic>,
    /// How many of the generic parameters belong to what it stands in.
    pub outer: usize,
    /// Which parameters, or what is made of them, fulfil which interfaces.
    pub bounds: Vec<(Term, Term)>,
    /// All other constraints.
    pub wheres: Vec<Term>,
    pub params: Vec<Param>,
    pub result: Option<Term>,
    /// Attributes and modifiers that change what a program means.
    pub marks: BTreeMap<&'static str, String>,
    pub need: Need,
    /// The `[require(...)]`s of the declaration itself.
    pub says: String,
    pub has_body: bool,
    pub place: String,
}

/// What a type or an extension says about a name of its own: `typealias Element = T;` or `static const int size = 3;`.
#[derive(Clone, Debug)]
pub struct Fact {
    pub generics: usize,
    pub bounds: Vec<(Term, Term)>,
    pub owner: Term,
    pub name: String,
    pub value: Term,
}

#[derive(Default)]
pub struct Library {
    pub items: Vec<Item>,
    pub facts: Vec<Fact>,
    /// The functions whose derivatives other functions give, as those describe them.
    pub derived: Vec<Item>,
}

/// What the checker calls the kind of syntax that an attribute can stand at.
fn place(class: &str) -> &'static str {
    match class {
        "FuncDecl" => "a function",
        "FunctionDeclBase" => "a function, a constructor or an accessor",
        "VarDeclBase" => "a variable, a field or a parameter",
        "ParamDecl" => "a parameter",
        "StructDecl" => "a struct",
        "EnumDecl" => "an enum",
        "InterfaceDecl" => "an interface",
        "AggTypeDecl" => "a type",
        "ModuleDecl" => "the declaration of the module",
        "DeclBase" | "Decl" => "a declaration",
        "LoopStmt" => "a loop",
        "IfStmt" => "'if'",
        "SwitchStmt" => "'switch'",
        _ => panic!("no place is called '{class}'"),
    }
}

fn attribute(name: &str, least: usize, most: usize, places: Vec<&str>) -> String {
    let places = places.join(" or ");
    format!("attribute [{name}] with {least} to {most} arguments at {places}")
}

/// The attributes that the checker knows, as if the library declared them.
pub fn attributes() -> Vec<Item> {
    let known = slag_sema::attributes::attributes();
    known
        .map(|(name, least, most, places)| Item {
            kind: Kind::Word,
            owner: None,
            name: attribute(name, least.into(), most.into(), places.to_vec()),
            generics: Vec::new(),
            outer: 0,
            bounds: Vec::new(),
            wheres: Vec::new(),
            params: Vec::new(),
            result: None,
            marks: BTreeMap::new(),
            need: Need::default(),
            says: String::new(),
            has_body: false,
            place: "attributes.rs".into(),
        })
        .collect()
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

pub fn read(files: &[(String, String)]) -> Library {
    read_files(&[], files, Open::All)
}

/// Reads a module, of which other modules see only what is `public`.
pub fn read_module(files: &[(String, String)], open: Open) -> Library {
    read_files(&[], files, open)
}

/// Which declarations other modules see when nothing is said about it.
#[derive(Clone, Copy, PartialEq)]
pub enum Open {
    All,
    /// The members of what they see.
    /// This is the rule since the version 2026 of the language.
    Members,
    /// None.
    /// This is the rule of older versions.
    Nothing,
}

/// Reads a module that uses the declarations of `around`. Those come out with a mark, so that they can be partners without being compared themselves.
pub fn read_inside(around: &[(String, String)], files: &[(String, String)]) -> Library {
    read_files(around, files, Open::All)
}

fn read_files(around: &[(String, String)], files: &[(String, String)], open: Open) -> Library {
    let (mut names, mut sources) = (Names::new(), Sources::new());
    let (mut diags, mut meter) = (Diags::new(), Meter::unlimited());
    let mut trees = Vec::new();
    for (name, text) in around.iter().chain(files) {
        let id = sources.add_library(name, Text::from(text.as_str()));
        let mut cx = Context {
            names: &mut names,
            sources: &mut sources,
            diags: &mut diags,
            meter: &mut meter,
        };
        let options = Options {
            version: 2026,
            glsl: false,
            hlsl: false,
            library: true,
            experimental: true,
            dialect: Dialect::NONE,
        };
        let unit = preprocess(id, &[], &mut NoFiles, &mut cx).unwrap();
        trees.push(parse_module(&unit.tokens, options, &mut cx).unwrap());
    }
    let mut global = BTreeMap::new();
    let mut placed = BTreeSet::new();
    for tree in &trees {
        for &d in tree.members(tree.decls[tree.root.unwrap()].members) {
            let decl = &tree.decls[d];
            if decl.kind == DeclKind::Namespace {
                for &m in tree.members(decl.members) {
                    let kind = tree.decls[m].kind;
                    if matches!(
                        kind,
                        DeclKind::Struct | DeclKind::Interface | DeclKind::Enum
                    ) {
                        let (space, name) = (names.get(decl.name), names.get(tree.decls[m].name));
                        placed.insert(format!("{space}::{name}"));
                    }
                }
            }
            let is_type = match decl.kind {
                DeclKind::Struct | DeclKind::Class | DeclKind::Interface | DeclKind::Enum => {
                    decl.body.is_some()
                }
                DeclKind::TypeAlias => true,
                _ => false,
            };
            if is_type {
                global.insert(names.get(decl.name).to_string(), (tree, d));
            }
        }
    }
    let mut out = Library::default();
    for (i, tree) in trees.iter().enumerate() {
        let reader = Reader {
            tree,
            names: &names,
            sources: &sources,
            global: &global,
            placed: &placed,
            space: "",
            open,
        };
        let first = out.items.len();
        let root = tree.root.unwrap();
        reader.members(root, &Around::default(), &mut out);
        if i < around.len() {
            for item in &mut out.items[first..] {
                item.marks.insert("around", String::new());
            }
        }
    }
    out
}

/// What a declaration stands in.
#[derive(Clone, Default)]
struct Around {
    path: String,
    owner: Option<Term>,
    generics: Vec<Generic>,
    bounds: Vec<(Term, Term)>,
    wheres: Vec<Term>,
    names: Meanings,
    need: Need,
    /// The kind of the type or extension around it.
    kind: Option<DeclKind>,
    is_hidden: bool,
}

/// What names stand for: generic parameters, aliases and associated types.
type Meanings = Vec<(String, Term)>;

struct Reader<'a> {
    tree: &'a Ast,
    names: &'a Names,
    sources: &'a Sources,
    global: &'a BTreeMap<String, (&'a Ast, DeclId)>,
    /// The full names of the types in namespaces.
    placed: &'a BTreeSet<String>,
    /// The namespace around what is read, whose types can be written without its name.
    space: &'a str,
    open: Open,
}

impl Reader<'_> {
    fn text(&self, n: Name) -> String {
        self.names.get(n).to_string()
    }
    fn at<'b>(&'b self, tree: &'b Ast) -> Reader<'b> {
        Reader {
            tree,
            names: self.names,
            sources: self.sources,
            global: self.global,
            placed: self.placed,
            space: self.space,
            open: self.open,
        }
    }

    fn members(&self, d: DeclId, around: &Around, out: &mut Library) {
        for &m in self.tree.members(self.tree.decls[d].members) {
            self.decl(m, around, out);
        }
    }

    /// Enters the generic parameters of a declaration and its constraints.
    fn enter(&self, d: DeclId, inside: &mut Around) {
        let decl = &self.tree.decls[d];
        for &g in self.tree.members(decl.generics) {
            let own = &self.tree.decls[g];
            let is_pack = matches!(own.kind, DeclKind::TypePackParam | DeclKind::ValuePackParam);
            let param = Term::Param(inside.generics.len());
            let named = match is_pack {
                true => Term::Is("pack".into(), vec![param.clone()]),
                false => param.clone(),
            };
            let is_value = matches!(own.kind, DeclKind::ValueParam | DeclKind::ValuePackParam);
            let generic = Generic {
                name: self.text(own.name),
                ty: own
                    .ty
                    .filter(|_| is_value)
                    .map(|t| self.term(t, &inside.names)),
                default: own.init.map(|t| self.term(t, &inside.names)),
            };
            inside.generics.push(generic);
            inside.names.push((self.text(own.name), named));
        }
        // A constraint may speak of a parameter that comes later.
        let first = inside.generics.len() - decl.generics.len();
        for (i, &g) in self.tree.members(decl.generics).iter().enumerate() {
            for &b in self.tree.args(self.tree.decls[g].bases) {
                let interface = self.term(b, &inside.names);
                self.bound(Term::Param(first + i), interface, inside);
            }
        }
        self.constraints(decl.wheres, inside);
    }

    fn constraints(&self, wheres: slag_base::Range<WhereId>, inside: &mut Around) {
        for w in self.tree.wheres.slice(wheres) {
            let left = self.term(w.left, &inside.names);
            let right: Vec<Term> = self
                .tree
                .args(w.right)
                .iter()
                .map(|&r| self.term(r, &inside.names))
                .collect();
            if w.kind == WhereKind::Conforms && !w.optional {
                for r in right {
                    self.bound(left.clone(), r, inside);
                }
                continue;
            }
            let optional = if w.optional { "optional " } else { "" };
            let mut all = vec![left];
            all.extend(right);
            let name = format!("{optional}{:?}", w.kind);
            inside.wheres.push(Term::Is(name, all));
        }
    }

    fn bound(&self, left: Term, interface: Term, inside: &mut Around) {
        match interface {
            Term::Is(name, args) if name == "&" => {
                for a in args {
                    self.bound(left.clone(), a, inside);
                }
            }
            interface => inside.bounds.push((left, interface)),
        }
    }

    /// Whether other modules may not name a declaration in something that they may name.
    fn is_closed(&self, d: DeclId, around: &Around) -> bool {
        let has = |w| self.tree.has(d, w);
        if has(Word::Public) || has(Word::Internal) || has(Word::Private) {
            return !has(Word::Public);
        }
        // What an extension declares can be closed, but the extension itself has no name.
        let kind = self.tree.decls[d].kind;
        if self.open == Open::All || matches!(kind, DeclKind::Namespace | DeclKind::Extension) {
            return false;
        }
        match around.kind {
            Some(DeclKind::Interface) => false,
            Some(DeclKind::Struct | DeclKind::Class) => self.open == Open::Nothing,
            _ => true,
        }
    }

    /// Whether a value comes from a type that other modules may not name.
    /// Such types differ between the libraries.
    fn is_inside(&self, value: &Term) -> bool {
        let Term::Is(name, args) = value else {
            return false;
        };
        let closed = |&(tree, d): &(&Ast, DeclId)| self.at(tree).is_closed(d, &Around::default());
        self.global.get(name).is_some_and(closed) || args.iter().any(|a| self.is_inside(a))
    }

    fn decl(&self, d: DeclId, around: &Around, out: &mut Library) {
        let decl = &self.tree.decls[d];
        let mut inside = around.clone();
        self.enter(d, &mut inside);
        let (own, says) = self.required(d);
        inside.need = own.and_where_possible(&around.need);
        inside.is_hidden |= self.is_closed(d, around);
        inside.kind = Some(decl.kind);
        let mut name = self.text(decl.name);
        if self.tree.has(d, Word::Prefix) {
            name = format!("prefix {name}");
        } else if self.tree.has(d, Word::Postfix) {
            name = format!("postfix {name}");
        }
        let mut item = Item {
            kind: Kind::Function,
            owner: around.owner.clone(),
            name: format!("{}{name}", around.path),
            generics: inside.generics.clone(),
            outer: around.generics.len(),
            bounds: inside.bounds.clone(),
            wheres: inside.wheres.clone(),
            params: Vec::new(),
            result: decl.ty.map(|t| self.term(t, &inside.names)),
            marks: self.marks(d, &inside),
            need: inside.need.clone(),
            says,
            has_body: decl.body.is_some(),
            place: self.place(decl.name_span),
        };
        item.marks.extend(hidden(inside.is_hidden));
        match decl.kind {
            DeclKind::Func | DeclKind::Ctor => {
                item.params = self.params(d, &inside.names);
                out.derived.extend(self.derived(d, &item));
                out.items.push(item);
            }
            DeclKind::Subscript | DeclKind::Property => {
                item.kind = Kind::Accessor;
                item.params = self.params(d, &inside.names);
                for &a in self.tree.members(decl.members) {
                    let accessor = &self.tree.decls[a];
                    let which = match accessor.kind {
                        DeclKind::Get => "get",
                        DeclKind::Set => "set",
                        DeclKind::Ref => "ref",
                        _ => continue,
                    };
                    let (own, says) = self.required(a);
                    let mut marks = item.marks.clone();
                    marks.extend(self.marks(a, &inside));
                    out.items.push(Item {
                        name: format!("{}.{which}", item.name),
                        need: own.and_where_possible(&inside.need),
                        says: item.says.clone() + &says,
                        has_body: accessor.body.is_some(),
                        place: self.place(accessor.name_span),
                        marks,
                        ..item.clone()
                    });
                }
            }
            DeclKind::Struct | DeclKind::Class | DeclKind::Interface | DeclKind::Enum => {
                // A line such as `struct A;` says that the type comes later.
                if decl.body.is_none() && decl.ty.is_none() {
                    return;
                }
                let own = (around.generics.len()..inside.generics.len()).map(Term::Param);
                let this = match own.len() {
                    0 => self.named(&item.name, Vec::new()),
                    _ => Term::Is(item.name.clone(), own.collect()),
                };
                let kind = match decl.kind {
                    DeclKind::Interface => "interface",
                    DeclKind::Enum => "enum",
                    _ => "struct",
                };
                item.kind = Kind::Type;
                item.marks.insert("kind", kind.into());
                let is_interface = decl.kind == DeclKind::Interface;
                if decl.kind == DeclKind::Enum {
                    let tag = self.tree.args(decl.bases).first();
                    item.result = Some(tag.map_or(atom("int"), |&t| self.term(t, &inside.names)));
                } else {
                    self.conformances(d, &this, &inside, out);
                }
                out.items.push(item);
                inside.names.push((
                    "This".into(),
                    if is_interface {
                        atom("This")
                    } else {
                        this.clone()
                    },
                ));
                inside.path = String::new();
                inside.owner = Some(this);
                self.own_names(d, &mut inside, out);
                self.cases(d, &inside, out);
                self.members(d, &inside, out);
            }
            DeclKind::Extension => {
                let this = item.result.clone().unwrap();
                self.conformances(d, &this, &inside, out);
                inside.names.push(("This".into(), this.clone()));
                inside.path = String::new();
                inside.owner = Some(this);
                self.own_names(d, &mut inside, out);
                self.members(d, &inside, out);
            }
            DeclKind::TypeAlias => {
                item.kind = Kind::Alias;
                out.items.push(item);
            }
            DeclKind::AssocType => {
                item.kind = Kind::Associated;
                let bases = self.tree.args(decl.bases).iter();
                let bases = bases.map(|&b| self.term(b, &inside.names)).collect();
                item.result = Some(Term::Is("&".into(), bases));
                out.items.push(item);
            }
            DeclKind::Var | DeclKind::Let => {
                item.kind = Kind::Field;
                if let Some(value) = decl.init {
                    let value = self.term(value, &inside.names);
                    let value = match self.is_inside(&value) {
                        true => "from the inside of the module".into(),
                        false => show(&value, &item.generics),
                    };
                    item.marks.insert("value", value);
                }
                out.items.push(item);
            }
            DeclKind::Namespace => {
                inside.path = format!("{}{name}::", around.path);
                let own = Reader {
                    space: &name,
                    ..self.at(self.tree)
                };
                own.members(d, &inside, out);
            }
            DeclKind::Syntax => {
                item.kind = Kind::Word;
                item.name = format!("syntax {}", item.name);
                out.items.push(item);
            }
            DeclKind::Attribute => {
                item.kind = Kind::Word;
                let params = self.tree.members(decl.params);
                let least = params
                    .iter()
                    .filter(|&&p| self.tree.decls[p].init.is_none());
                let targets = self.tree.mods(d).iter();
                let targets = targets.filter(|m| self.names.get(m.name) == "__attributeTarget");
                let targets = targets.flat_map(|m| self.tree.args(m.args));
                let places = targets.map(|&e| match self.tree.exprs[e] {
                    Expr::Name(n) => place(self.names.get(n)),
                    _ => panic!("the place of an attribute is a word"),
                });
                // The brackets are part of the name of such a declaration.
                let name = slag_syntax::attribute_name(item.name.trim_matches(['[', ']']));
                item.result = None;
                item.name = attribute(&name, least.count(), params.len(), places.collect());
                out.items.push(item);
            }
            DeclKind::Semantic => {
                item.kind = Kind::Word;
                item.name = format!("semantic {}", item.name);
                for &a in self.tree.members(decl.members) {
                    let accessor = &self.tree.decls[a];
                    let which = match accessor.kind {
                        DeclKind::Get => "get",
                        _ => "set",
                    };
                    let ty = accessor.ty.map(|e| self.term(e, &inside.names));
                    let ty = ty.map(|t| show(&t, &item.generics));
                    let (own, says) = self.required(a);
                    out.items.push(Item {
                        name: format!("{}.{which} : {}", item.name, ty.unwrap_or_default()),
                        need: own,
                        says,
                        place: self.place(accessor.name_span),
                        ..item.clone()
                    });
                }
                out.items.push(item);
            }
            DeclKind::FuncExtension => {
                item.kind = Kind::Word;
                let target = decl.init.map(|e| self.term(e, &inside.names));
                let target = target.map(|t| show(&t, &item.generics));
                item.name = format!("func_extension {}", target.unwrap_or_default());
                item.params = self.params(d, &inside.names);
                out.items.push(item);
            }
            DeclKind::Other => {
                item.kind = Kind::Word;
                item.name = format!("requirement {}", item.name);
                out.items.push(item);
            }
            _ => {}
        }
    }

    /// The function whose derivative this one is. That takes values where this one takes pairs of a value and its derivative.
    fn derived(&self, d: DeclId, by: &Item) -> Option<Item> {
        let mut mods = self.tree.mods(d).iter();
        let of = mods.find(|m| {
            m.kind == ModKind::Attribute && self.names.get(m.name) == "ForwardDerivativeOf"
        })?;
        let Expr::Name(name) = self.tree.exprs[*self.tree.args(of.args).first()?] else {
            return None;
        };
        let mut out = by.clone();
        out.name = self.text(name);
        for t in out.params.iter_mut().map(|p| &mut p.ty) {
            if let Term::Is(name, args) = t
                && name == "DifferentialPair"
            {
                *t = args.remove(0);
            }
        }
        Some(out)
    }

    /// The interfaces after the colon of a type or of an extension.
    fn conformances(&self, d: DeclId, this: &Term, inside: &Around, out: &mut Library) {
        let decl = &self.tree.decls[d];
        for &b in self.tree.args(decl.bases) {
            out.items.push(Item {
                kind: Kind::Conformance,
                owner: Some(this.clone()),
                name: String::new(),
                generics: inside.generics.clone(),
                outer: inside.generics.len(),
                bounds: inside.bounds.clone(),
                wheres: inside.wheres.clone(),
                params: Vec::new(),
                result: Some(self.term(b, &inside.names)),
                marks: hidden(inside.is_hidden),
                need: Need::default(),
                says: String::new(),
                has_body: false,
                place: self.place(decl.name_span),
            });
        }
    }

    /// Enters the aliases and associated types of a type or of an extension, which its members use without saying whose they are.
    fn own_names(&self, d: DeclId, inside: &mut Around, out: &mut Library) {
        let owner = inside.owner.clone().unwrap();
        for &m in self.tree.members(self.tree.decls[d].members) {
            let member = &self.tree.decls[m];
            let name = self.text(member.name);
            let value = match member.kind {
                DeclKind::TypeAlias if member.generics.is_empty() => member.ty,
                DeclKind::Var | DeclKind::Let if self.tree.has(m, Word::Static) => member.init,
                DeclKind::AssocType => {
                    let this = lookup("This", &inside.names).cloned().unwrap();
                    let own = Term::Is(format!(".{name}"), vec![this]);
                    inside.names.push((name, own));
                    continue;
                }
                _ => continue,
            };
            let Some(value) = value else {
                continue;
            };
            let value = self.term(value, &inside.names);
            inside.names.push((name.clone(), value.clone()));
            out.facts.push(Fact {
                generics: inside.generics.len(),
                bounds: inside.bounds.clone(),
                owner: owner.clone(),
                name,
                value,
            });
        }
    }

    fn cases(&self, d: DeclId, inside: &Around, out: &mut Library) {
        let mut next = 0;
        for &m in self.tree.members(self.tree.decls[d].members) {
            let case = &self.tree.decls[m];
            if case.kind != DeclKind::EnumCase {
                continue;
            }
            let value = case.init.map(|e| self.term(e, &inside.names));
            let value = value.unwrap_or_else(|| atom(&next.to_string()));
            next = value.number().map_or(next, |n| n + 1);
            out.items.push(Item {
                kind: Kind::Case,
                owner: inside.owner.clone(),
                name: self.text(case.name),
                generics: Vec::new(),
                outer: 0,
                bounds: Vec::new(),
                wheres: Vec::new(),
                params: Vec::new(),
                result: Some(value),
                marks: hidden(inside.is_hidden),
                need: Need::default(),
                says: String::new(),
                has_body: false,
                place: self.place(case.name_span),
            });
        }
    }

    fn params(&self, d: DeclId, names: &Meanings) -> Vec<Param> {
        let params = self.tree.members(self.tree.decls[d].params).iter();
        params
            .map(|&p| {
                let param = &self.tree.decls[p];
                let ty = param.ty.map_or(atom("?"), |t| self.term(t, names));
                Param {
                    pass: self.pass(p),
                    ty,
                    default: param.init.map(|t| self.term(t, names)),
                }
            })
            .collect()
    }

    fn pass(&self, p: DeclId) -> &'static str {
        let has = |w| self.tree.has(p, w);
        match () {
            _ if has(Word::InOut) || has(Word::In) && has(Word::Out) => "inout ",
            _ if has(Word::Out) => "out ",
            _ if has(Word::Ref) => "__ref ",
            _ if has(Word::ConstRef) || has(Word::Borrow) => "borrow ",
            _ if has(Word::RefReadOnly) => "__ref_readonly ",
            _ if has(Word::RefWriteOnly) => "__ref_writeonly ",
            _ if has(Word::ConstExpr) => "constexpr ",
            _ => "",
        }
    }

    fn marks(&self, d: DeclId, inside: &Around) -> BTreeMap<&'static str, String> {
        let mut out = BTreeMap::new();
        for m in self.tree.mods(d) {
            let mut args = self.tree.args(m.args).iter();
            let mut first = || {
                let first = args.next().map(|&a| self.term(a, &inside.names));
                first.map_or(String::new(), |t| show(&t, &inside.generics))
            };
            let mut mark = |name, value: &str| out.insert(name, value.to_string());
            match m.kind {
                ModKind::Library if self.names.get(m.name) == "__intrinsic_op" => {
                    mark("instruction", "")
                }
                ModKind::Word(Word::ImplicitConversion) => mark("cost", &first()),
                ModKind::Word(Word::Static) => mark("static", ""),
                ModKind::Attribute => match self.names.get(m.name) {
                    "OverloadRank" => mark("rank", &first()),
                    "deprecated" => mark("deprecated", ""),
                    "RemovedSince" => mark("removed", &first()),
                    "sealed" => mark("sealed", ""),
                    "ValueTypeOnly" => mark("ValueTypeOnly", ""),
                    "__NonCopyableType" => mark("NonCopyableType", ""),
                    "mutating" => mark("this", "mutating"),
                    "nonmutating" => mark("this", "nonmutating"),
                    "__ref" => mark("this", "__ref"),
                    "constref" => mark("this", "constref"),
                    "Differentiable"
                    | "BackwardDifferentiable"
                    | "ForwardDerivative"
                    | "BackwardDerivative" => mark("derivative", ""),
                    "ForwardDifferentiable" => mark("derivative", "forward"),
                    "TreatAsDifferentiable" => mark("derivative", "zero"),
                    "ForceInline" => mark("in place", "in place"),
                    "__unsafeForceInlineEarly" => mark("in place", "in place early"),
                    _ => None,
                },
                _ => None,
            };
        }
        out
    }

    /// What the `[require(...)]`s of a declaration say, as the checker reads them.
    fn required(&self, d: DeclId) -> (Need, String) {
        let mut out = Need::default();
        let mut says = String::new();
        for m in self.tree.mods(d) {
            if m.kind != ModKind::Attribute || self.names.get(m.name) != "require" {
                continue;
            }
            let mut one = Need::default();
            let mut names = Vec::new();
            for &e in self.tree.args(m.args) {
                if let Expr::Name(n) = self.tree.exprs[e] {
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

    fn place(&self, span: slag_base::Span) -> String {
        let place = self.sources.place(span.start).unwrap();
        let (path, line) = self.sources.shown(&place);
        format!("{path}:{line}")
    }

    /// The name of a type that is written after that of its namespace.
    fn full_name(&self, e: ExprId) -> Option<String> {
        let Expr::Member { base, name, .. } = self.tree.exprs[e] else {
            return None;
        };
        let Expr::Name(space) = self.tree.exprs[base] else {
            return None;
        };
        let full = format!("{}::{}", self.names.get(space), self.names.get(name));
        self.placed.contains(&full).then_some(full)
    }
    /// A name with arguments, after aliases and with the defaults of what it leaves out.
    fn named(&self, name: &str, mut args: Vec<Term>) -> Term {
        // Pointers have 64 bits on every target, so these are no types of their own.
        let placed = format!("{}::{name}", self.space);
        let name = match name {
            "intptr_t" => "int64_t",
            "uintptr_t" => "uint64_t",
            _ if self.placed.contains(&placed) => &placed,
            _ => name,
        };
        let Some(&(tree, d)) = self.global.get(name) else {
            return Term::Is(name.into(), args);
        };
        let decl = &tree.decls[d];
        let mut names = Meanings::new();
        let takes_pack = |g: DeclId| tree.decls[g].kind == DeclKind::TypePackParam;
        if tree.members(decl.generics).iter().any(|&g| takes_pack(g)) {
            return Term::Is(name.into(), args);
        }
        for (i, &g) in tree.members(decl.generics).iter().enumerate() {
            let generic = &tree.decls[g];
            if i == args.len() {
                let Some(default) = generic.init else {
                    break;
                };
                args.push(self.at(tree).term(default, &names));
            }
            names.push((self.text(generic.name), args[i].clone()));
        }
        match decl.ty {
            Some(ty) if decl.kind == DeclKind::TypeAlias => self.at(tree).term(ty, &names),
            _ => Term::Is(name.into(), args),
        }
    }

    fn term(&self, e: ExprId, names: &Meanings) -> Term {
        let all = |r| -> Vec<Term> {
            let args = self.tree.args(r).iter();
            args.map(|&a| self.term(a, names)).collect()
        };
        let one = |name: &str, e| Term::Is(name.into(), vec![self.term(e, names)]);
        match self.tree.exprs[e] {
            Expr::Name(n) | Expr::GlobalName(n) => {
                let name = self.names.get(n);
                match lookup(name, names) {
                    // A pack without anything around it means all of it.
                    Some(Term::Is(p, param)) if p == "pack" => {
                        let each = Term::Is("each".into(), param.clone());
                        Term::Is("expand".into(), vec![each])
                    }
                    Some(t) => t.clone(),
                    None => self.named(name, Vec::new()),
                }
            }
            Expr::Int(v, ..) => atom(&(v as i64).to_string()),
            Expr::Float(v, _) => atom(&format!("{:?}", f64::from_bits(v))),
            Expr::Str(s) => atom(&format!("{:?}", self.names.get(s))),
            Expr::Bool(b) => atom(&b.to_string()),
            Expr::This => atom("this"),
            Expr::ThisType => lookup("This", names).cloned().unwrap_or(atom("This")),
            Expr::Null => atom("nullptr"),
            Expr::None => atom("none"),
            Expr::Generic { base, args } => {
                let args = all(args);
                match self.tree.exprs[base] {
                    Expr::Name(n) | Expr::GlobalName(n) => self.named(self.names.get(n), args),
                    Expr::Member { .. } if self.full_name(base).is_some() => {
                        Term::Is(self.full_name(base).unwrap(), args)
                    }
                    _ => {
                        let mut parts = vec![self.term(base, names)];
                        parts.extend(args);
                        Term::Is("<>".into(), parts)
                    }
                }
            }
            Expr::Index { base, args } => {
                let mut parts = vec![self.term(base, names)];
                parts.extend(all(args));
                Term::Is("Array".into(), parts)
            }
            Expr::Call { func, args } => {
                let mut parts = vec![self.term(func, names)];
                parts.extend(all(args));
                Term::Is("()".into(), parts)
            }
            Expr::Member { .. } if self.full_name(e).is_some() => atom(&self.full_name(e).unwrap()),
            Expr::Member { base, name, .. } => one(&format!(".{}", self.names.get(name)), base),
            Expr::Binary { op, left, right } => {
                let sides = vec![self.term(left, names), self.term(right, names)];
                folded(Term::Is(op.text().into(), sides))
            }
            Expr::Unary { op, arg } => {
                let arg = self.term(arg, names);
                match (op, arg.number()) {
                    (UnaryOp::Neg, Some(n)) => atom(&n.wrapping_neg().to_string()),
                    _ => Term::Is(op.text().into(), vec![arg]),
                }
            }
            Expr::Select { cond, yes, no } => Term::Is(
                "?:".into(),
                [cond, yes, no].map(|e| self.term(e, names)).into(),
            ),
            Expr::Paren(inner) => self.term(inner, names),
            Expr::Cast { value, .. } => self.term(value, names),
            Expr::PtrType(inner) => self.named("Ptr", vec![self.term(inner, names)]),
            Expr::Expand(inner) => match self.term(inner, names) {
                Term::Is(name, args) if name == "expand" => Term::Is(name, args),
                inner => Term::Is("expand".into(), vec![inner]),
            },
            Expr::Each(inner) => match self.tree.exprs[inner] {
                Expr::Name(n) => match lookup(self.names.get(n), names) {
                    Some(Term::Is(p, param)) if p == "pack" => {
                        Term::Is("each".into(), param.clone())
                    }
                    _ => one("each", inner),
                },
                _ => one("each", inner),
            },
            Expr::ModType { base, .. } => self.term(base, names),
            Expr::SomeType(inner) => one("some", inner),
            Expr::DynType(inner) => one("dyn", inner),
            Expr::FuncType { params, result } => {
                let mut parts = vec![self.term(result, names)];
                parts.extend(all(params));
                Term::Is("functype".into(), parts)
            }
            Expr::Special { what, args } => Term::Is(format!("{what:?}"), all(args)),
            Expr::List { args } => Term::Is("{}".into(), all(args)),
            other => atom(&format!("?{other:?}")),
        }
    }
}

fn hidden(is_hidden: bool) -> BTreeMap<&'static str, String> {
    is_hidden
        .then(|| ("hidden", String::new()))
        .into_iter()
        .collect()
}

fn lookup<'a>(name: &str, names: &'a Meanings) -> Option<&'a Term> {
    names.iter().rev().find(|(n, _)| n == name).map(|(_, t)| t)
}

/// Computes an operator whose sides are numbers.
pub fn folded(t: Term) -> Term {
    let Term::Is(op, sides) = &t else {
        return t;
    };
    let [left, right] = &sides[..] else {
        return t;
    };
    let (Some(a), Some(b)) = (left.number(), right.number()) else {
        return t;
    };
    let value = match op.as_str() {
        "+" => a.wrapping_add(b),
        "-" => a.wrapping_sub(b),
        "*" => a.wrapping_mul(b),
        "<<" => a << b,
        "|" => a | b,
        _ => return t,
    };
    atom(&value.to_string())
}

/// A term as a user would write it.
pub fn show(t: &Term, generics: &[Generic]) -> String {
    let list = |args: &[Term], between: &str| {
        let all: Vec<String> = args.iter().map(|a| show(a, generics)).collect();
        all.join(between)
    };
    match t {
        Term::Param(i) => match generics.get(*i) {
            Some(g) => g.name.clone(),
            None => format!("${i}"),
        },
        Term::Is(name, args) if args.is_empty() => name.clone(),
        Term::Is(name, args) => match (name.as_str(), &args[..]) {
            ("expand" | "each" | "some" | "dyn", _) => format!("{name} {}", list(args, ", ")),
            ("Array", [t, sizes @ ..]) => format!("{}[{}]", show(t, generics), list(sizes, ", ")),
            ("()", [f, args @ ..]) => format!("{}({})", show(f, generics), list(args, ", ")),
            ("<>", [f, args @ ..]) => format!("{}<{}>", show(f, generics), list(args, ", ")),
            ("functype", [r, args @ ..]) => {
                format!("functype({}) -> {}", list(args, ", "), show(r, generics))
            }
            ("?:", [a, b, c]) => {
                let [a, b, c] = [a, b, c].map(|t| show(t, generics));
                format!("({a} ? {b} : {c})")
            }
            ("{}", _) => format!("{{ {} }}", list(args, ", ")),
            (_, [of]) if name.starts_with('.') => format!("{}{name}", show(of, generics)),
            (_, [_, _]) if !name.starts_with(|c: char| c.is_alphabetic() || c == '_') => {
                list(args, name)
            }
            _ => format!("{name}<{}>", list(args, ", ")),
        },
    }
}

impl fmt::Display for Item {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        let term = |t: &Term| show(t, &self.generics);
        let own = &self.generics[self.outer..];
        let owner = self.owner.as_ref().map(term).unwrap_or_default();
        if self.kind == Kind::Conformance {
            let to = self.result.as_ref().map(term).unwrap_or_default();
            write!(f, "{owner} : {to}")?;
        } else {
            let dot = if owner.is_empty() { "" } else { "." };
            write!(f, "{owner}{dot}{}", self.name)?;
        }
        if !own.is_empty() {
            let own: Vec<&str> = own.iter().map(|g| g.name.as_str()).collect();
            write!(f, "<{}>", own.join(", "))?;
        }
        if matches!(self.kind, Kind::Function | Kind::Accessor) {
            let params = self.params.iter();
            let params: Vec<_> = params
                .map(|p| format!("{}{}", p.pass, term(&p.ty)))
                .collect();
            write!(f, "({})", params.join(", "))?;
        }
        let bounds = self.bounds.iter();
        let mut limits: Vec<String> = bounds
            .map(|(t, i)| format!("{} : {}", term(t), term(i)))
            .collect();
        limits.extend(self.wheres.iter().map(term));
        if !limits.is_empty() {
            write!(f, " where {}", limits.join(", "))?;
        }
        Ok(())
    }
}
