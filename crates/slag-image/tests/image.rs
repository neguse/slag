//! Modules that go into an image and come out again.

use slag_base::{Diags, List, Meter, Name, Names, SourceId, Sources, Stop, Text};
use slag_image::{File, Image, Module, Table, write};
use slag_syntax::{Ast, Context, Dialect, Files, Options, Tokens, dump, parse_module, preprocess};

const OPTIONS: Options = Options {
    version: 2026,
    glsl: false,
    hlsl: false,
    library: true,
    experimental: true,
    dialect: Dialect::NONE,
};

const FIRST: &str = "\
#define VECTORS(T) typealias T##2 = vector<T, 2>; typealias T##3 = vector<T, 3>;
[__magic(\"vector\")] struct vector<T, let N : int> { T first; }
VECTORS(float)
extension<T> vector<T, 2> { T sum() { return first; } }
float add(float a, float b) { return a + b; }
float add(float a);
";

const SECOND: &str = "\
import others;
extension float3 { int three() { return 3; } }
extension<T : IAnything> T { int nothing(); }
interface IAnything { associatedtype Thing; }
static const int limit = 4, other = 5;
[UnscopedEnum] enum Color { Red, Green }
#line 100 \"elsewhere.slang\"
float add(float a, float b, float c) { return a + b + c; }
";

#[derive(Default)]
struct Reader {
    names: Names,
    sources: Sources,
    diags: Diags,
    meter: Meter,
}

impl Files for Reader {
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

impl Reader {
    fn context(&mut self) -> Context<'_> {
        Context {
            names: &mut self.names,
            sources: &mut self.sources,
            diags: &mut self.diags,
            meter: &mut self.meter,
        }
    }
    fn file(&mut self, name: &str, text: &str) -> (Tokens, Ast) {
        let id = self.sources.add_library(name, Text::from(text));
        let mut none = Reader::default();
        let unit = preprocess(id, &[], &mut none, &mut self.context()).unwrap();
        let ast = parse_module(&unit.tokens, OPTIONS, &mut self.context()).unwrap();
        assert_eq!(self.diags.len(), 0);
        (unit.tokens, ast)
    }
}

/// The image of the files, and what the parser makes of them without it: one line for each declaration.
fn image() -> (Vec<u8>, Vec<String>) {
    let mut r = Reader::default();
    let files = [r.file("first.slang", FIRST), r.file("second.slang", SECOND)];
    let module = Module {
        name: r.names.add("sample"),
        options: OPTIONS,
        files: files
            .iter()
            .map(|(tokens, ast)| File { tokens, ast })
            .collect(),
    };
    let bytes = write(&mut r.names, &r.sources, &[module]);
    let trees = files.iter().map(|(_, ast)| dump(ast, &r.names));
    let mut lines: Vec<String> = trees
        .flat_map(|t| t.lines().map(String::from).collect::<Vec<_>>())
        .collect();
    lines.sort();
    (bytes.iter().copied().collect(), lines)
}

fn open(bytes: Vec<u8>) -> Option<Image> {
    Image::open(bytes.leak())
}

/// The declarations in some parts.
fn read(r: &mut Reader, image: Image, parts: impl Iterator<Item = u32>) -> Vec<String> {
    let mut out = Vec::new();
    for part in parts {
        let marks: List<(u32, Name, u32)> = image.marks(part).collect();
        let names = &r.names;
        let marks = marks
            .iter()
            .map(|&(at, file, line)| (at, names.get(file), line));
        let start = r.sources.add_part(image.len_of(part), marks);
        let tokens = image.tokens(part, start);
        let ast = parse_module(&tokens, image.options(0), &mut r.context()).unwrap();
        out.extend(dump(&ast, &r.names).lines().map(String::from));
    }
    out
}

fn reader(image: Image) -> Reader {
    Reader {
        names: Names::with(image.names()),
        ..Reader::default()
    }
}

fn found(r: &mut Reader, image: Image, table: Table, name: &str) -> Vec<String> {
    let name = r.names.lookup(name).unwrap();
    match image.find(0, table, name) {
        Some(e) => read(r, image, e.parts()),
        None => Vec::new(),
    }
}

#[test]
fn everything_comes_out_as_it_went_in() {
    let (bytes, wanted) = image();
    let image = open(bytes).unwrap();
    let mut r = reader(image);
    let mut all = read(&mut r, image, 0..image.parts());
    all.sort();
    assert_eq!(all, wanted);
    let modules: Vec<&str> = image.modules().map(|m| r.names.get(m)).collect();
    assert_eq!(modules, ["sample"]);
}

#[test]
fn a_name_gives_all_its_declarations_and_no_others() {
    let image = open(image().0).unwrap();
    let mut r = reader(image);
    let add = found(&mut r, image, Table::Declared, "add");
    assert_eq!(add.len(), 3);
    assert!(add.iter().all(|d| d.contains("add")), "{add:?}");
    // Both names of one statement, and the cases that an enum gives to the scope around it.
    for name in ["limit", "other"] {
        assert_eq!(found(&mut r, image, Table::Declared, name).len(), 2);
    }
    assert_eq!(found(&mut r, image, Table::Declared, "Green").len(), 1);
    assert_eq!(found(&mut r, image, Table::Declared, "sum").len(), 0);
    assert_eq!(found(&mut r, image, Table::Magic, "vector").len(), 1);
}

#[test]
fn extensions_are_found_by_the_type_behind_their_name() {
    let image = open(image().0).unwrap();
    let mut r = reader(image);
    // `float3` is another name for a vector.
    let vector = found(&mut r, image, Table::Extended, "vector");
    assert_eq!(vector.len(), 2);
    assert!(vector[0].contains("sum") && vector[1].contains("three"));
    assert_eq!(found(&mut r, image, Table::Extended, "float3").len(), 0);
    let any = found(&mut r, image, Table::Extended, "");
    assert!(any.len() == 1 && any[0].contains("nothing"), "{any:?}");
}

#[test]
fn a_declaration_keeps_its_file_and_line() {
    let image = open(image().0).unwrap();
    let mut r = reader(image);
    let add = r.names.lookup("add").unwrap();
    let part = image.find(0, Table::Declared, add).unwrap().parts();
    let marks: Vec<(&str, u32)> = part
        .flat_map(|p| image.marks(p))
        .map(|(_, file, line)| (r.names.get(file), line))
        .collect();
    let wanted = [
        ("first.slang", 5),
        ("first.slang", 6),
        ("elsewhere.slang", 100),
    ];
    assert_eq!(marks, wanted);
    // What a macro makes stands where the macro is used.
    let float3 = r.names.lookup("float3").unwrap();
    let part = image.find(0, Table::Declared, float3).unwrap().parts();
    let lines: Vec<u32> = part.flat_map(|p| image.marks(p)).map(|m| m.2).collect();
    assert_eq!(lines, [3]);
    let _ = r.names.add("");
}

#[test]
fn damaged_bytes_do_no_harm() {
    let (good, _) = image();
    assert!(open(good[..8].to_vec()).is_none());
    assert!(open(b"something else".to_vec()).is_none());
    for at in 0..good.len() {
        for value in [0, 0x7f, 0xff] {
            if good[at] == value {
                continue;
            }
            let mut bad = good.clone();
            bad[at] = value;
            let Some(image) = open(bad) else { continue };
            let mut r = reader(image);
            for table in [Table::Declared, Table::Extended, Table::Magic] {
                for e in image.entries(0, table) {
                    let _ = image.find(0, table, e.name);
                    let _ = read(&mut r, image, e.parts());
                }
            }
        }
    }
}
