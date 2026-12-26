//! A shader needs the same shader model as HLSL and as DXIL.

mod common;

use common::*;
use slag::base::List;
use slag::ir::{Lang, Platform, Stage};
use slag::{Answer, CodeTarget, EntryRequest, Target};
use std::path::Path;

/// The names of the functions that a source marks as shaders, with their stages.
fn shaders(source: &str) -> Vec<(&str, Stage)> {
    let marked = source.split("[shader(\"").skip(1).map(|s| {
        let (stage, mut rest) = s.split_once("\")]").unwrap();
        while let Some(other) = rest.trim_start().strip_prefix('[') {
            rest = other.split_once(']').unwrap().1;
        }
        let head = rest.split_once('(').unwrap().0;
        let name = head.rsplit(|c: char| !c.is_alphanumeric() && c != '_');
        (
            name.into_iter().next().unwrap(),
            Stage::from_name(stage).unwrap(),
        )
    });
    marked.collect()
}

fn compile(source: &str, (name, stage): (&str, Stage), lang: Lang, version: (u8, u8)) -> Answer {
    let mut r = request("main.slang");
    r.entries.push(EntryRequest {
        module: 0,
        name: text(name),
        stage: Some(stage),
        arguments: List::new(),
    });
    let mut platform = Platform::new(lang);
    platform.version = version;
    let mut target = CodeTarget::new(platform);
    target.separate = lang == Lang::Dxil;
    r.targets = List::from([Target::Code(target)]);
    r.experimental = source.contains("import experimental.") || source.contains("import slang.");
    session(&[("main.slang", source)]).compile(&r)
}

/// The first shader model, 6.x, in which a shader compiles, found by doing what the messages say.
///
/// Mistakes that start with one of `ignored` do not count.
fn needed(source: &str, shader: (&str, Stage), lang: Lang, ignored: &[&str]) -> u8 {
    let mut minor = 0;
    loop {
        let answer = compile(source, shader, lang, (6, minor));
        let counts = |text: &str| !ignored.iter().any(|i| text.starts_with(i));
        let too_old = answer.messages.iter();
        let too_old = too_old.filter(|m| m.code.to_string() == "E41013" && counts(&m.text));
        let named = too_old.map(|m| {
            let (_, name) = m.help[0].split_once("the profile 'sm_6_").unwrap();
            name.split_once('\'').unwrap().0.parse().unwrap()
        });
        let Some(newest) = named.max() else {
            return minor;
        };
        assert!(newest > minor, "{}", pages(&answer));
        minor = newest;
    }
}

/// HLSL calculates `half` with 32 bits in the first shader models, and its compiler finds out itself which pixels are helpers.
const ONLY_IN_DXIL: [&str; 2] = ["a type with 16 bits", "IsHelperLane"];

#[test]
fn both_languages_of_direct3d_need_the_same_shader_model() {
    let folder = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/targets");
    let mut tried = 0;
    let mut wrong = Vec::new();
    for file in std::fs::read_dir(folder).unwrap() {
        let path = file.unwrap().path();
        if path.extension().is_none_or(|e| e != "slang") {
            continue;
        }
        let source = std::fs::read_to_string(&path).unwrap();
        let first = source.lines().next().unwrap_or_default();
        if first.starts_with("// targets:") && !(first.contains("hlsl") && first.contains("dxil")) {
            continue;
        }
        for shader in shaders(&source) {
            tried += 1;
            let hlsl = needed(&source, shader, Lang::Hlsl, &[]);
            let dxil = needed(&source, shader, Lang::Dxil, &[]);
            if hlsl == dxil || hlsl == needed(&source, shader, Lang::Dxil, &ONLY_IN_DXIL) {
                continue;
            }
            let name = path.file_name().unwrap().display();
            let shader = shader.0;
            wrong.push(format!(
                "{shader} in {name}: 6.{hlsl} for HLSL, 6.{dxil} for DXIL"
            ));
        }
    }
    assert!(tried > 100, "only {tried} shaders were tried");
    assert!(wrong.is_empty(), "{wrong:#?}");
}
