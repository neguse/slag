//! Takes declarations of the library out of its image when somebody asks for them.
//!
//! Comparisons need nothing from here: as long as the declaration of vectors has not been read, no type is a vector.
//! Only a search for a name or for extensions, and a function that makes a type of the library, have to look into the image.

use crate::world::*;
use slag_base::{List, Meter, Name, Names, Span, Text};
use slag_image::{Image, Table};
use slag_ir::{Scalar, Sym};
use slag_syntax::{Ast, Decl, DeclId, DeclKind, NameClass, Tokens, Word};

/// The place in the image of the module that every program sees without importing it.
pub(crate) const EVERYWHERE: usize = 0;

/// The name under which the library has a semantic. Programs can write it in small and large letters.
pub(crate) fn semantic_key(name: &str) -> Text {
    let mut out = Text::new();
    for c in name.chars() {
        out.push(c.to_ascii_lowercase());
    }
    out
}

impl World {
    /// Starts with the module of an image that every program sees. Hardly anything of it has been read.
    pub fn with_library(image: Image) -> World {
        let mut w = World::with_names(Names::with(image.names()));
        if let Some(name) = image.modules().next() {
            w.open_module(image, EVERYWHERE, name);
        }
        w
    }
    /// The module of the library that a program gets by importing this name.
    pub fn library_module(&mut self, name: &str) -> Option<ModuleId> {
        let name = self.names.lookup(name)?;
        let (image, _) = self.modules.iter().find_map(|(_, m)| m.image)?;
        let number = image.modules().position(|n| n == name)?;
        let is_open = |m: &Module| m.image.is_some_and(|(_, n)| n == number);
        let open = self.modules.iter().find(|(_, m)| is_open(m));
        let open = open.map(|(id, _)| id);
        Some(open.unwrap_or_else(|| self.open_module(image, number, name)))
    }
    /// Whether a module says that a program has to ask for more than the import to get it.
    pub fn is_experimental(&self, m: ModuleId) -> bool {
        let Some(mark) = self.names.lookup("ExperimentalModule") else {
            return false;
        };
        self.units.iter().any(|(_, u)| {
            let root = u.ast.root.filter(|_| u.module == m);
            root.is_some_and(|r| {
                let members = u.ast.members(u.ast.decls[r].members);
                members.iter().any(|&d| u.ast.attr(d, mark).is_some())
            })
        })
    }
    fn open_module(&mut self, image: Image, number: usize, name: Name) -> ModuleId {
        // The module itself needs a file. This one declares nothing.
        let mut ast = Ast::default();
        let root = Decl::new(DeclKind::Module, Name::NONE, Span::NONE);
        ast.root = Some(ast.decls.push(root));
        let options = image.options(number);
        let tokens = Tokens::new();
        let files = List::from([File {
            ast,
            tokens,
            options,
        }]);
        let m = self.add_module(name, options.library, files, List::new(), List::new());
        self.modules[m].image = Some((image, number));
        // What the module imports and opens decides what its names mean.
        self.read(m, Table::Declared, Name::NONE);
        let mut imports: List<(Name, bool)> = List::new();
        for (_, u) in self.units.iter().filter(|(_, u)| u.module == m) {
            for (d, decl) in u.ast.decls.iter() {
                if decl.kind == DeclKind::Import {
                    imports.push((decl.name, u.ast.has(d, Word::Exported)));
                }
            }
        }
        for (name, is_exported) in imports {
            let name = Text::from(self.names.get(name));
            // A module of the library imports only others of the library.
            let Some(other) = self.library_module(&name) else {
                continue;
            };
            self.modules[m].imports.push(other);
            if is_exported {
                self.modules[m].exports.push(other);
            }
        }
        m
    }
    /// What a scope declares under a name.
    pub fn declared(&mut self, scope: Sym, name: Name) -> &[Sym] {
        if self.kind(scope) == Kind::Module {
            self.read(self.module_of(scope), Table::Declared, name);
        }
        self.named_in(scope, name)
    }
    /// What a name in the image is, without reading its declaration.
    pub(crate) fn class_in_image(&self, scope: Sym, name: Name) -> Option<NameClass> {
        if self.kind(scope) != Kind::Module {
            return None;
        }
        let (image, number) = self.modules[self.module_of(scope)].image?;
        image.find(number, Table::Declared, name).map(|e| e.class)
    }
    /// The first declaration with a name in a module of the library.
    pub fn first_declared(&mut self, m: ModuleId, name: Name) -> Option<Sym> {
        self.declared(self.modules[m].root, name).first().copied()
    }
    /// The names that a scope declares.
    pub(crate) fn names_in(&self, scope: Sym) -> List<Name> {
        let image = match self.kind(scope) {
            Kind::Module => self.modules[self.module_of(scope)].image,
            _ => None,
        };
        let children = self.children_of(scope).iter();
        match image {
            Some((image, n)) => image.entries(n, Table::Declared).map(|e| e.name).collect(),
            None => children.map(|&c| self.syms[c].name).collect(),
        }
    }
    /// Reads the extensions of a declaration. [`Sym::NONE`] stands for extensions of types that only a check can tell.
    pub(crate) fn read_extensions(&mut self, of: Sym) {
        self.read_everywhere(Table::Extended, self.syms[of].name);
    }
    /// The declaration that [`Known`] has at this place, which `[__magic("...")]` marks in the library.
    pub fn library_type(&mut self, magic: &str, place: impl Fn(&Known) -> Sym) -> Sym {
        if place(&self.known).is_none()
            && let Some(name) = self.names.lookup(magic)
        {
            self.read_everywhere(Table::Magic, name);
        }
        place(&self.known)
    }
    /// What the library says about a value of the hardware.
    pub(crate) fn semantic(&mut self, name: Name) -> Option<(UnitId, DeclId)> {
        let key = self.names.lookup(&semantic_key(self.names.get(name)))?;
        if !self.semantics.contains_key(&key) {
            self.read_everywhere(Table::Magic, key);
        }
        self.semantics.get(&key).copied()
    }
    pub(crate) fn scalar_type(&mut self, s: Scalar) -> Sym {
        self.library_type(s.name(), |k| k.scalar[s as usize])
    }
    /// Reads everything that is left of a module. Only a test of the library needs that.
    pub fn read_all(&mut self, m: ModuleId) {
        let Some((image, number)) = self.modules[m].image else {
            return;
        };
        for table in [Table::Declared, Table::Extended, Table::Magic] {
            for e in image.entries(number, table) {
                self.read(m, table, e.name);
            }
        }
    }
    /// Reads what the modules declare that a program can but does not have to import, for a message that lists all of its interfaces.
    pub(crate) fn read_imported(&mut self) {
        for m in self.modules.ids() {
            let Some((image, number)) = self.modules[m].image else {
                continue;
            };
            if number != EVERYWHERE {
                for e in image.entries(number, Table::Declared) {
                    self.read(m, Table::Declared, e.name);
                }
            }
        }
    }
    pub(crate) fn read_everywhere(&mut self, table: Table, name: Name) {
        for m in self.modules.ids() {
            self.read(m, table, name);
        }
    }
    /// Enters the declarations that the image of a module has under a name, unless they are there.
    fn read(&mut self, m: ModuleId, table: Table, name: Name) {
        let Some((image, number)) = self.modules[m].image else {
            return;
        };
        let Some(entry) = image.find(number, table, name) else {
            return;
        };
        for part in entry.parts() {
            if !self.taken.insert(part) {
                continue;
            }
            let names = &self.names;
            let marks = image.marks(part);
            let marks = marks.map(|(at, file, line)| (at, names.get(file), line));
            let start = self.sources.add_part(image.len_of(part), marks);
            let tokens = image.tokens(part, start);
            let options = image.options(number);
            // A part is small, and a stop in the middle of one would gain nothing.
            let mut meter = Meter::unlimited();
            let mut cx = slag_syntax::Context {
                names: &mut self.names,
                sources: &mut self.sources,
                diags: &mut self.diags,
                meter: &mut meter,
            };
            let ast = slag_syntax::parse_module(&tokens, options, &mut cx);
            self.meter.work(meter.used() as usize);
            if let Ok(ast) = ast {
                let file = File {
                    ast,
                    tokens,
                    options,
                };
                self.add_file(m, file);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::stmt::Around;

    fn library() -> (World, ModuleId, Image, usize) {
        let w = World::with_library(Image::open(slag_library::IMAGE).unwrap());
        let m = w.modules.ids().next().unwrap();
        let (image, number) = w.modules[m].image.unwrap();
        (w, m, image, number)
    }

    /// The parser asks the image what a name is, and must hear what the declarations would say.
    #[test]
    fn the_index_knows_what_the_names_are() {
        let (mut w, m, image, number) = library();
        let root = w.modules[m].root;
        for e in image.entries(number, Table::Declared) {
            assert!(w.named_in(root, e.name).is_empty());
        }
        w.read_all(m);
        let around = Around {
            w: &w,
            scope: root,
            comparisons: &[],
        };
        for e in image.entries(number, Table::Declared) {
            let read = around.class(w.named_in(root, e.name));
            assert_eq!(read, Some(e.class), "{}", w.name(e.name));
        }
        // What the index lacks is not there either.
        for &s in w.children_of(root) {
            let name = w.syms[s].name;
            let is_known = name.is_none() || w.class_in_image(root, name).is_some();
            assert!(is_known, "{}", w.name(name));
        }
    }

    /// An extension that lies under the name of another type would never be found.
    #[test]
    fn the_index_knows_what_the_extensions_extend() {
        let (_, _, image, _) = library();
        for (number, module) in image.modules().enumerate() {
            for e in image.entries(number, Table::Extended) {
                let (mut w, ..) = library();
                let module = Text::from(w.name(module));
                w.library_module(&module).unwrap();
                w.read_everywhere(Table::Extended, e.name);
                let read = w.new_extensions.clone();
                assert!(!read.is_empty());
                for s in read {
                    let head = w.head_of_extension(s).unwrap().unwrap_or(Sym::NONE);
                    assert_eq!(w.name(w.syms[head].name), w.name(e.name), "{module}");
                }
            }
        }
    }

    #[test]
    fn only_what_is_asked_for_is_read() {
        let (mut w, m, ..) = library();
        let before = w.syms.len();
        let name = w.names.lookup("Texture2D").unwrap();
        let root = w.modules[m].root;
        assert_eq!(w.declared(root, name).len(), 1);
        assert!(w.syms.len() < before + 10);
        // Asking again adds nothing.
        let after = w.syms.len();
        assert_eq!(w.declared(root, name).len(), 1);
        assert_eq!(w.syms.len(), after);
    }
}
