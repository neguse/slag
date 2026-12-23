//! The declarations of a file as a tree.

use super::View;
use slag_base::{List, Span, Text, text};
use slag_syntax::{Ast, DeclId, DeclKind, Word};

/// What a declaration is, as far as an editor has pictures for it.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Shape {
    Namespace,
    Struct,
    Class,
    Interface,
    Enum,
    EnumCase,
    /// Another name for a type.
    Alias,
    AssociatedType,
    Extension,
    Function,
    Method,
    Constructor,
    Subscript,
    Property,
    Field,
    Variable,
    Constant,
    TypeParameter,
    // What a program does not declare.
    Keyword,
    Macro,
    File,
    Folder,
}

/// A declaration with those in it.
#[derive(Clone, Debug)]
pub struct Symbol {
    pub name: Text,
    pub shape: Shape,
    /// From its first word to its last bracket.
    pub start: u32,
    pub end: u32,
    pub name_start: u32,
    pub name_end: u32,
    pub inside: List<Symbol>,
}

/// How deeply declarations can lie in each other. The parser has a lower limit.
const MAX_DEPTH: u32 = 64;

impl View {
    pub fn outline(&self) -> List<Symbol> {
        let mut out = List::new();
        let units = self.world.units.iter();
        for (_, u) in units.filter(|(_, u)| Some(u.module) == self.main) {
            if let Some(root) = u.ast.root {
                self.symbols(&u.ast, root, 0, &mut out);
            }
        }
        out.sort_by_key(|s| s.start);
        out
    }
    /// Adds the declarations directly inside another one that stand in the file.
    fn symbols(&self, ast: &Ast, around: DeclId, depth: u32, out: &mut List<Symbol>) {
        let in_type = depth > 0 && ast.decls[around].kind != DeclKind::Namespace;
        for &d in ast.members(ast.decls[around].members) {
            let decl = &ast.decls[d];
            let is_const = ast.has(d, Word::Const) || decl.kind == DeclKind::Let;
            let shape = match decl.kind {
                DeclKind::Namespace => Shape::Namespace,
                DeclKind::Struct => Shape::Struct,
                DeclKind::Class => Shape::Class,
                DeclKind::Interface => Shape::Interface,
                DeclKind::Enum => Shape::Enum,
                DeclKind::EnumCase => Shape::EnumCase,
                DeclKind::TypeAlias => Shape::Alias,
                DeclKind::AssocType => Shape::AssociatedType,
                DeclKind::GlobalTypeParam => Shape::TypeParameter,
                DeclKind::Extension => Shape::Extension,
                DeclKind::Func if in_type => Shape::Method,
                DeclKind::Func => Shape::Function,
                DeclKind::Ctor | DeclKind::Deinit => Shape::Constructor,
                DeclKind::Subscript => Shape::Subscript,
                DeclKind::Property => Shape::Property,
                DeclKind::Var | DeclKind::Let if in_type => Shape::Field,
                DeclKind::Var | DeclKind::Let if is_const => Shape::Constant,
                DeclKind::Var | DeclKind::Let | DeclKind::GlobalValueParam => Shape::Variable,
                DeclKind::CBuffer | DeclKind::TBuffer | DeclKind::Block => Shape::Struct,
                _ => continue,
            };
            let sources = &self.world.sources;
            let range = |span: Span| {
                let span = sources.visible(span);
                Some((self.offset(span.start)?, self.offset(span.end)?))
            };
            let Some((start, end)) = range(decl.span) else {
                continue;
            };
            let (name_start, name_end) = range(decl.name_span)
                .filter(|&(a, b)| start <= a && b <= end)
                .unwrap_or((start, start));
            let name = match decl.kind {
                DeclKind::Ctor => Text::from("init"),
                DeclKind::Deinit => Text::from("deinit"),
                DeclKind::Subscript => Text::from("subscript"),
                DeclKind::Extension => match decl.ty {
                    Some(e) => Text::from(sources.text(ast.expr_spans[e]).trim()),
                    None => Text::new(),
                },
                _ => text!("{}", self.world.name(decl.name)),
            };
            // An editor refuses a declaration without a name.
            let is_named = name.chars().next().is_some_and(|c| c != '$');
            let mut inside = List::new();
            let has_members = !matches!(
                shape,
                Shape::Method | Shape::Function | Shape::Subscript | Shape::Property
            );
            if has_members && depth < MAX_DEPTH {
                self.symbols(ast, d, depth + 1, &mut inside);
            }
            out.push(Symbol {
                name: if is_named {
                    name
                } else {
                    Text::from("(unnamed)")
                },
                shape,
                start,
                end,
                name_start,
                name_end,
                inside,
            });
        }
    }
}
