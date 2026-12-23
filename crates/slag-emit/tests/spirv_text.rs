//! The text form of SPIR-V, compared with what spirv-dis writes for the same module.

use slag_emit::spirv::{TextOptions, assemble, disassemble};

/// A module with one of everything that decides about names and spacing, as spirv-dis writes it.
const RAW: &str = include_str!("spirv/names.raw.spvasm");
const FRIENDLY: &str = include_str!("spirv/names.friendly.spvasm");

#[test]
fn both_forms_are_those_of_spirv_dis() {
    let mut words = assemble(RAW, (1, 3)).unwrap();
    // The assembler of SPIRV-Tools, which made the module, has a number of its own.
    words[2] = 7 << 16;
    let raw = TextOptions {
        friendly_names: false,
        header: true,
        sections: false,
    };
    assert!(*disassemble(&words, raw).unwrap() == *RAW);
    assert!(*disassemble(&words, TextOptions::default()).unwrap() == *FRIENDLY);
}

#[test]
fn raw_ids_and_no_header() {
    let source = "OpCapability Shader\nOpName %3 \"x\"\n%3 = OpTypeInt 32 0\n";
    let words = assemble(source, (1, 0)).unwrap();
    let raw = TextOptions {
        friendly_names: false,
        header: false,
        sections: false,
    };
    assert_eq!(
        &*disassemble(&words, raw).unwrap(),
        "               OpCapability Shader\n               OpName %3 \"x\"\n          %3 = OpTypeInt 32 0\n"
    );
    assert_eq!(
        &*disassemble(&words, TextOptions::default()).unwrap(),
        "; SPIR-V\n; Version: 1.0\n; Generator: Khronos; 0\n; Bound: 4\n; Schema: 0\n               OpCapability Shader\n               OpName %x \"x\"\n          %x = OpTypeInt 32 0\n"
    );
}

/// People find their way in a long module by these lines, and tests look for them.
#[test]
fn sections_have_headings() {
    let source = "OpCapability Shader\nOpName %1 \"f\"\nOpDecorate %4 Location 0\n%2 = OpTypeVoid\n%3 = OpTypeFunction %2\n%1 = OpFunction %2 None %3\n%5 = OpLabel\nOpReturn\nOpFunctionEnd\n";
    let options = TextOptions {
        header: false,
        sections: true,
        ..TextOptions::default()
    };
    let text = disassemble(&assemble(source, (1, 0)).unwrap(), options).unwrap();
    let lines: Vec<&str> = text.lines().map(str::trim).collect();
    let expected = [
        "OpCapability Shader",
        "",
        "; Debug Information",
        "OpName %f \"f\"",
        "",
        "; Annotations",
        "OpDecorate %4 Location 0",
        "",
        "; Types, variables and constants",
        "%void = OpTypeVoid",
        "%3 = OpTypeFunction %void",
        "",
        "; Function f",
        "%f = OpFunction %void None %3",
        "%5 = OpLabel",
        "OpReturn",
        "OpFunctionEnd",
    ];
    assert_eq!(lines, expected);
}

/// The text of a constant that has the given spelling.
fn constant(ty: &str, value: &str) -> String {
    let words = assemble(&format!("%1 = {ty}\n%2 = OpConstant %1 {value}"), (1, 0)).unwrap();
    let text = disassemble(&words, TextOptions::default()).unwrap();
    text.lines().last().unwrap().trim().to_string()
}

#[test]
fn numbers_look_like_those_of_c() {
    for (ty, value, name) in [
        ("OpTypeFloat 32", "0.100000001", "float_0_100000001"),
        ("OpTypeFloat 32", "6.10351562e-05", "float_6_10351562en05"),
        ("OpTypeFloat 32", "-1.50000003e+20", "float_n1_50000003e_20"),
        ("OpTypeFloat 32", "123456792", "float_123456792"),
        ("OpTypeFloat 32", "-0", "float_n0"),
        ("OpTypeFloat 32", "0x1p+128", "float_0x1p_128"),
        ("OpTypeFloat 32", "0x1.8p+128", "float_0x1_8p_128"),
        ("OpTypeFloat 32", "0x1.0002p-127", "float_0x1_0002pn127"),
        ("OpTypeFloat 16", "0x1.99cp-4", "half_0x1_99cpn4"),
        (
            "OpTypeFloat 64",
            "0.10000000000000001",
            "double_0_10000000000000001",
        ),
        ("OpTypeInt 8 1", "-3", "char_n3"),
        (
            "OpTypeInt 64 0",
            "18446744073709551615",
            "ulong_18446744073709551615",
        ),
    ] {
        let ty_name = name.split('_').next().unwrap();
        assert_eq!(
            constant(ty, value),
            format!("%{name} = OpConstant %{ty_name} {value}")
        );
    }
}

#[test]
fn broken_modules_are_refused() {
    let good = assemble("%1 = OpTypeInt 32 0\n%2 = OpConstant %1 5", (1, 0)).unwrap();
    let with = |change: &dyn Fn(&mut Vec<u32>)| {
        let mut w = good.to_vec();
        change(&mut w);
        disassemble(&w, TextOptions::default())
            .unwrap_err()
            .to_string()
    };
    assert_eq!(
        with(&|w| w[0] = 1),
        "this is not SPIR-V: the first word is 0x00000001 instead of 0x07230203"
    );
    assert_eq!(
        with(&|w| w.truncate(10)),
        "word 9: OpConstant claims 4 words, but 1 are left"
    );
    assert_eq!(
        with(&|w| w[5] = 4 << 16 | 0x7fff),
        "word 5: there is no instruction with the number 32767"
    );
    assert_eq!(
        with(&|w| w[11] = 1),
        "word 9: the id 1 is defined more than once"
    );
}
