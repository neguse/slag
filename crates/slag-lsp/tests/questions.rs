//! What the server answers about a source, as the user of an editor sees it.

mod common;

use common::{Editor, about, apply, cursor, uri};
use slag_lsp::Json;

const MAIN: &str = "/work/main.slang";

/// A source with everything that the tests ask about.
const SHAPES: &str = r#"
/// Something with a size.
interface IShape
{
    /// The size on the screen.
    /// @param scale How much larger it is drawn.
    /// @return Square pixels.
    float area(float scale);
}

struct Square : IShape
{
    float side; ///< In pixels.
    float area(float scale) { return side * side * scale; }
}

enum Kind { Round, Flat }

float twice<T : IShape>(T shape) { return shape.area(2.0); }
float halve(int x) { return x / 2.0; }
float halve(float x) { return x / 2.0; }
"#;

fn after_shapes(rest: &str) -> String {
    format!("{SHAPES}{rest}")
}

#[test]
fn a_name_is_explained_with_its_comments_and_its_place() {
    let mut e = Editor::new(&[]);
    let text = e.hover(&after_shapes("float f(Square s) { return s.¦area(1.0); }"));
    let wanted = "```\nfunc Square.area(float scale) -> float\n```\n";
    assert!(text.starts_with(wanted), "{text}");
    assert!(text.contains("Defined in main.slang(14)"), "{text}");
    let text = e.hover(&after_shapes(
        "float f<T : IShape>(T s) { return s.¦area(1.0); }",
    ));
    assert!(text.contains("The size on the screen."), "{text}");
    assert!(
        text.contains("- `scale`: How much larger it is drawn."),
        "{text}"
    );
    assert!(text.contains("**Returns**\n\nSquare pixels."), "{text}");
    let text = e.hover(&after_shapes("float f(Square s) { return s.¦side; }"));
    assert!(text.contains("(field) float Square.side"), "{text}");
    assert!(text.contains("In pixels."), "{text}");
}

#[test]
fn the_function_that_a_call_gets_is_explained() {
    let mut e = Editor::new(&[]);
    let text = e.hover(&after_shapes("float f() { return ¦halve(1.5); }"));
    assert!(text.contains("func halve(float x) -> float"), "{text}");
    assert!(text.contains("+1 overload"), "{text}");
    let text = e.hover("float f(float3 a) { return ¦dot(a, a); }");
    assert!(text.contains("dot"), "{text}");
    assert!(text.contains("Defined in the core library"), "{text}");
}

#[test]
fn names_inside_of_functions_are_explained() {
    let mut e = Editor::new(&[]);
    let text = e.hover("void f(inout float a) { let b = a * 2; float c = ¦b; }");
    assert!(
        text.contains("(local value) float b") || text.contains("let float b"),
        "{text}"
    );
    let text = e.hover("void f(inout float a) { float c = ¦a; }");
    assert!(text.contains("(parameter) inout float a"), "{text}");
    let text = e.hover("#define SIZE(x) ((x) * 2)\nint a = ¦SIZE(3);");
    assert!(text.contains("#define SIZE(x)"), "{text}");
    assert_eq!(e.hover("int a; // ¦nothing"), "nothing");
}

/// The first line of what is said about a name.
fn heading(e: &mut Editor, source: &str) -> String {
    let text = e.hover(source);
    text.lines().nth(1).unwrap_or(&text).to_string()
}

#[test]
fn names_of_types_say_what_they_stand_for() {
    let mut e = Editor::new(&[]);
    let own = "namespace a { struct Size { int x; } }\ntypealias Real = float;\n";
    let mut heading = |rest: &str| heading(&mut e, &format!("{own}{rest}"));
    assert_eq!(heading("a::¦Size s;"), "struct a::Size");
    assert_eq!(heading("¦a::Size s;"), "namespace a");
    // The name that the program declares says more than the constructor of `float`.
    let real = "typealias Real = float";
    assert_eq!(heading("float f(int x) { return ¦Real(x); }"), real);
    assert_eq!(heading("¦float3 v;"), "typealias float3 = vector<float, 3>");
    let texture = heading("¦Texture2D t;");
    assert!(texture.contains("= _Texture<T, __Shape2D,"), "{texture}");
    assert_eq!(
        heading("Texture2D<float> ¦t;"),
        "(global variable) Texture2D<float> t"
    );
    // The library has no constructor for this conversion, and naming another one would be wrong.
    assert_eq!(heading("int f(uint x) { return ¦int(x); }"), "struct int");
}

#[test]
fn a_variable_that_nobody_can_change_is_const() {
    let mut e = Editor::new(&[]);
    let mut heading = |rest: &str| heading(&mut e, rest);
    assert_eq!(
        heading("int f(const int a) { return ¦a; }"),
        "(parameter) const int a"
    );
    assert_eq!(
        heading("int f() { const int a = g(); return ¦a; }\nint g() { return 1; }"),
        "(local variable) const int a"
    );
    assert_eq!(heading("int f(int a) { return ¦a; }"), "(parameter) int a");
}

#[test]
fn words_that_only_the_language_knows_are_explained() {
    let mut e = Editor::new(&[]);
    let text = e.hover("[shader(\"compute\")]\n[¦numthreads(8, 8, 1)]\nvoid main() {}");
    assert!(text.contains("attribute numthreads"), "{text}");
    assert!(text.contains("How many invocations"), "{text}");
    assert!(text.contains("It stands at a function."), "{text}");
    let text = e.hover("[[vk::¦binding(0, 1)]] RWBuffer<int> b;");
    assert!(text.contains("attribute vk::binding"), "{text}");
    let text = e.hover("float4 main() : ¦SV_Target1 { return 0; }");
    assert!(text.contains("semantic SV_Target1"), "{text}");
    assert!(text.contains("render target"), "{text}");
    assert_eq!(e.hover("// The [¦unroll] of a comment."), "nothing");
    // An index is no attribute, even when it has the name of one.
    let text = e.hover("int a[2];\nint f(int loop) { return a[¦loop]; }");
    assert!(text.contains("(parameter) int loop"), "{text}");
}

#[test]
fn a_file_of_glsl_has_the_names_of_glsl() {
    let block = "layout(binding = 0) uniform Camera { mat4 view; } cam;\n\
        layout(binding = 1) buffer Items { vec4 items[]; };\n";
    let mut e = Editor::new(&[]);
    e.main = "/work/main.vert";
    let mut ask = |code: &str| heading(&mut e, &format!("{block}void main() {{ {code} }}"));
    assert_eq!(ask("mat4 m = ¦cam.view;"), "uniform Camera cam");
    assert_eq!(ask("mat4 m = cam.¦view;"), "(field) float4x4 Camera.view");
    // The checker puts another function here, whose name nobody has written.
    let length = "func float4[].length() -> int";
    assert_eq!(ask("int n = items.¦length();"), length);
    let names = ["vec4", "gl_Position", "gl_VertexIndex"];
    let found = e.names("void main() { ¦ }");
    assert!(names.iter().all(|n| found.iter().any(|f| f == n)));
    e.main = "/work/main.slang";
    let found = e.names("void f() { ¦ }");
    assert!(!names.iter().any(|n| found.iter().any(|f| f == n)));
}

#[test]
fn a_mistake_beside_a_name_does_not_hide_what_it_means() {
    let mut e = Editor::new(&[]);
    let source = "void f(uint t) { nothing[¦t] = 1; }";
    assert_eq!(heading(&mut e, source), "(parameter) uint t");
    let parts = [
        ("/work/a.slang", "module a;\npublic enum Kind { X, Y }\n"),
        ("/work/b.slang", "module b;\npublic enum Kind { Z, W }\n"),
    ];
    let mut e = Editor::new(&parts);
    let text = e.hover("import a;\nimport b;\nint f() { return (int)¦Kind::X; }");
    assert!(text.contains("enum Kind"), "{text}");
    assert!(text.contains("+1 overload"), "{text}");
}

#[test]
fn the_value_of_a_static_variable_in_a_function_is_understood() {
    let mut e = Editor::new(&[]);
    let source =
        "static const int SIZE = 4;\nint f() { static const int a = ¦SIZE * 2; return a; }";
    let text = heading(&mut e, source);
    assert!(text.contains("static const int SIZE = 4"), "{text}");
}

#[test]
fn the_definition_can_be_in_another_file() {
    let part = "module part;\npublic int count() { return 1; }\n";
    let mut e = Editor::new(&[
        ("/work/part.slang", part),
        ("/work/sizes.h", "#define SIZE 4\n"),
    ]);
    let place = |answer: &Json| {
        let first = answer.list().first().unwrap();
        let line = first.at(&["range", "start", "line"]).and_then(Json::number);
        (first.text_at(&["uri"]).unwrap().to_string(), line.unwrap())
    };
    let found = e.at_cursor("definition", "import part;\nint f() { return ¦count(); }");
    assert_eq!(place(&found), (uri("/work/part.slang"), 1));
    let found = e.at_cursor("definition", "import ¦part;\n");
    assert_eq!(place(&found), (uri("/work/part.slang"), 0));
    let found = e.at_cursor("definition", "#include \"si¦zes.h\"\n");
    assert_eq!(place(&found), (uri("/work/sizes.h"), 0));
    let found = e.at_cursor("definition", "#include \"sizes.h\"\nint a = ¦SIZE;\n");
    assert_eq!(place(&found), (uri("/work/sizes.h"), 0));
    let found = e.at_cursor("definition", "float a = ¦abs(1.0);\n");
    assert_eq!(found, Json::Null, "the library has no file");
}

#[test]
fn members_are_offered_behind_a_dot_in_unfinished_text() {
    let mut e = Editor::new(&[]);
    let names = e.names(&after_shapes("float f(Square s)\n{\n    s.¦\n}\n"));
    assert!(
        names.contains(&"side".into()) && names.contains(&"area".into()),
        "{names:?}"
    );
    assert!(
        !names.contains(&"twice".into()) && !names.contains(&"return".into()),
        "{names:?}"
    );
    // A line further down stays what it is.
    let names = e.names(&after_shapes(
        "float f(Square s)\n{\n    s.¦\n    float x = s.area(1);\n}\n",
    ));
    assert!(names.contains(&"side".into()), "{names:?}");
    let names = e.names(&after_shapes("void f() { Kind k = Kind.¦"));
    assert!(
        names.starts_with(&["Round".into(), "Flat".into()]),
        "{names:?}"
    );
    let names = e.names("void f(float2 v) { v.¦ }");
    assert!(
        names.contains(&"x".into()) && !names.contains(&"z".into()),
        "{names:?}"
    );
}

#[test]
fn names_that_are_visible_are_offered() {
    let mut e = Editor::new(&[]);
    let names = e.names(&after_shapes(
        "void f(int count) { int inner; { int hidden; } inn¦ }",
    ));
    for wanted in [
        "inner", "count", "twice", "Square", "saturate", "return", "float3",
    ] {
        assert!(names.iter().any(|n| n == wanted), "{wanted} is missing");
    }
    for other in ["hidden", "side"] {
        assert!(!names.iter().any(|n| n == other), "{other} is not visible");
    }
    assert_eq!(
        e.names("int a = 12¦;"),
        [""; 0],
        "nobody completes a number"
    );
    assert_eq!(e.names("// a comm¦ent"), [""; 0]);
}

#[test]
fn words_with_a_place_of_their_own_are_offered_there() {
    let mut e = Editor::new(&[]);
    let names = e.names("[¦]\nvoid main() {}");
    assert!(names.contains(&"numthreads".into()) && !names.contains(&"float".into()));
    let names = e.names("float4 main(float4 p : SV_¦) : SV_Target { return p; }");
    assert!(names.contains(&"SV_Position".into()) && !names.contains(&"float".into()));
    let names = e.names("[require(¦)]\nvoid f() {}");
    assert!(names.contains(&"spirv".into()), "{names:?}");
}

#[test]
fn members_that_an_interface_asks_for_can_be_written_at_once() {
    let mut e = Editor::new(&[]);
    let names = e.names(
        "interface IShape { float area(float scale); }\nstruct A : IShape\n{\n    override ¦\n}",
    );
    assert!(
        names.contains(&"float area(float scale)".into()),
        "{names:?}"
    );
}

#[test]
fn files_are_offered_where_one_is_named() {
    let files = [
        ("/work/lib/noise-3d.slang", ""),
        ("/work/lib/deep/far.slang", ""),
        ("/work/common.h", ""),
    ];
    let mut e = Editor::new(&files);
    let names = e.names("import ¦");
    assert!(
        names.contains(&"noise_3d".into()) && names.contains(&"lib".into()),
        "{names:?}"
    );
    assert!(
        !names.contains(&"main".into()),
        "a file does not import itself"
    );
    assert_eq!(e.names("import lib.no¦"), ["deep", "noise_3d"]);
    let (text, place) = cursor("#include \"com¦");
    e.open(MAIN, &text);
    let found = e.at("completion", MAIN, &place);
    let own = |i: &&Json| i.text_at(&["label"]) == Some("common.h");
    let edit = found.list().iter().find(own).unwrap().get("textEdit");
    let edits = Json::List(vec![edit.unwrap().clone()]);
    assert_eq!(apply(&text, &edits), "#include \"common.h\"");
}

#[test]
fn an_offered_name_is_explained_when_the_editor_asks() {
    let mut e = Editor::new(&[]);
    let source = after_shapes("float f<T : IShape>(T s) { return s.¦; }");
    let found = e.at_cursor("completion", &source);
    let own = |i: &&Json| i.text_at(&["label"]) == Some("area");
    let item = found.list().iter().find(own).unwrap().to_string();
    let told = e.ask("completionItem/resolve", &item);
    let detail = told.text_at(&["detail"]).unwrap();
    assert!(
        detail.contains("func T.area(float scale) -> float"),
        "{detail}"
    );
    let docs = told.text_at(&["documentation", "value"]).unwrap();
    assert!(docs.contains("The size on the screen."), "{docs}");
    e.at_cursor("completion", &source);
    let old = e.ask("completionItem/resolve", &item);
    assert_eq!(
        old.text_at(&["detail"]),
        None,
        "the list is not the newest one"
    );
}

#[test]
fn a_call_shows_what_its_arguments_are_for() {
    let mut e = Editor::new(&[]);
    let found = e.at_cursor(
        "signatureHelp",
        "void f(int first, float2 second) {}\nvoid g() { f(1, ¦",
    );
    assert_eq!(found.get("activeParameter").and_then(Json::number), Some(1));
    let one = &found.get("signatures").unwrap().list()[0];
    let label = one.text_at(&["label"]).unwrap();
    assert_eq!(label, "func f(int first, float2 second) -> void");
    let place = one.get("parameters").unwrap().list()[1]
        .get("label")
        .unwrap();
    let ends: Vec<usize> = place.list().iter().filter_map(Json::number).collect();
    assert_eq!(&label[ends[0]..ends[1]], "float2 second");
    assert_eq!(
        e.at_cursor("signatureHelp", "void g() { int a = 1;¦ }"),
        Json::Null
    );
}

#[test]
fn hints_show_types_and_parameters_when_the_user_wants_them() {
    let source = "void f(int count, float size) {}\nvoid g() { let a = 1.5; f(2, a); }\n";
    let mut e = Editor::new(&[]);
    e.open(MAIN, source);
    let range = r#","range":{"start":{"line":0,"character":0},"end":{"line":9,"character":0}}"#;
    let question = about(MAIN, "null", range);
    let labels = |found: Json| {
        let labels = found.list().iter().filter_map(|h| h.text_at(&["label"]));
        labels.map(str::to_string).collect::<Vec<_>>()
    };
    let found = e.ask("textDocument/inlayHint", &question);
    assert_eq!(labels(found), [""; 0]);
    e.choose(r#"{"slang.inlayHints.deducedTypes":true,"slang.inlayHints.parameterNames":true}"#);
    assert_eq!(e.times("workspace/inlayHint/refresh"), 1);
    let found = e.ask("textDocument/inlayHint", &question);
    assert_eq!(labels(found), [": float", "count:", "size:"]);
}

#[test]
fn the_outline_has_members_below_their_types() {
    let mut e = Editor::new(&[]);
    e.open(MAIN, SHAPES);
    let found = e.at("documentSymbol", MAIN, "null");
    let names = |list: &Json| {
        let names = list.list().iter().filter_map(|s| s.text_at(&["name"]));
        names.map(str::to_string).collect::<Vec<_>>()
    };
    assert_eq!(
        names(&found),
        ["IShape", "Square", "Kind", "twice", "halve", "halve"]
    );
    assert_eq!(
        names(found.list()[1].get("children").unwrap()),
        ["side", "area"]
    );
}

#[test]
fn words_get_the_color_of_what_they_mean() {
    let source = "struct A { int b; }\nint f(A c) { return c.b; }\n";
    let mut e = Editor::new(&[]);
    e.open(MAIN, source);
    let found = e.at("semanticTokens/full", MAIN, "null");
    let data = found.get("data").unwrap().list();
    let data: Vec<usize> = data.iter().filter_map(Json::number).collect();
    let (mut line, mut start) = (0, 0);
    let mut words = Vec::new();
    for t in data.chunks(5) {
        start = if t[0] > 0 { t[1] } else { start + t[1] };
        line += t[0];
        let text = source.lines().nth(line).unwrap();
        words.push((&text[start..start + t[2]], t[3]));
    }
    let (ty, parameter, function, property) = (0, 3, 4, 5);
    let wanted = [
        ("A", ty),
        ("b", property),
        ("f", function),
        ("A", ty),
        ("c", parameter),
        ("c", parameter),
        ("b", property),
    ];
    assert_eq!(words, wanted);
}

#[test]
fn a_solution_of_the_compiler_can_be_taken_over() {
    let source = "[numthreads(1, 1, 1, 1)]\nvoid f() { floot a = 1; }\n";
    let mut e = Editor::new(&[]);
    e.open(MAIN, source);
    let range = r#","range":{"start":{"line":0,"character":0},"end":{"line":9,"character":0}},"context":{"diagnostics":[]}"#;
    let found = e.ask("textDocument/codeAction", &about(MAIN, "null", range));
    let action = found.list().iter().find_map(|a| {
        let edits = a.at(&["edit", "changes", &uri(MAIN)])?;
        Some((a.text_at(&["title"])?.to_string(), apply(source, edits)))
    });
    let (title, text) = action.expect("the compiler knows a solution");
    assert!(!title.is_empty());
    assert!(text.contains("float a = 1;"), "{title}: {text}");
}

#[test]
fn a_name_is_found_in_all_files_and_gets_another_one() {
    let part = "module part;\npublic struct Box { public int size; }\n";
    let other = "import part;\nint f(Box b) { return b.size; } // size\n";
    let main = "import part;\nint g(Box b) { int size = b.size; return size; }\n";
    let files = [("/work/part.slang", part), ("/work/other.slang", other)];
    let mut e = Editor::new(&files);
    e.open(MAIN, main);
    let place = r#"{"line":1,"character":29}"#;
    let found = e.at("references", MAIN, place);
    assert_eq!(found.list().len(), 3, "{found}");
    let more = r#","newName":"width""#;
    let edit = e.ask("textDocument/rename", &about(MAIN, place, more));
    let text = |path: &str, old| apply(old, edit.at(&["changes", &uri(path)]).unwrap());
    assert_eq!(text(MAIN, main), main.replace("b.size", "b.width"));
    assert_eq!(
        text("/work/other.slang", other),
        other.replace("b.size", "b.width")
    );
    assert_eq!(
        text("/work/part.slang", part),
        part.replace("size", "width")
    );
    let found = e.at("documentHighlight", MAIN, place);
    assert_eq!(found.list().len(), 1, "the variable is another name");
}

#[test]
fn a_new_name_that_breaks_the_program_is_refused() {
    let mut e = Editor::new(&[]);
    let (text, place) = cursor("int a; int b;\nint f() { return ¦a + b; }\n");
    e.open(MAIN, &text);
    for (name, why) in [("b", "would break"), ("2x", "not a name")] {
        let more = format!(r#","newName":"{name}""#);
        let said = e.refused("textDocument/rename", &about(MAIN, &place, &more));
        assert!(said.contains(why), "{said}");
    }
    let (text, place) = cursor("float f(float x) { return ¦abs(x); }\n");
    e.write(MAIN, &text);
    let said = e.refused("textDocument/prepareRename", &about(MAIN, &place, ""));
    assert!(
        said.contains("nothing that this program declares"),
        "{said}"
    );
}

#[test]
fn functions_of_the_library_come_with_an_explanation() {
    let mut e = Editor::new(&[]);
    let text = e.hover("float f(float a) { return ¦lerp(a, 1, 0.5); }");
    assert!(text.contains("Computes linear interpolation."), "{text}");
    assert!(text.contains("- `s`: The interpolation factor."), "{text}");
    let source = "Texture2D<float4> t; SamplerState s;\nfloat4 f(float2 p) { return t.¦SampleLevel(s, p, 0); }";
    let text = e.hover(source);
    let code = "func Texture2D<float4>.SampleLevel(SamplerState s, float2 location, float level) -> float4";
    assert!(text.contains(code), "{text}");
    assert!(
        text.contains("Samples the texture at a mip level"),
        "{text}"
    );
}

#[test]
fn attributes_of_a_module_are_known_after_the_import() {
    let mut e = Editor::new(&[]);
    let node = "[shader(\"node\")] [¦NodeLaunch(\"thread\")] void f() {}";
    let text = e.hover(&format!("import experimental.workgraph;\n{node}"));
    assert!(text.contains("attribute [NodeLaunch]"), "{text}");
    assert!(text.contains("a node of a work graph"), "{text}");
    let names = e.names("import experimental.workgraph;\n[¦]\nvoid f() {}");
    assert!(names.iter().any(|n| n == "NodeDispatchGrid"));
    let names = e.names("[¦]\nvoid f() {}");
    assert!(!names.iter().any(|n| n.starts_with("Node")));
    let names = e.names("import experimental.workgraph;\nvoid f() { ¦ }");
    assert!(!names.iter().any(|n| n.contains('[')), "{names:?}");
}

#[test]
fn every_explained_name_is_in_the_library() {
    let texts = include_str!("../src/library.txt");
    let mut e = Editor::new(&[]);
    let import = "import experimental.workgraph;";
    let names = e.names(&format!("{import}\nvoid f() {{ ¦ }}"));
    let semantics = e.names("void f(uint a : ¦) {}");
    let attributes = e.names(&format!("{import}\n[¦]\nvoid f() {{}}"));
    for line in texts.lines().filter(|l| l.starts_with("# ")) {
        for name in line[2..].split(' ') {
            let is_among = |names: &[String], name: &str| names.iter().any(|n| n == name);
            let is_there = if let Some(semantic) = name.strip_prefix(':') {
                is_among(&semantics, semantic)
            } else if let Some(attribute) = name.strip_prefix('[') {
                is_among(&attributes, attribute.trim_end_matches(']'))
            } else {
                // The library has one type for all textures, which programs do not name.
                let head = name.split('.').next().unwrap();
                head == "_Texture" || is_among(&names, head)
            };
            assert!(is_there, "the library has no '{name}'");
        }
    }
}
