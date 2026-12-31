//! The same small program for every target, and what stops a run.

use super::*;

/// Every thread adds numbers from three kinds of resources, and prints its own.
const PROGRAM: &str = "\
struct Numbers { add: uint, more: float3 }
param @output: structured<uint, rw, target> in handle
param @picture: tex<2d, float> in uniform
param @numbers: cbuffer<$Numbers, target> in handle
fn main(%0/id: uint3 sys(SV_DispatchThreadID 0) note()) -> void {
  %1 = swizzle.x %0 : uint
  %2 = load @picture : tex<2d, float>
  %3 = tex_load %2, const<int2>{int(1), int(0)}, int(0) : float
  printf \"%u\\n\", %1
  %4 = load @numbers : cbuffer<$Numbers, target>
  %5 = const_ptr %4 : ptr<uniform, $Numbers>
  %6 = field_ptr.0 %5 : ptr<uniform, uint>
  %7 = load %6 : uint
  %8 = field_ptr.1 %5 : ptr<uniform, float3>
  %9 = load %8 : float3
  %10 = swizzle.z %9 : float
  %11 = add %10, %3 : float
  %12 = cast %11 : uint
  %13 = mul %1, uint(10) : uint
  %14 = add %13, %7 : uint
  %15 = add %14, %12 : uint
  %16 = load @output : structured<uint, rw, target>
  %17 = buf_ptr %16, %1 : ptr<storage, uint>
  store %17, %15
  return
}
entry compute \"main\" main threads 2 1 1 params(0) note(void)
hashed \"%u\\n\"
";

/// The words of floats and of whole numbers in front of them, as a plan has them.
fn words(words: &[u32]) -> String {
    let bytes: Vec<u8> = words.iter().flat_map(|word| word.to_le_bytes()).collect();
    hex(&bytes)
}

/// A plan that gives the program its resources, in the places that the target has for them.
fn plan(lang: Lang) -> String {
    let seven = 7f32.to_bits();
    // Only Direct3D puts a vector behind a number in the same row.
    let numbers = match lang.is_d3d() {
        true => words(&[100, 0, 0, seven]),
        false => words(&[100, 0, 0, 1, 0, 0, seven, 0]),
    };
    let places = match lang {
        Lang::Metal => ["c 0", "c 0", "c 1"],
        Lang::Hlsl | Lang::Dxil => ["u 0 0", "t 0 0", "b 0 0"],
        _ => ["0 0 0", "0 1 0", "0 2 0"],
    };
    let [output, picture, block] = places;
    format!(
        "buffer out 8\nbuffer numbers 32 {numbers}\ntexture picture 2d r32float 2 1 1 - 1 1\ntexels picture 0 0 {}\n\
         program p file\ncompute j p 1 1 1\n\
         set j {output} out\nset j {picture} picture\nset j {block} numbers\nrun j\nshow out\ntext\n",
        words(&[0, 5f32.to_bits()])
    )
}

fn result(lang: Lang, plan: &str, program: &str) -> Result<String, Stop> {
    let text = format!("expanded for {} with {{}}\n{program}", lang.name());
    run(plan, |_| Ok(text.clone()))
}

const CODES: [Lang; 6] = [
    Lang::Spirv,
    Lang::Glsl,
    Lang::Wgsl,
    Lang::Hlsl,
    Lang::Dxil,
    Lang::Metal,
];

#[test]
fn a_program_gives_the_same_after_the_passes_for_every_target() {
    for lang in CODES {
        let shown = result(lang, &plan(lang), PROGRAM);
        let expected = format!("text {}\nout {}\n", hex(b"0\n1\n"), words(&[112, 122]));
        assert_eq!(shown, Ok(expected), "{}", lang.name());
    }
}

#[test]
fn a_parameter_without_a_resource_ends_the_run() {
    for lang in CODES {
        for name in ["out", "picture", "numbers"] {
            let plan = plan(lang);
            let lines = plan.lines();
            let kept = lines.filter(|line| !(line.starts_with("set") && line.ends_with(name)));
            let plan: String = kept.map(|line| format!("{line}\n")).collect();
            let shown = result(lang, &plan, PROGRAM);
            let is_missing =
                matches!(&shown, Err(Stop::Failed(what)) if what.starts_with("nothing is bound"));
            assert!(is_missing, "{} {name}: {shown:?}", lang.name());
        }
    }
}

/// Only a run can tell which elements a program uses.
#[test]
fn an_element_without_a_resource_ends_the_run_that_reads_it() {
    let program = PROGRAM
        .replace(
            "@picture: tex<2d, float> in",
            "@picture: tex<2d, float>[2] in",
        )
        .replace(
            "types void,",
            "types void, tex<2d, float>[2], ptr<uniform, tex<2d, float>[2]>,",
        )
        .replace(
            "%2 = load @picture",
            "%18 = elem_ptr @picture, %1 : ptr<uniform, tex<2d, float>>\n  %2 = load %18",
        );
    let one = plan(Lang::Spirv);
    let both = one.replace(
        "set j 0 1 0 picture",
        "set j 0 1 0 picture\nset j 0 1 1 picture",
    );
    assert!(result(Lang::Spirv, &both, &program).is_ok());
    let shown = result(Lang::Spirv, &one, &program);
    assert!(
        matches!(&shown, Err(Stop::Failed(what)) if what.contains("nothing is bound to")),
        "{shown:?}"
    );
}

/// What a pass makes and the interpreter does not know must not pass for a result.
#[test]
fn an_unknown_instruction_is_not_a_failure_of_the_program() {
    let program = PROGRAM.replace("  store %17", "  abort \"x\"\n  store %17");
    let shown = result(Lang::Spirv, &plan(Lang::Spirv), &program);
    assert!(matches!(shown, Err(Stop::Lacking(_))), "{shown:?}");
}

#[test]
fn a_rule_that_the_passes_break_is_not_a_refusal() {
    let after = |codes: &[Code]| {
        let mut diags = Diags::new();
        for code in codes {
            let place = slag_base::Span::default();
            diags.push(Diag::new(Severity::Error, *code, place, "x"));
        }
        refused(&diags)
    };
    assert_eq!(after(&[]), Ok(()));
    let own = Code::INTERNAL;
    assert!(matches!(after(&[own]), Err(Stop::Failed(_))));
    for code in [Code::UNSUPPORTED, Code::upstream(36107)] {
        assert!(matches!(after(&[code]), Err(Stop::Refused(_))));
        assert!(matches!(after(&[code, own]), Err(Stop::Failed(_))));
    }
}

#[test]
fn mistakes_in_a_plan_are_told() {
    let plan = plan(Lang::Spirv);
    for wrong in [
        plan.replace("run j\n", ""),
        plan.replace("text", "tell"),
        plan.replace("set j 0 0 0 out", "set j 0 0 0 other"),
        plan.replace("show out", "show picture"),
        plan.replace("r32float 2 1 1", "r32float 3 1 1"),
    ] {
        let shown = result(Lang::Spirv, &wrong, PROGRAM);
        assert!(matches!(shown, Err(Stop::Wrong(_))), "{wrong}{shown:?}");
    }
    let shown = run(&plan, |_| Ok(PROGRAM.into()));
    assert!(matches!(shown, Err(Stop::Wrong(_))), "{shown:?}");
}
