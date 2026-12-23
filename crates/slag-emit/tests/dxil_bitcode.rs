//! The bitcode and the container of DXIL: what is written can be read again, and damaged files are refused.

use slag_base::{List, list};
use slag_emit::dxil::ir::*;
use slag_emit::dxil::{container, print, read, write};

/// A module with one of most things: a loop with a value that comes later, constants, calls, attributes and metadata.
fn sample() -> Module {
    let mut m = Module::new();
    m.triple = "dxil-ms-dx".into();
    m.layout = "e-m:e-p:32:32".into();
    let void = m.add_type(Ty::Void);
    let word = m.int(32);
    let float = m.add_type(Ty::Float);
    let array = m.add_type(Ty::Array(3, float));
    let ptr = m.ptr(array, 0);
    let elem = m.ptr(float, 0);
    let half = m.add_const(Const::Float(float, 0x3f00_0000));
    let tenth = m.add_const(Const::Float(float, 0x3dcc_cccd));
    let nan = m.add_const(Const::Float(float, 0x7fc0_0000));
    let init = m.add_const(Const::Aggregate(array, list![half, tenth, nan]));
    let table = m.vars.push(Var {
        name: "table".into(),
        ty: array,
        ptr,
        space: 0,
        constant: true,
        init: Some(init),
        linkage: INTERNAL,
        align: 3,
        unnamed_addr: true,
    });
    let ty = m.add_type(Ty::Func {
        ret: float,
        params: list![word, float],
        varargs: false,
    });
    let of = m.ptr(ty, 0);
    let mut sin = Function::new("dx.op.unary.f32".into(), ty, of);
    let kinds = list![
        Attribute::Kind(attribute::NO_UNWIND),
        Attribute::Kind(attribute::READ_NONE)
    ];
    sin.attributes = m.attribute_set(list![(u32::MAX, kinds)]);
    let sin = m.funcs.push(sin);
    let ty = m.add_type(Ty::Func {
        ret: void,
        params: list![],
        varargs: false,
    });
    let of = m.ptr(ty, 0);
    let mut f = Function::new("ma\"in".into(), ty, of);
    let (zero, one, ten) = (m.int_const(32, 0), m.int_const(32, 1), m.int_const(32, 10));
    let code = m.int_const(32, 13);
    let bit = m.int(1);
    for _ in 0..3 {
        f.blocks.push(list![]);
    }
    let b = |n: u32| Value::Block(BlockId(n));
    let i = |n: u32| Value::Inst(InstId(n));
    let mut add = |block: u32, op: Op, ty: TyId, args: &[Value], flags: u8, inner: Option<TyId>| {
        let at = (f.args.len() as u32, args.len() as u32);
        f.args.extend_from_slice(args);
        let id = f.insts.push(Inst {
            op,
            ty,
            args: at,
            flags,
            align: 0,
            inner,
            loc: None,
        });
        f.blocks[BlockId(block)].push(id);
    };
    add(0, Op::Br, void, &[b(1)], 0, None);
    add(1, Op::Phi, word, &[zero, b(0), i(5), b(1)], 0, None);
    add(
        1,
        Op::Gep,
        elem,
        &[Value::Var(table), zero, i(1)],
        flag::INBOUNDS,
        Some(array),
    );
    add(1, Op::Load, float, &[i(2)], 0, None);
    add(1, Op::Call(sin), float, &[code, i(3)], 0, None);
    add(
        1,
        Op::Binary(Binary::Add),
        word,
        &[i(1), one],
        flag::NUW | flag::NSW,
        None,
    );
    add(1, Op::Cmp(Pred::Ult), bit, &[i(5), ten], 0, None);
    add(1, Op::Br, void, &[b(1), b(2), i(6)], 0, None);
    add(2, Op::Ret, void, &[], 0, None);
    f.names.insert(b(2), "done".into());
    let hint = m.md_text("precise");
    let node = m.md_node(list![Some(hint), None]);
    m.kinds = FIXED_KINDS.iter().map(|&k| k.into()).collect();
    let kind = m.kind("dx.precise");
    f.attached.push((InstId(4), kind, node));
    m.funcs.push(f);
    let minus = m.md_int(8, 0xfd);
    let list = m.md_node(list![Some(node), Some(minus)]);
    m.add_named("dx.test", list);
    m
}

const TEXT: &str = r#"target datalayout = "e-m:e-p:32:32"
target triple = "dxil-ms-dx"

@table = internal unnamed_addr constant [3 x float] [float 5.000000e-01, float 0x3FB99999A0000000, float 0x7FF8000000000000], align 4

; Function Attrs: nounwind readnone
declare float @dx.op.unary.f32(i32, float) #0

define void @"ma\22in"() {
  br label %1

; <label>:1                                       ; preds = %1, %0
  %2 = phi i32 [ 0, %0 ], [ %6, %1 ]
  %3 = getelementptr inbounds [3 x float], [3 x float]* @table, i32 0, i32 %2
  %4 = load float, float* %3
  %5 = call float @dx.op.unary.f32(i32 13, float %4), !dx.precise !1  ; Sin(value)
  %6 = add nuw nsw i32 %2, 1
  %7 = icmp ult i32 %6, 10
  br i1 %7, label %1, label %done

done:                                             ; preds = %1
  ret void
}

attributes #0 = { nounwind readnone }

!dx.test = !{!0}

!0 = !{!1, i8 -3}
!1 = !{!"precise", null}
"#;

fn bytes(words: &[u32]) -> Vec<u8> {
    words.iter().flat_map(|w| w.to_le_bytes()).collect()
}

#[test]
fn a_module_reads_back_as_it_was_written() {
    let m = sample();
    assert_eq!(print(&m).as_str(), TEXT);
    let first = write(&m);
    let again = read(&bytes(&first)).expect("own bitcode");
    assert_eq!(print(&again).as_str(), TEXT);
    // Reading drops nothing, so a second round gives the same bits.
    assert_eq!(print(&read(&bytes(&write(&again))).unwrap()).as_str(), TEXT);
}

#[test]
fn damaged_bitcode_is_refused_without_a_panic() {
    let whole = bytes(&write(&sample()));
    for n in 0..whole.len() {
        let _ = read(&whole[..n]).map(|m| print(&m));
    }
    for bit in 0..whole.len() * 8 {
        let mut b = whole.clone();
        b[bit / 8] ^= 1 << (bit % 8);
        let _ = read(&b).map(|m| print(&m));
    }
}

#[test]
fn a_container_has_the_digest_that_the_runtime_checks() {
    // The lengths reach both forms of the last block.
    for n in [0, 4, 24, 36, 40, 44, 100] {
        let part: List<u8> = (0..n).collect();
        let c = container::pack(&[(*b"TEST", part.clone())]);
        let parts = container::unpack(&c).expect("own container");
        assert_eq!(parts.len(), 1);
        assert_eq!(parts[0].1, &part[..]);
        for i in 0..c.len() {
            let mut bad = c.clone();
            bad[i] ^= 1;
            assert!(container::unpack(&bad).is_none(), "byte {i} of {n}");
        }
    }
    // Fixed, because a runtime compares the digest with its own.
    let empty = container::pack(&[]);
    let digest = [
        254, 134, 7, 76, 64, 47, 194, 233, 14, 15, 79, 163, 191, 6, 91, 192,
    ];
    assert_eq!(empty[4..20], digest);
}
