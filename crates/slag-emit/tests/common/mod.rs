//! What the tests share: printing a module, and asking compilers whether they accept the text.

use slag_base::{Diags, Names};
use slag_emit::text::{Options, emit};
use slag_ir::*;
use std::path::PathBuf;
use std::process::Command;

#[allow(dead_code, reason = "each test uses a part of this module")]
pub const LANGS: [Lang; 4] = [Lang::Metal, Lang::Wgsl, Lang::Hlsl, Lang::Glsl];

/// Prints all entry points of a module, or gives the messages.
#[allow(dead_code, reason = "each test uses a part of this module")]
pub fn print(source: &str, lang: Lang) -> Result<String, String> {
    let mut names = Names::new();
    let m: Module<Target> = parse_ok(source, &mut names);
    let problems = verify(&m, &names);
    assert!(problems.is_empty(), "{problems:#?}\n{source}");
    let entries: Vec<EntryId> = m.entries.ids().collect();
    let mut platform = Platform::new(lang);
    // The newest versions, so that everything a language has can be tested.
    match lang {
        Lang::Metal => platform.version = (3, 1),
        Lang::Hlsl => platform.version = (6, 8),
        _ => {}
    }
    let mut diags = Diags::new();
    match emit(
        &m,
        &platform,
        &entries,
        &Options::default(),
        &names,
        &mut diags,
    ) {
        Some(t) => Ok(t.to_string()),
        None => Err(diags
            .iter()
            .map(|d| format!("{}: {}\n", d.code, d.message))
            .collect()),
    }
}

/// Asks the compiler of the language, if the environment names one, and gives its messages.
///
/// The variable holds a command. It gets the file as its last argument and fails when it does not accept the file.
///
/// | Variable | Command |
/// |---|---|
/// | `SLAG_CHECK_METAL` | A compiler of MSL |
/// | `SLAG_CHECK_WGSL` | A validator of WGSL |
/// | `SLAG_CHECK_HLSL` | A compiler of HLSL. The stage and the name of the entry point come before the file |
/// | `SLAG_CHECK_GLSL` | A compiler of GLSL that knows the stage by the ending of the file: `.vert`, `.frag`, `.comp` |
pub fn accepts(lang: Lang, name: &str, source: &str, text: &str) -> Result<(), String> {
    let variable = format!("SLAG_CHECK_{}", lang.name().to_uppercase());
    let Ok(command) = std::env::var(&variable) else {
        eprintln!(
            "{name}: not compiled as {}, because {variable} is not set",
            lang.name()
        );
        return Ok(());
    };
    let mut names = Names::new();
    let m: Module<Target> = parse_ok(source, &mut names);
    let dir = std::env::temp_dir().join(format!("slag-text-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    std::fs::write(dir.join(format!("{name}.{}.ir", lang.name())), source).unwrap();
    for (_, e) in m.entries.iter() {
        let stage = match e.stage {
            Stage::Vertex => "vert",
            Stage::Fragment => "frag",
            _ => "comp",
        };
        let ending = if lang == Lang::Glsl {
            stage
        } else {
            lang.name()
        };
        let file: PathBuf = dir.join(format!("{name}.{ending}"));
        std::fs::write(&file, text).unwrap();
        let mut words = command.split_whitespace();
        let mut c = Command::new(words.next().expect("the variable holds a command"));
        c.args(words);
        if lang == Lang::Hlsl {
            c.arg(stage).arg(names.get(e.name));
        }
        let out = c.arg(&file).output().unwrap();
        if !out.status.success() {
            return Err(format!(
                "{name} is not accepted as {}: {}\n{}{}\n",
                lang.name(),
                file.display(),
                String::from_utf8_lossy(&out.stdout),
                String::from_utf8_lossy(&out.stderr),
            ));
        }
        if lang != Lang::Hlsl {
            break;
        }
    }
    Ok(())
}
