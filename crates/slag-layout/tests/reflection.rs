//! The JSON of whole modules, next to the Slang that they come from.
//!
//! The expected files are what upstream writes for the Slang. They exist only for one target of each shader.
//! With `SLANG_BIN=DIR`, the `slangc` in that folder is asked for all cases, and `UPDATE=1` stores what it says.

use slag_base::{Diags, Names};
use slag_ir::*;
use slag_layout::{Options, Shift, assign_with, json, reflect::Reflection};
use std::{
    env, fs,
    path::{Path, PathBuf},
    process::Command,
};

struct Case {
    shader: &'static str,
    variant: &'static str,
    /// What `slangc` needs in addition to the options that all cases have.
    args: &'static str,
    options: fn() -> Options,
}

fn target(lang: Lang) -> Options {
    let mut platform = Platform::new(lang);
    if lang == Lang::Hlsl {
        platform.version = (6, 0);
    }
    Options::new(platform)
}
/// Direct3D without a shader model, which has no register spaces.
fn old_d3d() -> Options {
    let mut o = target(Lang::Hlsl);
    o.platform.version = (0, 0);
    o
}
fn with_rules(constant: Rules, storage: Rules) -> Options {
    let mut o = target(Lang::Spirv);
    o.platform.constant_rules = Some(constant);
    o.platform.storage_rules = Some(storage);
    o
}
fn shifted(mut o: Options) -> Options {
    let mut shift = |class, by, set| o.shifts.push(Shift { class, set, by });
    shift(BindClass::ResourceRegister, 10, Some(0));
    shift(BindClass::UnorderedRegister, 20, None);
    shift(BindClass::ConstantRegister, 40, Some(0));
    o
}
fn with_globals(mut o: Options) -> Options {
    o.globals = Some((7, 5));
    o
}

const fn case(
    shader: &'static str,
    variant: &'static str,
    args: &'static str,
    options: fn() -> Options,
) -> Case {
    Case {
        shader,
        variant,
        args,
        options,
    }
}

const CASES: &[Case] = &[
    case("data", "spirv", "-target spirv", || target(Lang::Spirv)),
    case("data", "metal", "-target metal", || target(Lang::Metal)),
    case("data", "hlsl", "-target hlsl", old_d3d),
    case(
        "data",
        "scalar",
        "-target spirv -fvk-use-scalar-layout",
        || with_rules(Rules::Scalar, Rules::Scalar),
    ),
    case("data", "dx", "-target spirv -fvk-use-dx-layout", || {
        with_rules(Rules::D3dConstant, Rules::D3dStructured)
    }),
    case("data", "c", "-target spirv -fvk-use-c-layout", || {
        with_rules(Rules::C, Rules::C)
    }),
    case("resources", "glsl", "-target glsl", || target(Lang::Glsl)),
    case("resources", "metal", "-target metal", || {
        target(Lang::Metal)
    }),
    case("resources", "wgsl", "-target wgsl", || target(Lang::Wgsl)),
    case(
        "resources",
        "hlsl60",
        "-target hlsl -profile sm_6_0",
        || target(Lang::Hlsl),
    ),
    case("explicit", "spirv", "-target spirv", || target(Lang::Spirv)),
    case("explicit", "hlsl", "-target hlsl", old_d3d),
    case("explicit", "metal", "-target metal", || target(Lang::Metal)),
    case(
        "explicit",
        "shift",
        "-target spirv -fvk-t-shift 10 0 -fvk-u-shift 20 all -fvk-b-shift 40 0",
        || shifted(target(Lang::Spirv)),
    ),
    case(
        "registers",
        "hlsl_shift",
        "-target hlsl -fvk-t-shift 10 0 -fvk-u-shift 20 all -fvk-b-shift 40 0",
        || shifted(old_d3d()),
    ),
    case(
        "registers",
        "metal_shift",
        "-target metal -fvk-t-shift 10 0 -fvk-u-shift 20 all -fvk-b-shift 40 0",
        || shifted(target(Lang::Metal)),
    ),
    case(
        "explicit",
        "globals",
        "-target spirv -fvk-bind-globals 7 5",
        || with_globals(target(Lang::Spirv)),
    ),
    case(
        "registers",
        "hlsl_globals",
        "-target hlsl -fvk-bind-globals 7 5",
        || with_globals(old_d3d()),
    ),
    case(
        "registers",
        "metal_globals",
        "-target metal -fvk-bind-globals 7 5",
        || with_globals(target(Lang::Metal)),
    ),
    case("blocks", "hlsl", "-target hlsl", old_d3d),
    case("blocks", "glsl", "-target glsl", || target(Lang::Glsl)),
    case("blocks", "wgsl", "-target wgsl", || target(Lang::Wgsl)),
    case("stages", "spirv", "-target spirv", || target(Lang::Spirv)),
    case("stages", "hlsl", "-target hlsl", old_d3d),
    case("notes", "spirv", "-target spirv", || target(Lang::Spirv)),
    case("notes", "hlsl", "-target hlsl", old_d3d),
    case("objects", "spirv", "-target spirv", || target(Lang::Spirv)),
    case("objects", "hlsl", "-target hlsl", old_d3d),
    case("constants", "spirv", "-target spirv", || {
        target(Lang::Spirv)
    }),
    case("constants", "metal", "-target metal", || {
        target(Lang::Metal)
    }),
    case("constants", "wgsl", "-target wgsl", || target(Lang::Wgsl)),
];

/// What `slangc` writes, or `None` when there is none.
fn upstream(dir: &Path, c: &Case, name: &str) -> Option<String> {
    let slangc = PathBuf::from(env::var_os("SLANG_BIN")?).join("slangc");
    let out = env::temp_dir().join(format!("slag-{}-{name}.json", std::process::id()));
    let run = Command::new(slangc)
        .arg(dir.join(format!("{}.slang", c.shader)))
        .args(c.args.split(' '))
        .args(["-no-codegen", "-reflection-json"])
        .arg(&out)
        .output()
        .expect("slangc starts");
    let said = fs::read_to_string(&out)
        .unwrap_or_else(|_| panic!("{name}: {}", String::from_utf8_lossy(&run.stderr)));
    fs::remove_file(&out).ok();
    // On Windows its lines end as those of that system do.
    let said = said.replace("\r\n", "\n");
    // Upstream calculates the hash of a text with the 'char' of C, which has no sign on Linux for ARM. So the one of "é" is another number there.
    Some(
        match cfg!(all(target_os = "linux", target_arch = "aarch64")) {
            true => said.replace("12791974", "-4001626"),
            false => said,
        },
    )
}

/// Upstream writes each byte of a letter that is not ASCII as an octal number, which JSON does not know.
fn with_letters(said: &str) -> String {
    let (mut out, mut rest) = (Vec::new(), said.as_bytes());
    while let [first, tail @ ..] = rest {
        let digits = tail.get(..3).unwrap_or_default();
        let digits = std::str::from_utf8(digits).unwrap_or_default();
        match u8::from_str_radix(digits, 8) {
            Ok(byte) if *first == b'\\' => {
                out.push(byte);
                rest = &tail[3..];
            }
            _ => {
                // What follows a backslash belongs to it, also when it is another one.
                let len = if *first == b'\\' { 2 } else { 1 };
                out.extend(&rest[..len]);
                rest = &rest[len..];
            }
        }
    }
    String::from_utf8(out).unwrap()
}

fn ours(dir: &Path, c: &Case) -> String {
    let source = fs::read_to_string(dir.join(format!("{}.ir", c.shader))).unwrap();
    let mut names = Names::new();
    let mut module: Module<Mono> = parse(&source, &mut names).unwrap();
    let mut diags = Diags::new();
    let layouts = assign_with(&mut module, &(c.options)(), &names, &mut diags);
    assert!(!diags.has_errors(), "{diags:?}");
    let reflection = Reflection::new(&module, layouts, &names);
    let json = json::write(&reflection, &names, &mut diags);
    json.expect("the JSON is short").as_str().to_string()
}

#[test]
fn json_is_that_of_upstream() {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/reflection");
    let update = env::var_os("UPDATE").is_some();
    let mut failed = Vec::new();
    for c in CASES {
        let name = format!("{}.{}", c.shader, c.variant);
        let file = dir.join(format!("{name}.json"));
        let stored = fs::read_to_string(&file).ok();
        let said = upstream(&dir, c, &name);
        if let (Some(old), Some(new)) = (&stored, &said)
            && old != new
        {
            assert!(update, "{name}.json is not what slangc says");
            fs::write(&file, new).unwrap();
        }
        let Some(want) = said.or(stored) else {
            println!("skipped {name}, because SLANG_BIN is not set");
            continue;
        };
        let (have, want) = (ours(&dir, c), with_letters(&want));
        if have != want {
            let mut lines = have.lines().zip(want.lines()).enumerate();
            let line = lines.find(|(_, (a, b))| a != b);
            failed.push(format!("{name}: {line:?}"));
        }
    }
    assert!(failed.is_empty(), "{}", failed.join("\n"));
}
