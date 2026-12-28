//! What the tests of this crate share.
#![allow(dead_code)]

use slag_base::{Diags, Meter, Name, Names, SourceId, Sources, Stop, Text};
use slag_syntax::{
    Ast, Context, Dialect, Files, Kind, NameClass, Options, Oracle, TokenRange, Tokens, dump,
    dump_stmt, parse_body, parse_module, preprocess,
};

#[derive(Default)]
pub struct Session {
    pub names: Names,
    pub sources: Sources,
    pub diags: Diags,
    pub meter: Meter,
}

impl Session {
    pub fn new() -> Self {
        Session {
            sources: Sources::new(),
            ..Session::default()
        }
    }
    pub fn cx(&mut self) -> Context<'_> {
        Context {
            names: &mut self.names,
            sources: &mut self.sources,
            diags: &mut self.diags,
            meter: &mut self.meter,
        }
    }
    /// The tokens as upstream prints them for `-E`.
    pub fn spell(&self, tokens: &Tokens) -> String {
        self.spell_range(tokens, TokenRange::new(0, tokens.len() as u32))
    }
    pub fn spell_range(&self, tokens: &Tokens, range: TokenRange) -> String {
        let mut out = String::new();
        for t in tokens.slice(range) {
            let s = match t.kind {
                Kind::End => continue,
                _ if t.text.is_none() => t.kind.text(),
                _ => self.names.get(t.text),
            };
            if !out.is_empty() {
                out.push(' ');
            }
            out.push_str(s);
        }
        out
    }
    /// One line for each problem: number, place in the outermost file, the text there, and the edit that repairs it.
    pub fn problems(&self) -> String {
        let mut out = String::new();
        for d in self.diags.iter() {
            let span = self.sources.visible(d.span());
            let place = self.sources.place(span.start);
            let (line, column) = place.map_or((0, 0), |p| (p.line, p.column));
            out += &format!(
                "{} {line}:{column} `{}`",
                d.code,
                self.sources.text(span).replace('\n', "\\n")
            );
            for f in &d.fixes {
                out += &format!(" -> `{}`", f.replacement);
            }
            out.push('\n');
        }
        out
    }
}

pub fn text(s: &str) -> Text {
    Text::from(s)
}

/// No file includes another one.
pub struct NoFiles;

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

pub const SLANG: Options = Options {
    version: 2018,
    glsl: false,
    hlsl: false,
    library: false,
    experimental: true,
    dialect: Dialect::NONE,
};
pub const HLSL: Options = Options {
    hlsl: true,
    ..SLANG
};
pub const GLSL: Options = Options {
    glsl: true,
    ..SLANG
};
pub const SLANG_2026: Options = Options {
    version: 2026,
    ..SLANG
};

/// What the names are that the tests use without declaring them. All others are unknown.
pub struct Known {
    names: Vec<(Name, NameClass)>,
}

const TYPES: &[&str] = &["int", "uint", "float", "float2", "float4", "void", "T", "S"];
const GENERICS: &[&str] = &["Array", "Optional", "Ptr", "vector", "Buffer"];
const FUNCTIONS: &[&str] = &["max", "f", "g"];
const VALUES: &[&str] = &["a", "b", "c", "d", "i"];

impl Known {
    pub fn new(names: &mut Names) -> Known {
        let class = |is_type, is_generic| NameClass {
            is_type,
            is_generic,
        };
        let groups = [
            (TYPES, class(true, false)),
            (GENERICS, class(true, true)),
            (FUNCTIONS, class(false, true)),
            (VALUES, class(false, false)),
        ];
        let mut all = Vec::new();
        for (list, class) in groups {
            all.extend(list.iter().map(|s| (names.add(s), class)));
        }
        Known { names: all }
    }
}

impl Oracle for Known {
    fn classify(&mut self, name: Name) -> Option<NameClass> {
        let found = self.names.iter().find(|(n, _)| *n == name);
        found.map(|(_, class)| *class)
    }
}

impl Session {
    pub fn tokens(&mut self, source: &str) -> Tokens {
        let id = self.sources.add_file("test.slang", text(source));
        preprocess(id, &[], &mut NoFiles, &mut self.cx())
            .expect("no limit is set")
            .tokens
    }
    pub fn module(&mut self, tokens: &Tokens, options: Options) -> Ast {
        parse_module(tokens, options, &mut self.cx()).expect("no limit is set")
    }
    pub fn body(&mut self, tokens: &Tokens, range: TokenRange, options: Options) -> String {
        let mut known = Known::new(&mut self.names);
        let (ast, body) = parse_body(tokens, range, options, &mut known, &mut self.cx())
            .expect("no limit is set");
        dump_stmt(&ast, body, &self.names).to_string()
    }
}

/// The declarations of a module and the problems in it, without its bodies.
pub fn module_as(source: &str, options: Options) -> (String, String) {
    let mut s = Session::new();
    let tokens = s.tokens(source);
    let ast = s.module(&tokens, options);
    (dump(&ast, &s.names).to_string(), s.problems())
}

/// The statements of a body and the problems in them. `source` stands between the braces.
pub fn body_as(source: &str, options: Options) -> (String, String) {
    let mut s = Session::new();
    let tokens = s.tokens(&format!("{{{source}}}"));
    // The last token is the end of the file.
    let range = TokenRange::new(0, tokens.len() as u32 - 1);
    let tree = s.body(&tokens, range, options);
    let inside = tree.strip_prefix('{').and_then(|t| t.strip_suffix('}'));
    (inside.unwrap_or(&tree).to_string(), s.problems())
}

/// The tree of a module without problems.
#[track_caller]
pub fn module(source: &str) -> String {
    let (tree, problems) = module_as(source, SLANG);
    assert_eq!(problems, "", "{source}");
    tree.trim_end().to_string()
}

/// The tree of a body without problems.
#[track_caller]
pub fn body(source: &str) -> String {
    let (tree, problems) = body_as(source, SLANG);
    assert_eq!(problems, "", "{source}");
    tree
}

/// Runs a test with as little stack as the smallest threads of the hosts have.
pub fn on_a_small_stack(test: fn()) {
    // It has no threads, and the only stack is small.
    if cfg!(target_family = "wasm") {
        return test();
    }
    let thread = std::thread::Builder::new().stack_size(512 << 10);
    thread.spawn(test).unwrap().join().unwrap();
}
