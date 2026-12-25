//! The names by which a linker for Direct3D finds functions.
//!
//! They tell the types of the result and of all parameters, in the way in which the C++ compilers of Microsoft do it.
//! The linker compares nothing else, so a wrong letter means that a function is not found, or that another one is.

use slag_base::{List, Text, text};
use slag_ir::Scalar;

/// As many names and types of one function are remembered, because a single digit tells which one comes again.
const REMEMBERED: usize = 10;

/// A type as the name of a function tells it.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct Spelled {
    /// The lengths of an array, and of the arrays in it.
    pub lengths: List<u32>,
    pub of: Of,
}

/// What is not an array.
#[derive(Clone, PartialEq, Eq, Debug)]
pub enum Of {
    Nothing,
    Number(Scalar),
    Vector(Scalar, u32),
    /// The numbers of rows and of columns. How they lie in memory is not a part of the name.
    Matrix(Scalar, u32, u32),
    Struct(Text),
}

/// The type of a parameter, and whether the function gives something back in it.
pub type Passed = (Spelled, bool);

/// The name of a function that is in no namespace.
pub fn linked_name(name: &str, result: &Spelled, params: &[Passed]) -> Text {
    let mut w = Writer::default();
    // The first character tells LLVM to leave the name as it is.
    w.out.push_str("\u{1}?");
    w.name(name.into());
    w.out.push_str("@YA");
    match &result.of {
        _ if !result.lengths.is_empty() => {
            w.out.push_str("$$B");
            w.array(result, "");
        }
        Of::Nothing | Of::Number(_) => w.one(&result.of),
        _ => {
            w.out.push_str("?A");
            w.one(&result.of);
        }
    }
    for p in params {
        w.param(p);
    }
    w.out.push_str(if params.is_empty() { "XZ" } else { "@Z" });
    w.out
}

/// A name in the making.
#[derive(Default)]
struct Writer {
    out: Text,
    names: List<Text>,
    types: List<Passed>,
}

impl Writer {
    fn digit(&mut self, n: usize) {
        self.out.push((b'0' + n as u8) as char);
    }
    /// A number: a digit that is one less, or digits from `A` to `P` up to an end.
    fn number(&mut self, n: u32) {
        if (1..=10).contains(&n) {
            self.digit(n as usize - 1);
            return;
        }
        let digits = (0..8).rev().map(|k| n >> (4 * k) & 15);
        let mut digits = digits.skip_while(|&d| d == 0).peekable();
        if digits.peek().is_none() {
            self.out.push('A');
        }
        for d in digits {
            self.out.push((b'A' + d as u8) as char);
        }
        self.out.push('@');
    }
    fn name(&mut self, name: Text) {
        if let Some(n) = self.names.iter().position(|k| *k == name) {
            self.digit(n);
            return;
        }
        self.out.push_str(&name);
        self.out.push('@');
        if self.names.len() < REMEMBERED {
            self.names.push(name);
        }
    }
    fn one(&mut self, of: &Of) {
        let (kind, name) = match of {
            Of::Nothing => return self.out.push('X'),
            Of::Number(s) => return self.out.push_str(letters(*s)),
            Of::Vector(s, n) => ('V', template("vector", *s, &[*n])),
            Of::Matrix(s, rows, cols) => ('V', template("matrix", *s, &[*rows, *cols])),
            Of::Struct(name) => ('U', name.clone()),
        };
        self.out.push(kind);
        self.name(name);
        self.out.push('@');
    }
    /// An array. `word` stands before the type of its elements.
    fn array(&mut self, t: &Spelled, word: &str) {
        self.out.push('Y');
        self.number(t.lengths.len() as u32);
        for &n in &t.lengths {
            self.number(n);
        }
        self.out.push_str(word);
        self.one(&t.of);
    }
    fn param(&mut self, p: &Passed) {
        if let Some(n) = self.types.iter().position(|k| k == p) {
            self.digit(n);
            return;
        }
        let start = self.out.len();
        let (t, gives) = p;
        match &t.of {
            _ if !t.lengths.is_empty() => self.array(t, if *gives { "$$CA" } else { "" }),
            // The function gets the address of a struct in any case.
            Of::Struct(_) => self.one(&t.of),
            _ => {
                if *gives {
                    self.out.push_str("AIA");
                }
                self.one(&t.of);
            }
        }
        // A single letter needs no shorter form.
        if self.out.len() - start > 1 && self.types.len() < REMEMBERED {
            self.types.push(p.clone());
        }
    }
}

/// The name of a type of HLSL that has other types and numbers as its arguments.
fn template(name: &str, s: Scalar, sizes: &[u32]) -> Text {
    let mut w = Writer::default();
    w.out.push_str(&text!("?${name}@{}", letters(s)));
    for &n in sizes {
        w.out.push_str("$0");
        w.number(n);
    }
    w.out
}

fn letters(s: Scalar) -> &'static str {
    match s {
        Scalar::Bool => "_N",
        Scalar::I8 => "C",
        Scalar::U8 => "E",
        Scalar::I16 => "F",
        Scalar::U16 => "G",
        Scalar::I32 => "H",
        Scalar::U32 => "I",
        Scalar::I64 => "_J",
        Scalar::U64 => "_K",
        Scalar::F16 => "$f16@",
        Scalar::F32 => "M",
        Scalar::F64 => "N",
        // HLSL has no such types, so nobody can pass them.
        Scalar::E4M3 | Scalar::E5M2 | Scalar::BFloat16 => "",
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use Scalar::*;

    /// Reads types in the form of HLSL, such as `inout float2x3[2]`. Names of structs start with a capital letter or `f`.
    fn passed(s: &str) -> Passed {
        let (gives, s) = match s.trim().split_once(' ') {
            Some((_, rest)) => (true, rest),
            None => (false, s.trim()),
        };
        let mut parts = s.split('[');
        let name = parts.next().unwrap();
        let lengths = parts.map(|l| l.trim_end_matches(']').parse().unwrap());
        let lengths = lengths.collect();
        let numbers = [
            ("bool", Bool),
            ("int64_t", I64),
            ("uint64_t", U64),
            ("int16_t", I16),
            ("uint16_t", U16),
            ("float16_t", F16),
            ("half", F16),
            ("float", F32),
            ("double", F64),
            ("uint", U32),
            ("int", I32),
        ];
        let known = numbers.iter().find_map(|&(word, s)| {
            let size = name.strip_prefix(word)?;
            let size: List<u32> = match size {
                "" => List::new(),
                _ => {
                    let sizes: Option<List<u32>> =
                        size.split('x').map(|n| n.parse().ok()).collect();
                    sizes?
                }
            };
            Some(match size[..] {
                [] => Of::Number(s),
                [n] => Of::Vector(s, n),
                [r, c] => Of::Matrix(s, r, c),
                _ => return None,
            })
        });
        let of = match name {
            "void" => Of::Nothing,
            _ => known.unwrap_or(Of::Struct(name.into())),
        };
        (Spelled { lengths, of }, gives)
    }

    /// What DXC calls the functions, which has written these names itself.
    #[test]
    fn names_are_those_of_the_compiler() {
        let cases = [
            ("nothing", "void", "", r"?nothing@@YAXXZ"),
            ("foo", "int", "int", r"?foo@@YAHH@Z"),
            ("f01", "void", "A, A", r"?f01@@YAXUA@@0@Z"),
            ("f02", "void", "inout A, out A", r"?f02@@YAXUA@@0@Z"),
            (
                "f03",
                "void",
                "A, inout A, inout A, A",
                r"?f03@@YAXUA@@U1@10@Z",
            ),
            (
                "f04",
                "void",
                "int[2], int[2], inout int[2], out int[2]",
                r"?f04@@YAXY01H0Y01$$CAH1@Z",
            ),
            (
                "f05",
                "void",
                "inout float, out float, float",
                r"?f05@@YAXAIAM0M@Z",
            ),
            (
                "f06",
                "void",
                "float2, float2, inout float2, out float2, float2",
                r"?f06@@YAXV?$vector@M$01@@0AIAV1@10@Z",
            ),
            (
                "f07",
                "void",
                "bool, bool, int64_t, int64_t, int16_t, int16_t",
                r"?f07@@YAX_N0_J1FF@Z",
            ),
            (
                "f08",
                "void",
                "float16_t, float16_t, inout float16_t, float16_t2",
                r"?f08@@YAX$f16@0AIA$f16@V?$vector@$f16@$01@@@Z",
            ),
            ("f09", "A", "A, A", r"?f09@@YA?AUA@@U1@0@Z"),
            (
                "f10",
                "float2",
                "float2, float2",
                r"?f10@@YA?AV?$vector@M$01@@V1@0@Z",
            ),
            (
                "f11",
                "void",
                "A[2], B[2], A[2], A[3]",
                r"?f11@@YAXY01UA@@Y01UB@@0Y02U1@@Z",
            ),
            (
                "f12",
                "void",
                "int2[2], int2[2], int2",
                r"?f12@@YAXY01V?$vector@H$01@@0V1@@Z",
            ),
            ("f13_", "f13", "f13, float", r"?f13_@@YA?AUf13@@U1@M@Z"),
            (
                "f15",
                "void",
                "int[1], int[10], int[11], int[16], int[17], int[300], int[2][3][4]",
                r"?f15@@YAXY00HY09HY0L@HY0BA@HY0BB@HY0BCM@HY2123H@Z",
            ),
            (
                "f16",
                "void",
                "double, double, uint64_t, uint64_t, bool2, bool2, bool, bool",
                r"?f16@@YAXNN_K0V?$vector@_N$01@@1_N2@Z",
            ),
            (
                "f17",
                "void",
                "float2x3, float2x3, inout float2x3, inout float2x3",
                r"?f17@@YAXV?$matrix@M$01$02@@0AIAV1@1@Z",
            ),
            (
                "f18",
                "void",
                "A, B, inout B, int2, B, int2",
                r"?f18@@YAXUA@@UB@@U2@V?$vector@H$01@@13@Z",
            ),
            (
                "m03",
                "int2x2",
                "uint2x2[2]",
                r"?m03@@YA?AV?$matrix@H$01$01@@Y01V?$matrix@I$01$01@@@Z",
            ),
            ("m04", "S[2]", "S", r"?m04@@YA$$BY01US@@U1@@Z"),
            (
                "m08",
                "void",
                "uint, uint2, half, half, half2",
                r"?m08@@YAXIV?$vector@I$01@@$f16@1V?$vector@$f16@$01@@@Z",
            ),
            (
                "change",
                "Outer_0",
                "Outer_0, inout Outer_0, Inner_0",
                r"?change@@YA?AUOuter_0@@U1@U1@UInner_0@@@Z",
            ),
            (
                "sum",
                "int",
                "int[4], out float2[2], inout bool, inout bool2",
                r"?sum@@YAHY03HY01$$CAV?$vector@M$01@@AIA_NAIAV?$vector@_N$01@@@Z",
            ),
            (
                "grid",
                "float",
                "float4x4, inout float4x4, bool2x2",
                r"?grid@@YAMV?$matrix@M$03$03@@AIAV1@V?$matrix@_N$01$01@@@Z",
            ),
            ("list", "int[4]", "int", r"?list@@YA$$BY03HH@Z"),
            (
                "arrays",
                "void",
                "bool[2], float3x2[2], inout float3x2[3], uint[2][3], inout Bits[2]",
                r"?arrays@@YAXY01_NY01V?$matrix@M$02$01@@Y02$$CAV1@Y112IY01$$CAUBits@@@Z",
            ),
            ("table", "int[2][3]", "int", r"?table@@YA$$BY112HH@Z"),
            (
                "m05",
                "float2[3]",
                "float2",
                r"?m05@@YA$$BY02V?$vector@M$01@@V1@@Z",
            ),
            (
                "m06",
                "float2x3[2]",
                "float2x3",
                r"?m06@@YA$$BY01V?$matrix@M$01$02@@V1@@Z",
            ),
            ("m07", "bool[2]", "bool", r"?m07@@YA$$BY01_N_N@Z"),
            (
                "bits",
                "Bits",
                "Bits, inout Bits",
                r"?bits@@YA?AUBits@@U1@U1@@Z",
            ),
            (
                "small",
                "uint16_t",
                "uint16_t, int16_t, int16_t2, inout uint16_t, inout int16_t",
                r"?small@@YAGGFV?$vector@F$01@@AIAGAIAF@Z",
            ),
            (
                "one",
                "float1",
                "float1, float1x1, int1x1, float1x4, float4x1",
                r"?one@@YA?AV?$vector@M$00@@V1@V?$matrix@M$00$00@@V?$matrix@H$00$00@@V?$matrix@M$00$03@@V?$matrix@M$03$00@@@Z",
            ),
        ];
        for (name, result, params, expected) in cases {
            let params: List<Passed> = match params {
                "" => List::new(),
                _ => params.split(',').map(passed).collect(),
            };
            let made = linked_name(name, &passed(result).0, &params);
            assert_eq!(made, text!("\u{1}{expected}"), "{name}");
        }
    }

    /// Only ten names and ten types are remembered.
    #[test]
    fn what_comes_after_ten_is_written_in_full() {
        let params = "int2, int3, int4, float2, float3, float4, bool2, uint2, uint3, uint4, uint4, uint4, bool3, bool3";
        let params: List<Passed> = params.split(',').map(passed).collect();
        let made = linked_name("f14", &passed("void").0, &params);
        let end = "V?$vector@I$03@@99V?$vector@_N$02@@V?$vector@_N$02@@@Z";
        assert!(made.ends_with(end), "{made}");
    }
}
