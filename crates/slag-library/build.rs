//! Reads the core library once, so that no session has to do it.

use slag_base::{Diags, Meter, Names, SourceId, Sources, Stop, Text, diag};
use slag_syntax::{Context, Dialect, Files, Options, parse_module, preprocess};

include!("src/files.rs");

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

fn main() {
    println!("cargo::rerun-if-changed=build.rs");
    println!("cargo::rerun-if-changed=src/files.rs");
    println!("cargo::rerun-if-changed=slang");
    let (mut names, mut sources) = (Names::new(), Sources::new());
    let (mut diags, mut meter) = (Diags::new(), Meter::unlimited());
    let mut read = Vec::new();
    for (name, files) in [("core", CORE)].iter().chain(MODULES) {
        // These name instructions. The other modules are ordinary code, for which the rules of every program hold.
        let options = Options {
            version: 2026,
            glsl: false,
            hlsl: false,
            library: matches!(*name, "core" | "glsl" | "experimental/workgraph"),
            experimental: true,
            dialect: Dialect::NONE,
        };
        let mut parts = Vec::new();
        for f in *files {
            let id = sources.add_library(f.name, Text::from(f.text));
            let mut cx = Context {
                names: &mut names,
                sources: &mut sources,
                diags: &mut diags,
                meter: &mut meter,
            };
            let unit =
                preprocess(id, &[], &mut NoFiles, &mut cx).expect("the library includes nothing");
            let ast =
                parse_module(&unit.tokens, options, &mut cx).expect("nothing limits the build");
            parts.push((unit.tokens, ast));
        }
        read.push((names.add(name), options, parts));
    }
    let mut found = Text::new();
    for d in diags.iter() {
        diag::render_rows(d, &sources, &mut found);
    }
    assert!(found.is_empty(), "the library has mistakes:\n{}", &*found);
    let modules: Vec<_> = read
        .iter()
        .map(|(name, options, parts)| slag_image::Module {
            name: *name,
            options: *options,
            files: parts
                .iter()
                .map(|(tokens, ast)| slag_image::File { tokens, ast })
                .collect(),
        })
        .collect();
    let image = slag_image::write(&mut names, &sources, &modules);
    let folder = std::env::var_os("OUT_DIR").expect("cargo runs this");
    let path = std::path::Path::new(&folder).join("library.image");
    std::fs::write(path, &image[..]).expect("the image can be written");
}
