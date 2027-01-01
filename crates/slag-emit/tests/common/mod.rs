//! What the tests share: writing a module, and asking other programs whether they accept the result.

use slag_base::{Diags, Names};
use slag_emit::{dxil, spirv, text};
use slag_ir::*;
use slag_layout::Options;
use slag_passes::{Wishes, prepare};
use std::path::PathBuf;
use std::process::Command;

/// The languages whose programs are texts.
pub const TEXTS: [Lang; 4] = [Lang::Metal, Lang::Wgsl, Lang::Hlsl, Lang::Glsl];

pub const LANGS: [Lang; 6] = [
    Lang::Metal,
    Lang::Wgsl,
    Lang::Hlsl,
    Lang::Glsl,
    Lang::Spirv,
    Lang::Dxil,
];

/// The text of all entry points of a module, or the messages.
pub fn print(source: &str, lang: Lang) -> Result<String, String> {
    write(source, lang).map(|text| String::from_utf8(text).unwrap())
}

/// The newest versions, so that everything a language has can be tested.
fn newest(lang: Lang) -> Platform {
    let mut platform = Platform::new(lang);
    match lang {
        Lang::Metal => platform.version = (3, 1),
        Lang::Hlsl | Lang::Dxil => platform.version = (6, 8),
        Lang::Spirv => platform.version = (1, 6),
        _ => {}
    }
    platform
}

fn messages(diags: &Diags) -> String {
    let line = |d: &slag_base::Diag| format!("{}: {}\n", d.code, d.message);
    diags.iter().map(line).collect()
}

/// Checks that a module keeps what the passes promise to the emitter of a platform.
///
/// The compiler gives an emitter nothing else.
/// Without this, a test of a module that is written by hand could hold on to a form that never arrives there.
pub fn assert_promised(m: &Module<Target>, names: &Names, platform: &Platform) {
    let problems = verify_target(m, platform, names);
    let lang = platform.lang.name();
    assert!(
        problems.is_empty(),
        "no pass gives this to the emitter for {lang}: {problems:#?}\n{}",
        slag_ir::print(m, names)
    );
}

/// The file for all entry points of a module that is written as it stands, or the messages.
pub fn write(source: &str, lang: Lang) -> Result<Vec<u8>, String> {
    let mut names = Names::new();
    let m: Module<Target> = parse_ok(source, &mut names);
    let platform = newest(lang);
    assert_promised(&m, &names, &platform);
    emit(&m, &names, &platform)
}

/// What the emitter makes of a module that breaks a promise, or its messages.
pub fn refusal(source: &str, lang: Lang) -> Result<Vec<u8>, String> {
    let mut names = Names::new();
    let m: Module<Target> = parse_ok(source, &mut names);
    let platform = newest(lang);
    let problems = verify(&m, &names);
    assert!(problems.is_empty(), "{problems:#?}\n{source}");
    let broken = verify_target(&m, &platform, &names);
    assert!(
        !broken.is_empty(),
        "nothing is broken for {lang:?}:\n{source}"
    );
    emit(&m, &names, &platform)
}

/// The file for a program as the compiler makes it when the host has no wishes, or the messages.
pub fn compile(source: &str, lang: Lang) -> Result<Vec<u8>, String> {
    let mut names = Names::new();
    let m: Module<Mono> = parse_ok(source, &mut names);
    let problems = verify(&m, &names);
    assert!(problems.is_empty(), "{problems:#?}\n{source}");
    let platform = newest(lang);
    let mut diags = Diags::new();
    let mut room = Room::unlimited();
    let options = Options::new(platform);
    match prepare(
        m,
        &options,
        &Wishes::NONE,
        &mut room,
        &mut names,
        &mut diags,
    ) {
        Some(done) => emit(&done.module, &names, &platform),
        None => Err(messages(&diags)),
    }
}

fn emit(m: &Module<Target>, names: &Names, platform: &Platform) -> Result<Vec<u8>, String> {
    let entries: Vec<EntryId> = m.entries.ids().collect();
    let mut diags = Diags::new();
    let made = match platform.lang {
        Lang::Spirv => {
            let options = spirv::Options::default();
            let words = spirv::emit(
                m,
                platform,
                &entries,
                &options,
                &mut Room::unlimited(),
                names,
                &mut diags,
            );
            words.map(|w| w.iter().flat_map(|w| w.to_le_bytes()).collect())
        }
        Lang::Dxil => {
            let options = dxil::Options::default();
            let program = dxil::emit(
                m,
                platform,
                &entries,
                &options,
                &mut Room::unlimited(),
                names,
                &mut diags,
            );
            program.map(|p| p.container.to_vec())
        }
        _ => {
            let options = text::Options::default();
            let text = text::emit(
                m,
                platform,
                &entries,
                &options,
                &mut Room::unlimited(),
                names,
                &mut diags,
            );
            text.map(|t| t.as_bytes().to_vec())
        }
    };
    made.ok_or_else(|| messages(&diags))
}

/// Asks a compiler or validator of the language, if the environment names one, and gives its messages.
///
/// The variable holds a command. It gets the file as its last argument and fails when it does not accept the file.
///
/// | Variable | Command |
/// |---|---|
/// | `SLAG_CHECK_METAL` | A compiler of MSL |
/// | `SLAG_CHECK_WGSL` | A validator of WGSL |
/// | `SLAG_DXC` | The compiler of DirectX, for HLSL. `dxv` has to lie beside it, for DXIL |
/// | `SLAG_SPIRV_VAL` | `spirv-val` |
/// | `SLAG_CHECK_GLSL` | A compiler of GLSL that knows the stage by the ending of the file, such as `.vert` |
pub fn accepts(lang: Lang, name: &str, source: &str, code: &[u8]) -> Result<(), String> {
    let variable = match lang {
        Lang::Hlsl | Lang::Dxil => "SLAG_DXC".into(),
        Lang::Spirv => "SLAG_SPIRV_VAL".into(),
        _ => format!("SLAG_CHECK_{}", lang.name().to_uppercase()),
    };
    let Ok(mut command) = std::env::var(&variable) else {
        eprintln!(
            "{name}: not compiled as {}, because {variable} is not set",
            lang.name()
        );
        return Ok(());
    };
    let mut code = code.to_vec();
    match lang {
        // naga does not know these yet.
        Lang::Wgsl if code.starts_with(b"enable subgroups;") => return Ok(()),
        // It wants to be asked for arrays of textures, which no other compiler knows.
        Lang::Wgsl if code.windows(14).any(|w| w == b"binding_array<") => {
            code.splice(..0, *b"enable wgpu_binding_array;\n");
        }
        Lang::Dxil => {
            command = PathBuf::from(command)
                .with_file_name("dxv")
                .display()
                .to_string()
        }
        Lang::Spirv => command += " --target-env vulkan1.3 --scalar-block-layout",
        _ => {}
    }
    let mut names = Names::new();
    let m: Module<Target> = parse_ok(source, &mut names);
    // Only code that is refused stays there, so that somebody can look at it.
    let folder = format!("slag-text-{}-{name}-{}", std::process::id(), lang.name());
    let dir = std::env::temp_dir().join(folder);
    std::fs::create_dir_all(&dir).unwrap();
    std::fs::write(dir.join(format!("{name}.{}.ir", lang.name())), source).unwrap();
    for (_, e) in m.entries.iter() {
        let stage = match e.stage {
            Stage::Vertex => "vert",
            Stage::Fragment => "frag",
            Stage::Hull => "tesc",
            Stage::Domain => "tese",
            Stage::Geometry => "geom",
            _ => "comp",
        };
        let ending = if lang == Lang::Glsl {
            stage
        } else {
            lang.name()
        };
        let file: PathBuf = dir.join(format!("{name}.{ending}"));
        std::fs::write(&file, &code).unwrap();
        let mut words = command.split_whitespace();
        let mut c = Command::new(words.next().expect("the variable holds a command"));
        c.args(words);
        if lang == Lang::Hlsl {
            let profile = match e.stage {
                Stage::Vertex => "vs_6_8",
                Stage::Fragment => "ps_6_8",
                _ => "cs_6_8",
            };
            c.args(["-nologo", "-enable-16bit-types", "-T", profile, "-E"]);
            c.arg(names.get(e.name));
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
    std::fs::remove_dir_all(&dir).unwrap();
    Ok(())
}
