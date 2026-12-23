//! The image of the library against its source.

use slag_base::{Diags, List, Meter, Name, Names, SourceId, Sources, Stop, Text};
use slag_image::Image;
use slag_library::{CORE, IMAGE, MODULES};
use slag_syntax::{Context, Files, dump, parse_module, preprocess};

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

/// Every declaration of the library is in the image exactly once, with the same tree as in the source.
#[test]
fn the_image_holds_what_the_source_says() {
    let image = Image::open(IMAGE).unwrap();
    let (mut names, mut sources) = (Names::with(image.names()), Sources::new());
    let (mut diags, mut meter) = (Diags::new(), Meter::unlimited());
    let (mut wanted, mut found) = (Vec::new(), Vec::new());
    let modules = [("core", CORE)].into_iter().chain(MODULES.iter().copied());
    let files = modules
        .enumerate()
        .flat_map(|(n, (_, files))| files.iter().map(move |f| (n, f)));
    for (number, f) in files {
        let id = sources.add_library(f.name, Text::from(f.text));
        let mut cx = Context {
            names: &mut names,
            sources: &mut sources,
            diags: &mut diags,
            meter: &mut meter,
        };
        let unit = preprocess(id, &[], &mut NoFiles, &mut cx).unwrap();
        let ast = parse_module(&unit.tokens, image.options(number), &mut cx).unwrap();
        wanted.extend(dump(&ast, &names).lines().map(String::from));
    }
    for part in 0..image.parts() {
        let marks: List<(u32, Name, u32)> = image.marks(part).collect();
        let marks = marks
            .iter()
            .map(|&(at, file, line)| (at, names.get(file), line));
        let start = sources.add_part(image.len_of(part), marks);
        let tokens = image.tokens(part, start);
        let mut cx = Context {
            names: &mut names,
            sources: &mut sources,
            diags: &mut diags,
            meter: &mut meter,
        };
        let ast = parse_module(&tokens, image.options(0), &mut cx).unwrap();
        found.extend(dump(&ast, &names).lines().map(String::from));
    }
    assert_eq!(diags.len(), 0);
    assert!(wanted.len() > 1000);
    wanted.sort();
    found.sort();
    let only = |a: &[String], b: &[String]| a.iter().find(|x| b.binary_search(x).is_err()).cloned();
    assert_eq!(only(&wanted, &found), None);
    assert_eq!(only(&found, &wanted), None);
    assert_eq!(found.len(), wanted.len());
}

/// The declarations of the library are read by name, so nobody would notice what one of them says about another.
#[test]
fn functions_name_their_derivatives_themselves() {
    for f in CORE {
        for word in ["DerivativeOf(", "SubstituteOf(", "__func_extension"] {
            assert!(!f.text.contains(word), "{} in {}", word, f.name);
        }
    }
}
