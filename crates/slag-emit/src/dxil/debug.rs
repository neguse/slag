//! The records of LLVM's debug information: which field means what, and how the text calls it.

use super::ir::MdId;
use slag_base::{List, Text, list, text};

pub const LOCATION: u32 = 7;
pub const SUBRANGE: u32 = 13;
pub const BASIC_TYPE: u32 = 15;
pub const FILE: u32 = 16;
pub const DERIVED_TYPE: u32 = 17;
pub const COMPOSITE_TYPE: u32 = 18;
pub const SUBROUTINE_TYPE: u32 = 19;
pub const COMPILE_UNIT: u32 = 20;
pub const SUBPROGRAM: u32 = 21;
pub const LEXICAL_BLOCK_FILE: u32 = 23;
pub const LOCAL_VARIABLE: u32 = 28;
pub const EXPRESSION: u32 = 29;

/// The name in the text, then each part in the order of the text: its name, the number of its field, and its kind.
/// Field 0 always says whether the node is distinct.
///
/// Kinds: `m` metadata, `n` the same without room for none, `s` text, `i` number, `z` number with its sign in the lowest bit, `b` truth, `t` tag, `e`
/// encoding, `l` language, `f` flags. A part with a small letter is left out if it is empty or zero.
fn layout(code: u32) -> &'static str {
    match code {
        LOCATION => "DILocation line 1I column 2i scope 3N inlinedAt 4m",
        SUBRANGE => "DISubrange count 1I lowerBound 2z",
        14 => "DIEnumerator name 2S value 1Z",
        BASIC_TYPE => "DIBasicType name 2s size 3i align 4i encoding 5e",
        FILE => "DIFile filename 1S directory 2S",
        DERIVED_TYPE => {
            "DIDerivedType tag 1T name 2s scope 5m file 3m line 4i baseType 6M size 7i align 8i offset 9i flags 10f extraData 11m"
        }
        COMPOSITE_TYPE => {
            "DICompositeType tag 1T name 2s scope 5m file 3m line 4i baseType 6m size 7i align 8i offset 9i flags 10f elements 11m runtimeLang 12i vtableHolder 13m templateParams 14m identifier 15s"
        }
        SUBROUTINE_TYPE => "DISubroutineType flags 1f types 2M",
        COMPILE_UNIT => {
            "DICompileUnit language 1L file 2M producer 3s isOptimized 4b flags 5s runtimeVersion 6I splitDebugFilename 7s emissionKind 8I enums 9m retainedTypes 10m subprograms 11m globals 12m imports 13m dwoId 14i"
        }
        SUBPROGRAM => {
            "DISubprogram name 2s linkageName 3s scope 1M file 4m line 5i type 6m isLocal 7b isDefinition 8b scopeLine 9i containingType 10m virtuality 11i virtualIndex 12i flags 13f isOptimized 14b function 15m templateParams 16m declaration 17m variables 18m"
        }
        22 => "DILexicalBlock scope 1M file 2m line 3i column 4i",
        LEXICAL_BLOCK_FILE => "DILexicalBlockFile scope 1M file 2m discriminator 3I",
        24 => "DINamespace name 3s scope 1M file 2m line 4i",
        25 => "DITemplateTypeParameter name 1s type 2M",
        26 => "DITemplateValueParameter name 2s type 3m value 4M",
        27 => {
            "DIGlobalVariable name 2s linkageName 3s scope 1M file 4m line 5i type 6m isLocal 7b isDefinition 8b variable 9m declaration 10m"
        }
        LOCAL_VARIABLE => {
            "DILocalVariable tag 1T name 3s arg 7i scope 2M file 4m line 5i type 6m flags 8f"
        }
        EXPRESSION => "DIExpression",
        _ => "DINode",
    }
}

pub enum Part {
    Start(&'static str),
    /// The name of a part, whose value comes next. Parts without a name are only listed.
    Name(&'static str),
    Word(Text),
    Node(MdId),
    Text(MdId),
}

fn tag(n: u64) -> Text {
    let known = match n {
        0x01 => "array_type",
        0x02 => "class_type",
        0x04 => "enumeration_type",
        0x0d => "member",
        0x0f => "pointer_type",
        0x10 => "reference_type",
        0x13 => "structure_type",
        0x16 => "typedef",
        0x17 => "union_type",
        0x1c => "inheritance",
        0x24 => "base_type",
        0x26 => "const_type",
        0x2f => "template_type_parameter",
        0x30 => "template_value_parameter",
        0x37 => "restrict_type",
        0x42 => "rvalue_reference_type",
        0x100 => "auto_variable",
        0x101 => "arg_variable",
        _ => return text!("{n}"),
    };
    text!("DW_TAG_{known}")
}

fn encoding(n: u64) -> Text {
    let known = match n {
        1 => "address",
        2 => "boolean",
        4 => "float",
        5 => "signed",
        6 => "signed_char",
        7 => "unsigned",
        8 => "unsigned_char",
        _ => return text!("{n}"),
    };
    text!("DW_ATE_{known}")
}

fn flags(n: u64) -> Text {
    const NAMES: [(u64, &str); 13] = [
        (4, "FwdDecl"),
        (8, "AppleBlock"),
        (16, "BlockByrefStruct"),
        (32, "Virtual"),
        (64, "Artificial"),
        (128, "Explicit"),
        (256, "Prototyped"),
        (512, "ObjcClassComplete"),
        (1024, "ObjectPointer"),
        (2048, "Vector"),
        (4096, "StaticMember"),
        (8192, "LValueReference"),
        (16384, "RValueReference"),
    ];
    let mut out = Text::new();
    let access = ["", "Private", "Protected", "Public"][n as usize & 3];
    let set = NAMES.iter().filter(|f| n & f.0 != 0).map(|f| f.1);
    for name in Some(access)
        .filter(|a| !a.is_empty())
        .into_iter()
        .chain(set)
    {
        out.push_str(if out.is_empty() { "" } else { " | " });
        out.push_str("DIFlag");
        out.push_str(name);
    }
    out
}

fn expression(fields: &[u64]) -> List<Part> {
    let mut out = list![Part::Start("DIExpression")];
    let mut left = 0;
    for &n in fields.iter().skip(1) {
        let (name, operands) = match n {
            _ if left > 0 => {
                left -= 1;
                out.extend([Part::Name(""), Part::Word(text!("{n}"))]);
                continue;
            }
            0x06 => ("DW_OP_deref", 0),
            0x22 => ("DW_OP_plus", 1),
            0x9d => ("DW_OP_bit_piece", 2),
            _ => {
                out.extend([Part::Name(""), Part::Word(text!("{n}"))]);
                continue;
            }
        };
        left = operands;
        out.extend([Part::Name(""), Part::Word(name.into())]);
    }
    out
}

/// The parts of a record as the text has them.
pub fn parts(code: u32, fields: &[u64]) -> List<Part> {
    if code == EXPRESSION {
        return expression(fields);
    }
    let mut words = layout(code).split(' ');
    let mut out = list![Part::Start(words.next().unwrap_or(""))];
    while let (Some(name), Some(spec)) = (words.next(), words.next()) {
        let (at, kind) = spec.split_at(spec.len() - 1);
        let v = at
            .parse()
            .ok()
            .and_then(|i: usize| fields.get(i))
            .copied()
            .unwrap_or(0);
        let kind = kind.as_bytes()[0];
        let node = (v != 0).then(|| MdId(v as u32 - 1));
        let kept = kind.is_ascii_uppercase() || v != 0 || kind == b'b';
        if !kept {
            continue;
        }
        let part = match (kind.to_ascii_lowercase(), node) {
            (b'n', _) => Part::Node(MdId(v as u32)),
            (b'm', Some(n)) => Part::Node(n),
            (b's', Some(n)) => Part::Text(n),
            (b'm', None) => Part::Word("null".into()),
            (b's', None) => Part::Word("\"\"".into()),
            (b'b', _) => Part::Word(text!("{}", v != 0)),
            (b'z', _) if v & 1 == 0 => Part::Word(text!("{}", v >> 1)),
            (b'z', _) => Part::Word(text!("-{}", v >> 1)),
            (b't', _) => Part::Word(tag(v)),
            (b'e', _) => Part::Word(encoding(v)),
            (b'l', _) if v == 4 => Part::Word("DW_LANG_C_plus_plus".into()),
            (b'f', _) => Part::Word(flags(v)),
            _ => Part::Word(text!("{v}")),
        };
        out.extend([Part::Name(name), part]);
    }
    out
}

/// The nodes that a record refers to, in the order of its fields.
pub fn nodes(code: u32, fields: &[u64]) -> List<MdId> {
    // The number of the field, and what to take off its value.
    let mut at: List<(usize, u64)> = list![];
    if code != EXPRESSION {
        for spec in layout(code).split(' ').skip(2).step_by(2) {
            let (i, kind) = spec.split_at(spec.len() - 1);
            if kind.eq_ignore_ascii_case("m") || kind == "N" {
                at.extend(i.parse().ok().map(|i| (i, u64::from(kind != "N"))));
            }
        }
    }
    at.sort();
    let refs = at
        .iter()
        .filter_map(|&(i, less)| fields.get(i)?.checked_sub(less));
    refs.map(|v| MdId(v as u32)).collect()
}
