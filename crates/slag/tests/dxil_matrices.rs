//! What a program for Direct3D tells the runtime about its matrices, so that it can ask the driver for them.

use slag::base::{List, Text};
use slag::emit::dxil;
use slag::ir::{Lang, Platform, Stage};
use slag::{Code, CodeTarget, EntryRequest, Profile, Target};

const SOURCE: &str = "
ByteAddressBuffer weights;
RWByteAddressBuffer sums;
typedef CoopVecComponentType Kind;
typedef CoopVecMatrixLayout Order;

[shader(\"compute\")]
[numthreads(1, 1, 1)]
void multiply()
{
    let x = coopVecLoad<8, half>(weights);
    let a = coopVecMatMul<float, 4>(x, Kind::Float16, weights, 0, Kind::Float16, Order::RowMajor, false, 16);
    let b = coopVecMatMul<float, 6>(x, Kind::Float16, weights, 0, Kind::Float16, Order::InferencingOptimal, true, 0);
    let c = coopVecMatMulPacked<int, 4>(coopVecLoad<2, uint>(weights), Kind::UnsignedInt8Packed, 8, weights, 0, Kind::SignedInt8, Order::InferencingOptimal, false, 0);
    a.store(sums, 0);
    b.store(sums, 64);
    c.store(sums, 128);
}
[shader(\"compute\")]
[numthreads(1, 1, 1)]
void accumulate()
{
    let x = coopVecLoad<8, half>(weights);
    coopVecOuterProductAccumulate(x, x, sums, 0, 0, Order::TrainingOptimal, Kind::FloatE4M3);
    coopVecReduceSumAccumulate(x, sums, 256);
}
[shader(\"compute\")]
[numthreads(1, 1, 1)]
void neither()
{
    sums.Store(0, 1);
}
";

const F16: u32 = 8;
const F32: u32 = 9;
const I32: u32 = 4;
const I8: u32 = 19;
const U8: u32 = 20;
const E4M3: u32 = 21;

/// The words of a part of the container.
fn part(entry: Option<&str>, name: &[u8; 4]) -> Vec<u32> {
    let mut request = crate::common::request("main.slang");
    if let Some(entry) = entry {
        request.entries.push(EntryRequest {
            module: 0,
            name: Text::from(entry),
            stage: Some(Stage::Compute),
            arguments: List::new(),
        });
    }
    let mut platform = Platform::new(Lang::Dxil);
    platform.version = (6, 10);
    let mut target = CodeTarget::new(platform);
    target.profile = Profile::named("sm_6_10");
    request.targets = [Target::Code(target)].into();
    let answer = crate::common::session(&[("main.slang", SOURCE)]).compile(&request);
    let [Code::Dxil(container)] = &answer.outputs[0].code[..] else {
        panic!("{}", crate::common::pages(&answer));
    };
    let parts = dxil::container::unpack(container).unwrap();
    let part = parts.iter().find(|p| &p.0 == name).unwrap().1;
    let (words, _) = part.as_chunks::<4>();
    words.iter().map(|w| u32::from_le_bytes(*w)).collect()
}

/// A row with the kinds of up to three things and some bits.
fn row(kinds: [u32; 4]) -> u32 {
    kinds.iter().rev().fold(0, |n, k| n << 8 | k)
}

#[test]
fn a_program_lists_the_products_that_the_driver_has_to_know() {
    const OTHER_ORDER: u32 = 2;
    const TRANSPOSED: u32 = 1;
    const IN_BUFFER: u32 = 1;
    let ends_with = |entry: &str, expected: &[u32]| {
        let words = part(Some(entry), b"PSV0");
        assert_eq!(&words[words.len() - expected.len()..], expected);
        // The last of the numbers about the whole program says whether these tables are there.
        assert_eq!((words[0], words[words[0] as usize / 4]), (60, 1));
    };
    // The size of the head, and the rows of seven tables. The third is about products with vectors.
    let mut products = vec![28, 0, 0, 2, 0, 0, 0, 0, 4];
    products.push(row([I32, I8, U8, 0]));
    products.push(row([F32, F16, F16, OTHER_ORDER | TRANSPOSED]));
    ends_with("multiply", &products);
    let mut sums = vec![28, 0, 0, 0, 0, 0, 1, 2];
    sums.extend([4, row([E4M3, F16, 0, 0])]);
    sums.extend([4, row([F16, IN_BUFFER, 0, 0]), row([E4M3, IN_BUFFER, 0, 0])]);
    ends_with("accumulate", &sums);
    let words = part(Some("neither"), b"PSV0");
    assert_eq!(words[words[0] as usize / 4], 0);
}

#[test]
fn a_library_says_it_for_each_function() {
    let words = part(None, b"RDAT");
    let tables = &words[2..2 + words[1] as usize];
    let table = |number: u32| {
        let mut all = tables.iter().map(|at| &words[*at as usize / 4..]);
        let table = all.find(|t| t[0] == number).unwrap();
        &table[2..2 + table[1] as usize / 4]
    };
    let lists = table(2);
    let list = |at: u32| {
        let count = lists[at as usize] as usize;
        lists[at as usize + 1..].iter().take(count).copied()
    };
    // Each function names its rows in a table of pairs: what they are about, and a list of rows in the table about that.
    let functions = table(4);
    let size = functions[1] as usize / 4;
    let about = functions[2..]
        .chunks_exact(size)
        .map(|f| match f[size - 1] {
            u32::MAX => vec![],
            at => {
                let pairs = list(at).map(|k| &table(22)[2 + 2 * k as usize..][..2]);
                pairs.map(|p| (p[0], list(p[1]).count())).collect()
            }
        });
    const VECTORS: u32 = 2;
    const OUTER: u32 = 5;
    const SUMS: u32 = 6;
    let expected = [vec![(VECTORS, 2)], vec![(OUTER, 1), (SUMS, 2)], vec![]];
    assert_eq!(about.collect::<Vec<_>>(), expected);
}
