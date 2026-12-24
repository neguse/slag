//! Puts an image together.

use crate::{MAGIC, MODULE, SECTIONS, Section, TABLES, Table};
use slag_base::{List, Map, Name, Names, Sources};
use slag_syntax::token::flags;
use slag_syntax::{
    Ast, DeclId, DeclKind, Expr, ExprId, Kind, ModKind, NameClass, Options, Token, Tokens,
};

pub struct File<'a> {
    pub tokens: &'a Tokens,
    pub ast: &'a Ast,
}

pub struct Module<'a> {
    pub name: Name,
    pub options: Options,
    pub files: List<File<'a>>,
}

/// What decides to which part a declaration goes. All that is found together lies together.
type Key = (Table, Name);

/// Declarations that a session takes at once.
#[derive(Default)]
struct Group {
    /// In the numbers of `Writer::tokens`.
    tokens: List<u32>,
    marks: List<[u32; 3]>,
}

type Index = Map<Name, (NameClass, List<u32>)>;

struct Writer<'a> {
    /// A module comes after those that it can name without an import.
    modules: &'a [Module<'a>],
    names: &'a mut Names,
    sources: &'a Sources,
    /// Different tokens, with how often each is used.
    tokens: Map<[u32; 2], u32>,
    groups: List<Group>,
}

/// Gives the image. All names in `names` become a part of it.
pub fn write(names: &mut Names, sources: &Sources, modules: &[Module]) -> List<u8> {
    let mut w = Writer {
        modules,
        names,
        sources,
        tokens: Map::new(),
        groups: List::new(),
    };
    let mut rows: List<u32> = List::new();
    let mut index: List<u32> = List::new();
    let mut lists: List<u32> = List::new();
    for m in modules {
        let o = m.options;
        let bits = o.glsl as u32
            | (o.hlsl as u32) << 1
            | (o.library as u32) << 2
            | (o.experimental as u32) << 3;
        rows.extend([m.name.0, o.version, bits]);
        for table in w.module(m) {
            rows.extend([index.len() as u32, table.len() as u32]);
            let mut sorted: List<_> = table.iter().collect();
            sorted.sort_by_key(|(n, _)| **n);
            for (n, (class, parts)) in sorted {
                let about = class.is_type as u32 | (class.is_generic as u32) << 1;
                let at = match parts[..] {
                    [one] => one,
                    _ => lists.len() as u32,
                };
                if parts.len() > 1 {
                    lists.extend(parts.iter().copied());
                }
                index.extend([n.0, about | (parts.len() as u32) << 8, at]);
            }
        }
        debug_assert_eq!(rows.len() % MODULE, 0);
    }
    let mut sections: [List<u8>; SECTIONS] = Default::default();
    let mut put = |s: Section, words: &[u32]| {
        sections[s as usize].extend(words.iter().flat_map(|w| w.to_le_bytes()));
    };
    put(Section::Modules, &rows);
    put(Section::Index, &index);
    put(Section::Lists, &lists);
    // The tokens that are used most get the shortest numbers.
    let mut order: List<u32> = (0..w.tokens.len() as u32).collect();
    let used: List<u32> = w.tokens.iter().map(|(_, &n)| n).collect();
    order.sort_by_key(|&i| (core::cmp::Reverse(used[i as usize]), i));
    let mut number: List<u32> = List::new();
    number.resize(order.len(), 0);
    let all: List<[u32; 2]> = w.tokens.iter().map(|(t, _)| *t).collect();
    for (new, &old) in order.iter().enumerate() {
        number[old as usize] = new as u32;
        put(Section::Tokens, &all[old as usize]);
    }
    let mut stream: List<u8> = List::new();
    let mut marks = 0;
    for g in &w.groups {
        put(
            Section::Parts,
            &[
                stream.len() as u32,
                g.tokens.len() as u32,
                marks,
                g.marks.len() as u32,
            ],
        );
        marks += g.marks.len() as u32;
        for m in &g.marks {
            put(Section::Marks, m);
        }
        for &t in &g.tokens {
            let mut n = number[t as usize];
            while n >= 0x80 {
                stream.push(n as u8 | 0x80);
                n >>= 7;
            }
            stream.push(n as u8);
        }
    }
    sections[Section::Stream as usize] = stream;
    sections[Section::Names as usize] = w.names.write();
    let mut out: List<u8> = MAGIC.iter().copied().collect();
    let mut at = MAGIC.len() + SECTIONS * 8;
    for s in &sections {
        out.extend((at as u32).to_le_bytes());
        out.extend((s.len() as u32).to_le_bytes());
        at += s.len().next_multiple_of(4);
    }
    for s in &sections {
        out.extend(s.iter().copied());
        out.resize(out.len().next_multiple_of(4), 0);
    }
    out
}

impl Writer<'_> {
    /// Cuts a module into parts and gives its tables.
    fn module(&mut self, m: &Module) -> [Index; TABLES] {
        let mut tables: [Index; TABLES] = Default::default();
        let mut known: Map<Key, u32> = Map::new();
        for f in &m.files {
            let root = f
                .ast
                .root
                .map_or(&[][..], |r| f.ast.members(f.ast.decls[r].members));
            let mut members = root.iter().copied();
            for p in &f.ast.parts {
                let made: List<DeclId> = members.by_ref().take(p.members as usize).collect();
                let mut keys: List<(Key, NameClass)> = List::new();
                for &d in &made {
                    self.keys(f.ast, d, &mut keys);
                }
                let Some(&(first, _)) = keys.first() else {
                    // A lone `;` declares nothing.
                    continue;
                };
                let part = *known.get_or_insert_with(first, || {
                    self.groups.push(Group::default());
                    self.groups.len() as u32 - 1
                });
                for ((table, name), class) in keys {
                    let entry = tables[table as usize]
                        .get_or_insert_with(name, || (NameClass::default(), List::new()));
                    entry.0.is_type |= class.is_type;
                    entry.0.is_generic |= class.is_generic;
                    if !entry.1.contains(&part) {
                        entry.1.push(part);
                    }
                }
                self.add(
                    part,
                    &f.tokens.as_slice()[p.tokens.start as usize..p.tokens.end as usize],
                );
            }
        }
        tables
    }
    /// Adds the tokens of a declaration to a part.
    fn add(&mut self, part: u32, tokens: &[Token]) {
        let Some(first) = tokens.first() else { return };
        let visible = self.sources.visible(first.span());
        if let Some(p) = self.sources.place(visible.start) {
            let (path, line) = self.sources.shown(&p);
            let path = self.names.add(path).0;
            let g = &mut self.groups[part as usize];
            g.marks.push([g.tokens.len() as u32, path, line]);
        }
        for t in tokens {
            // Nothing is expanded again.
            let before = t.flags & (flags::LINE_START | flags::SPACE);
            let len = match t.kind {
                Kind::Ident | Kind::Int | Kind::Float | Kind::Str | Kind::Char => 3,
                k => k.text().len().min(3),
            };
            let about = t.kind as u32 | u32::from(before) << 8 | (len as u32) << 16;
            let number = self.tokens.intern_with([about, t.text.0], || 0);
            *self.tokens.value_at_mut(number) += 1;
            self.groups[part as usize].tokens.push(number as u32);
        }
    }
    /// Under which names a declaration is found.
    fn keys(&mut self, ast: &Ast, d: DeclId, out: &mut List<(Key, NameClass)>) {
        let decl = &ast.decls[d];
        let has_generics = !decl.generics.is_empty();
        let class = |is_type, is_generic| NameClass {
            is_type,
            is_generic,
        };
        let class = match decl.kind {
            DeclKind::Extension => {
                let head = decl.ty.map_or(Name::NONE, |t| self.head(ast, d, t, 0));
                out.push(((Table::Extended, head), NameClass::default()));
                return;
            }
            // Only signatures of entry points ask for one, so no name of the program can mean it.
            DeclKind::Semantic => {
                out.push(((Table::Magic, decl.name), NameClass::default()));
                return;
            }
            DeclKind::Struct if decl.ty.is_some() => class(true, has_generics),
            DeclKind::Struct | DeclKind::Class | DeclKind::Enum | DeclKind::Interface => {
                class(true, true)
            }
            DeclKind::TypeAlias => class(true, has_generics),
            DeclKind::Func => class(false, true),
            DeclKind::Var | DeclKind::Let | DeclKind::Namespace => class(false, has_generics),
            DeclKind::Attribute => class(false, false),
            // Nobody asks for `import` or `using` by name, so they are read together with the module.
            _ => {
                out.push(((Table::Declared, Name::NONE), NameClass::default()));
                return;
            }
        };
        if !decl.name.is_none() || decl.kind != DeclKind::Enum {
            out.push(((Table::Declared, decl.name), class));
        }
        let is_unscoped = decl.name.is_none()
            || ast
                .mods(d)
                .iter()
                .any(|m| m.kind == ModKind::Attribute && self.names.get(m.name) == "UnscopedEnum");
        if decl.kind == DeclKind::Enum && is_unscoped {
            for &c in ast.members(decl.members) {
                let name = ast.decls[c].name;
                out.push(((Table::Declared, name), NameClass::default()));
            }
        }
        for m in ast.mods(d) {
            if m.kind == ModKind::Attribute && self.names.get(m.name) == "__magic" {
                let text = ast.args(m.args).first().map(|&e| ast.exprs[e]);
                if let Some(Expr::Str(n)) = text {
                    out.push(((Table::Magic, n), NameClass::default()));
                }
            }
        }
    }
    /// The name of the declaration behind a type, or the empty name if that cannot be seen here.
    fn head(&self, ast: &Ast, d: DeclId, ty: ExprId, depth: u32) -> Name {
        let name = match ast.exprs[ty] {
            Expr::Name(n) => n,
            Expr::Generic { base, .. } => return self.head(ast, d, base, depth),
            _ => return Name::NONE,
        };
        let generics = ast.members(ast.decls[d].generics);
        if generics.iter().any(|&g| ast.decls[g].name == name) || depth > 8 {
            return Name::NONE;
        }
        for f in self.modules.iter().flat_map(|m| &m.files) {
            let Some(root) = f.ast.root else { continue };
            for &o in f.ast.members(f.ast.decls[root].members) {
                let decl = &f.ast.decls[o];
                if decl.name != name {
                    continue;
                }
                match (decl.kind, decl.ty) {
                    (DeclKind::TypeAlias | DeclKind::Struct, Some(t)) => {
                        return self.head(f.ast, o, t, depth + 1);
                    }
                    (DeclKind::Struct | DeclKind::Class, _) => return name,
                    (DeclKind::Enum | DeclKind::Interface, _) => return name,
                    _ => {}
                }
            }
        }
        Name::NONE
    }
}
