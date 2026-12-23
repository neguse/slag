//! Every instruction that computes a value from values.

mod common;
use common::{room, run, table};

#[test]
fn integers_wrap_around() {
    table(
        "
        add int(2147483647), int(1) : int = -2147483648
        add uint(4294967295), uint(2) : uint = 1
        add int8_t(127), int8_t(1) : int8_t = -128
        add uint8_t(255), uint8_t(1) : uint8_t = 0
        add int16_t(-32768), int16_t(-1) : int16_t = 32767
        add uint64_t(18446744073709551615), uint64_t(1) : uint64_t = 0
        add const<int3>{int(1), int(2), int(3)}, const<int3>{int(10), int(20), int(-30)} : int3 = 11 22 -27
        add const<int2x2>{const<int2>{int(1), int(2)}, const<int2>{int(3), int(4)}}, zero<int2x2> : int2x2 = 1 2 3 4
        sub uint(0), uint(1) : uint = 4294967295
        sub int64_t(-9223372036854775808), int64_t(1) : int64_t = 9223372036854775807
        mul int(65536), int(65536) : int = 0
        mul uint16_t(300), uint16_t(300) : uint16_t = 24464
        mul int64_t(-3), int64_t(5) : int64_t = -15
        neg int(-2147483648) : int = -2147483648
        neg uint(1) : uint = 4294967295
        neg const<int16_t2>{int16_t(5), int16_t(-32768)} : int16_t2 = -5 -32768
        div int(-7), int(2) : int = -3
        div int(-2147483648), int(-1) : int = -2147483648
        div uint(4294967289), uint(2) : uint = 2147483644
        div uint64_t(18446744073709551615), uint64_t(10) : uint64_t = 1844674407370955161
        rem int(-7), int(2) : int = -1
        rem int(7), int(-2) : int = 1
        rem int(-2147483648), int(-1) : int = 0
        rem uint(7), uint(4) : uint = 3
        div int(5), int(0) : int = 0
        rem int(5), int(0) : int = 5
        mad int(3), int(4), int(-5) : int = 7
        ",
    );
}

#[test]
fn bits() {
    table(
        "
        bitnot uint(1) : uint = 4294967294
        bitnot int8_t(0) : int8_t = -1
        bitnot uint16_t(1) : uint16_t = 65534
        bitand int(-1), int(255) : int = 255
        bitor uint(5), uint(8) : uint = 13
        bitxor const<uint2>{uint(5), uint(1)}, const<uint2>{uint(1), uint(1)} : uint2 = 4 0
        shl uint(1), uint(31) : uint = 2147483648
        shl uint(1), uint(33) : uint = 2
        shl int8_t(64), int8_t(1) : int8_t = -128
        shl int16_t(1), int16_t(-1) : int16_t = -32768
        shr int(-8), int(1) : int = -4
        shr int(-8), int(33) : int = -4
        shr uint(4294967288), uint(1) : uint = 2147483644
        shr uint8_t(128), uint8_t(7) : uint8_t = 1
        shr int64_t(-1), int64_t(63) : int64_t = -1
        shr uint64_t(18446744073709551615), uint64_t(63) : uint64_t = 1
        countbits uint(4294967295) : uint = 32
        countbits int8_t(-1) : uint = 8
        countbits int64_t(-1) : uint = 64
        countbits const<uint2>{uint(0), uint(7)} : uint2 = 0 3
        reversebits uint(1) : uint = 2147483648
        reversebits int8_t(1) : int8_t = -128
        reversebits uint16_t(3) : uint16_t = 49152
        reversebits uint64_t(1) : uint64_t = 9223372036854775808
        firstbithigh uint(0) : uint = 4294967295
        firstbithigh uint(1) : uint = 0
        firstbithigh uint(4294967295) : uint = 31
        firstbithigh int(-1) : uint = 4294967295
        firstbithigh int(-2) : uint = 0
        firstbithigh int(-2147483648) : int = 30
        firstbithigh int(0) : int = -1
        firstbithigh uint64_t(1099511627776) : uint = 40
        firstbithigh int16_t(-256) : uint = 7
        firstbitlow uint(0) : uint = 4294967295
        firstbitlow uint(48) : uint = 4
        firstbitlow int8_t(-128) : uint = 7
        firstbitlow uint64_t(1099511627776) : uint = 40
        bitfield_extract uint(43981), uint(4), uint(8) : uint = 188
        bitfield_extract int(43981), uint(4), uint(8) : int = -68
        bitfield_extract uint(4294967295), uint(0), uint(32) : uint = 4294967295
        bitfield_extract int(-1), uint(5), uint(0) : int = 0
        bitfield_insert uint(4294967295), uint(0), uint(8), uint(16) : uint = 4278190335
        bitfield_insert uint(0), uint(4294967295), uint(4), uint(4) : uint = 240
        bitfield_insert int(0), int(-1), uint(0), uint(32) : int = -1
        bitfield_insert uint(5), uint(7), uint(3), uint(0) : uint = 5
        mul_wide uint(4294967295), uint(4294967295) : uint, uint = 1 ; 4294967294
        mul_wide int(-1), int(5) : int, int = -5 ; -1
        mul_wide int(-2147483648), int(-2147483648) : int, int = 0 ; 1073741824
        mul_wide uint64_t(18446744073709551615), uint64_t(16) : uint64_t, uint64_t = 18446744073709551600 ; 15
        ",
    );
}

#[test]
fn floats_follow_ieee_754() {
    table(
        "
        add float(0.1), float(0.2) : float = 0.3
        add float(16777216.0), float(1.0) : float = 16777216
        add double(0.1), double(0.2) : double = 0.30000000000000004
        add half(2048.0), half(1.0) : half = 2048
        add half(65504.0), half(16.0) : half = inf
        add half(65504.0), half(15.0) : half = 65504
        add float(0.0), float(-0.0) : float = 0.0
        add float(-0.0), float(-0.0) : float = -0.0
        add float(0x7f800000), float(0xff800000) : float = nan
        add float(0xffc12345), float(1.0) : float = nan
        sub float(1.0), float(1.0) : float = 0.0
        sub float(1e-45), float(3e-45) : float = -1e-45
        mul float(1e-30), float(1e-10) : float = 1e-40
        mul float(3e38), float(10.0) : float = inf
        mul half(0.0001), half(0.0001) : half = 0
        mul half(0.001), half(0.001) : half = 0x11
        mul const<float2>{float(2.0), float(-3.0)}, const<float2>{float(0.5), float(0.0)} : float2 = 1 -0.0
        div float(1.0), float(3.0) : float = 0.33333334
        div float(1.0), float(-0.0) : float = -inf
        div float(0.0), float(0.0) : float = nan
        div double(1.0), double(3.0) : double = 0.3333333333333333
        rem float(5.5), float(-2.0) : float = 1.5
        rem float(-5.5), float(2.0) : float = -1.5
        rem float(1e30), float(3.0) : float = 0
        rem float(1e30), float(7.0) : float = 1
        rem float(-4.0), float(2.0) : float = -0.0
        rem float(1.0), float(0.0) : float = nan
        rem float(1.0), float(0x7f800000) : float = 1
        rem double(1e300), double(7.0) : double = 1
        neg float(0.0) : float = -0.0
        neg half(1.5) : half = -1.5
        abs float(-0.0) : float = 0
        abs int(-2147483648) : int = -2147483648
        abs const<int2>{int(-3), int(3)} : int2 = 3 3
        sign float(-0.0) : float = 0
        sign float(-1e-45) : float = -1
        sign double(5.0) : double = 1
        sign int(-9) : int = -1
        sign int8_t(0) : int8_t = 0
        fma float(1.0000001), float(1.0000001), float(-1.0000002) : float = 1.4210855e-14
        mad float(1.0000001), float(1.0000001), float(-1.0000002) : float = 0
        fma double(3.0), double(4.0), double(5.0) : double = 17
        fma half(255.875), half(256.0), half(-65504.0) : half = 0
        ",
    );
}

#[test]
fn rounding_and_simple_functions() {
    table(
        "
        floor float(-1.5) : float = -2
        floor float(-0.0) : float = -0.0
        ceil float(-0.5) : float = -0.0
        ceil double(4503599627370495.5) : double = 4503599627370496
        round float(0.5) : float = 0
        round float(1.5) : float = 2
        round float(2.5) : float = 2
        round float(-2.5) : float = -2
        round float(-0.25) : float = -0.0
        round double(4503599627370497.0) : double = 4503599627370497
        round half(3.5) : half = 4
        trunc float(-1.9) : float = -1
        trunc float(1e20) : float = 1e20
        frac float(-0.25) : float = 0.75
        frac float(3.75) : float = 0.75
        frac float(-1e-10) : float = 1
        saturate float(1.5) : float = 1
        saturate float(-1.5) : float = 0
        saturate float(0x7fc00000) : float = 0
        rcp float(4.0) : float = 0.25
        rcp float(3.0) : float = 0.33333334
        isnan const<float3>{float(0x7fc00000), float(1.0), float(0x7f800000)} : bool3 = true false false
        isinf const<float3>{float(0x7fc00000), float(1.0), float(0xff800000)} : bool3 = false false true
        isfinite const<float3>{float(0x7fc00000), float(1.0), float(0xff800000)} : bool3 = false true false
        min float(1.0), float(2.0) : float = 1
        min float(0x7fc00000), float(2.0) : float = 2
        max float(2.0), float(0x7fc00000) : float = 2
        min float(0.0), float(-0.0) : float = -0.0
        max float(-0.0), float(0.0) : float = 0
        min int(-1), int(1) : int = -1
        max uint(4294967295), uint(1) : uint = 4294967295
        min int64_t(-9223372036854775808), int64_t(0) : int64_t = -9223372036854775808
        clamp float(5.0), float(0.0), float(1.0) : float = 1
        clamp int(-5), int(-3), int(3) : int = -3
        clamp float(0x7fc00000), float(0.0), float(1.0) : float = 0
        step float(0.5), float(0.5) : float = 1
        step float(0.5), float(0.25) : float = 0
        lerp float(2.0), float(4.0), float(0.25) : float = 2.5
        smoothstep float(0.0), float(2.0), float(1.0) : float = 0.5
        smoothstep float(0.0), float(2.0), float(3.0) : float = 1
        smoothstep float(0.0), float(4.0), float(1.0) : float = 0.15625
        ldexp float(1.5), int(4) : float = 24
        ldexp float(1.0), int(-149) : float = 1e-45
        ldexp float(1.0), int(-2147483648) : float = 0
        ldexp float(3.0), float(2.0) : float = 12
        ldexp const<double2>{double(1.0), double(-1.0)}, const<int2>{int(1023), int(1024)} : double2 = 8.98846567431158e307 -inf
        modf float(-1.25) : float, float = -0.25 ; -1
        modf float(-2.0) : float, float = -0.0 ; -2
        modf float(0x7f800000) : float, float = 0 ; inf
        modf const<half2>{half(1.5), half(0.25)} : half2, half2 = 0.5 0.25 ; 1 0
        frexp float(8.0) : float, int = 0.5 ; 4
        frexp float(-0.75) : float, int = -0.75 ; 0
        frexp float(1e-45) : float, int = 0.5 ; -148
        frexp float(0.0) : float, int = 0 ; 0
        frexp double(3.0) : double, int = 0.75 ; 2
        ",
    );
}

#[test]
fn logic_and_comparisons() {
    table(
        "
        not true : bool = false
        and const<bool2>{true, true}, const<bool2>{false, true} : bool2 = false true
        or const<bool2>{false, true}, const<bool2>{false, true} : bool2 = false true
        eq float(0.0), float(-0.0) : bool = true
        eq float(0x7fc00000), float(0x7fc00000) : bool = false
        ne float(0x7fc00000), float(0x7fc00000) : bool = true
        ne const<int2>{int(1), int(2)}, const<int2>{int(1), int(3)} : bool2 = false true
        eq true, false : bool = false
        lt int(-1), int(0) : bool = true
        lt uint(4294967295), uint(0) : bool = false
        lt float(0x7fc00000), float(1.0) : bool = false
        ge float(0x7fc00000), float(1.0) : bool = false
        le float(1.0), float(1.0) : bool = true
        gt double(2.0), double(1.0) : bool = true
        ge uint64_t(18446744073709551615), uint64_t(1) : bool = true
        le int8_t(-128), int8_t(127) : bool = true
        gt half(-1.0), half(-2.0) : bool = true
        select true, int(1), int(2) : int = 1
        select false, const<int2>{int(1), int(2)}, const<int2>{int(3), int(4)} : int2 = 3 4
        select const<bool2>{true, false}, const<int2>{int(1), int(2)}, const<int2>{int(3), int(4)} : int2 = 1 4
        any const<bool3>{false, false, true} : bool = true
        any zero<bool3> : bool = false
        all const<bool3>{true, false, true} : bool = false
        all true : bool = true
        ",
    );
}

#[test]
fn conversions() {
    table(
        "
        cast float(3.99) : int = 3
        cast float(-3.99) : int = -3
        // A float that does not fit takes the nearest integer that does, and NaN becomes zero.
        cast float(3e9) : int = 2147483647
        cast float(-3e9) : int = -2147483648
        cast float(-1.0) : uint = 0
        cast float(5e9) : uint = 4294967295
        cast float(0x7fc00000) : int = 0
        cast float(0xff800000) : int8_t = -128
        cast float(300.0) : uint8_t = 255
        cast double(1e30) : uint64_t = 18446744073709551615
        cast double(9007199254740993.0) : int64_t = 9007199254740992
        cast int(-1) : uint = 4294967295
        cast int(-1) : uint64_t = 18446744073709551615
        cast uint(4294967295) : int64_t = 4294967295
        cast uint(4294967295) : int = -1
        cast int(300) : uint8_t = 44
        cast int(200) : int8_t = -56
        cast uint8_t(200) : int = 200
        cast int8_t(-56) : uint = 4294967240
        cast int(16777217) : float = 16777216
        cast int(16777219) : float = 16777220
        cast uint(4294967295) : float = 4294967296
        cast uint64_t(18446744073709551615) : float = 18446744073709551616
        cast int64_t(9007199791611905) : float = 9007200328482816
        cast uint64_t(18446744073709550591) : double = 18446744073709549568
        cast int(65520) : half = inf
        cast int(65519) : half = 65504
        cast double(0.1) : float = 0.1
        cast double(1e40) : float = inf
        cast float(0.1) : double = 0.10000000149011612
        cast float(0.1) : half = 0.1
        cast half(0.1) : float = 0.099975586
        cast double(1.00048828125001) : half = 1.0009765625
        cast float(0.0) : bool = false
        cast float(0x7fc00000) : bool = true
        cast int(256) : bool = true
        cast true : float = 1
        cast true : int8_t = 1
        cast false : half = 0
        cast const<int2x2>{const<int2>{int(1), int(2)}, const<int2>{int(3), int(4)}} : float2x2 = 1 2 3 4
        bitcast float(1.0) : uint = 1065353216
        bitcast float(-1.0) : int = -1082130432
        bitcast uint(1065353216) : float = 1
        bitcast const<uint2>{uint(1), uint(2)} : uint64_t = 8589934593
        bitcast double(1.0) : uint2 = 0 1072693248
        bitcast const<uint16_t2>{uint16_t(1), uint16_t(2)} : uint = 131073
        bitcast const<int2>{int(-1), int(1)} : uint16_t4 = 65535 65535 1 0
        bitcast const<int8_t4>{int8_t(-1), int8_t(0), int8_t(1), int8_t(2)} : int = 33620223
        bitcast const<half2>{half(1.0), half(-2.0)} : uint = 3221240832
        f32tof16 float(1.0) : uint = 15360
        f32tof16 const<float2>{float(65520.0), float(-0.0)} : uint2 = 31744 32768
        f16tof32 uint(4294917120) : float = 1
        f16tof32 const<uint2>{uint(15360), uint(1)} : float2 = 1 5.9604645e-8
        ",
    );
}

#[test]
fn packing() {
    table(
        "
        pack.unorm4x8 const<float4>{float(0.0), float(1.0), float(0.5), float(2.0)} : uint = 0xff80ff00
        pack.snorm4x8 const<float4>{float(-1.0), float(1.0), float(0.5), float(-2.0)} : uint = 0x81407f81
        pack.unorm2x16 const<float2>{float(1.0), float(0.5)} : uint = 0x8000ffff
        pack.snorm2x16 const<float2>{float(-1.0), float(0.25)} : uint = 0x20008001
        pack.half2x16 const<float2>{float(1.0), float(-2.0)} : uint = 0xc0003c00
        pack.uint4x8 const<uint4>{uint(1), uint(258), uint(3), uint(4)} : uint = 0x04030201
        pack.int4x8 const<int4>{int(-1), int(2), int(-128), int(127)} : uint = 0x7f8002ff
        pack.clamp_u8 const<int4>{int(-1), int(300), int(3), int(4)} : uint = 0x0403ff00
        pack.clamp_s8 const<int4>{int(-200), int(300), int(3), int(-4)} : uint = 0xfc037f80
        unpack.unorm4x8 uint(4286611200) : float4 = 0 0.49803922 0.5019608 1
        unpack.snorm4x8 uint(2151645057) : float4 = -1 1 0.496063 -1
        unpack.unorm2x16 uint(65535) : float2 = 1 0
        unpack.snorm2x16 uint(2147516415) : float2 = 1 -1
        unpack.half2x16 uint(3221240832) : float2 = 1 -2
        unpack.uint4x8 uint(4286611200) : uint4 = 0 127 128 255
        unpack.int4x8 uint(4286611200) : int4 = 0 127 -128 -1
        ",
    );
}

#[test]
fn parts() {
    table(
        "
        make int(1), const<int2>{int(2), int(3)}, int(4) : int4 = 1 2 3 4
        make const<int2>{int(1), int(2)}, const<int2>{int(3), int(4)} : int2x2 = 1 2 3 4
        make int(1), int(2), int(3) : int[3] = 1 2 3
        splat int(7) : int3 = 7 7 7
        splat float(7.0) : float2x2 = 7 7 7 7
        splat const<int2>{int(1), int(2)} : int2[2] = 1 2 1 2
        elem const<int3>{int(1), int(2), int(3)}, uint(2) : int = 3
        elem const<int2x2>{const<int2>{int(1), int(2)}, const<int2>{int(3), int(4)}}, int(1) : int2 = 3 4
        // Outside of the value is zero.
        elem const<int3>{int(1), int(2), int(3)}, int(-1) : int = 0
        elem const<int3>{int(1), int(2), int(3)}, uint64_t(4294967296) : int = 0
        with_elem const<int3>{int(1), int(2), int(3)}, int(1), int(9) : int3 = 1 9 3
        with_elem const<int3>{int(1), int(2), int(3)}, int(3), int(9) : int3 = 1 2 3
        with_elem zero<int2x2>, int(1), const<int2>{int(3), int(4)} : int2x2 = 0 0 3 4
        swizzle.zyx const<int3>{int(1), int(2), int(3)} : int3 = 3 2 1
        swizzle.xxxx int(5) : int4 = 5 5 5 5
        swizzle.y const<int3>{int(1), int(2), int(3)} : int = 2
        with_swizzle.zx const<int3>{int(1), int(2), int(3)}, const<int2>{int(8), int(9)} : int3 = 9 2 8
        nonuniform uint(3) : uint = 3
        ",
    );
}

#[test]
fn fields() {
    let ir = "struct S { a: uint, b: uint3, c: float }
param @out: structured<uint, rw, c> in handle
fn main() -> void {
  %0 = make uint(1), const<uint3>{uint(2), uint(3), uint(4)}, float(1.0) : $S
  %1 = with_field.1 %0, const<uint3>{uint(7), uint(8), uint(9)} : $S
  %2 = field.0 %1 : uint
  %3 = field.1 %1 : uint3
  %4 = field.2 %1 : float
  %5 = field.1 %0 : uint3
  %6 = bitcast %4 : uint
  %7 = load @out : structured<uint, rw, c>
  %8 = buf_ptr %7, uint(0) : ptr<storage, uint>
  store %8, %2
  %9 = buf_ptr %7, uint(1) : ptr<storage, uint>
  %10 = swizzle.z %3 : uint
  store %9, %10
  %11 = buf_ptr %7, uint(2) : ptr<storage, uint>
  store %11, %6
  %12 = buf_ptr %7, uint(3) : ptr<storage, uint>
  %13 = swizzle.z %5 : uint
  store %12, %13
  return
}
entry compute \"main\" main threads 1 1 1";
    let out = run(ir, [1; 3], &[("out", room(4))]);
    assert_eq!(out.words("out"), [1, 9, 0x3f80_0000, 4]);
}

#[test]
fn geometry() {
    let m = "const<float2x3>{const<float3>{float(1.0), float(2.0), float(3.0)}, const<float3>{float(4.0), float(5.0), float(6.0)}}";
    let q = "const<float3x3>{const<float3>{float(2.0), float(0.0), float(0.0)}, const<float3>{float(0.0), float(4.0), float(1.0)}, const<float3>{float(0.0), float(0.0), float(1.0)}}";
    let r = "const<float4x4>{const<float4>{float(1.0), float(0.0), float(0.0), float(5.0)}, const<float4>{float(0.0), float(2.0), float(0.0), float(0.0)}, const<float4>{float(0.0), float(0.0), float(4.0), float(0.0)}, const<float4>{float(0.0), float(0.0), float(0.0), float(1.0)}}";
    table(&format!(
        "
        dot const<float3>{{float(1.0), float(2.0), float(3.0)}}, const<float3>{{float(4.0), float(5.0), float(6.0)}} : float = 32
        dot const<int2>{{int(1), int(-2)}}, const<int2>{{int(3), int(4)}} : int = -5
        dot float(3.0), float(4.0) : float = 12
        cross const<float3>{{float(1.0), float(2.0), float(3.0)}}, const<float3>{{float(4.0), float(5.0), float(6.0)}} : float3 = -3 6 -3
        length const<float2>{{float(3.0), float(4.0)}} : float = 5
        length float(-3.0) : float = 3
        distance const<float2>{{float(1.0), float(1.0)}}, const<float2>{{float(4.0), float(5.0)}} : float = 5
        normalize const<float2>{{float(3.0), float(4.0)}} : float2 = 0.6 0.8
        normalize const<double3>{{double(0.0), double(0.0), double(2.0)}} : double3 = 0 0 1
        reflect const<float2>{{float(1.0), float(-1.0)}}, const<float2>{{float(0.0), float(1.0)}} : float2 = 1 1
        refract const<float2>{{float(0.0), float(-1.0)}}, const<float2>{{float(0.0), float(1.0)}}, float(0.5) : float2 = 0 -1
        refract const<float2>{{float(1.0), float(0.0)}}, const<float2>{{float(0.0), float(1.0)}}, float(2.0) : float2 = 0 0
        faceforward const<float2>{{float(0.0), float(1.0)}}, const<float2>{{float(0.0), float(1.0)}}, const<float2>{{float(0.0), float(1.0)}} : float2 = -0.0 -1
        faceforward const<float2>{{float(0.0), float(1.0)}}, const<float2>{{float(0.0), float(-1.0)}}, const<float2>{{float(0.0), float(1.0)}} : float2 = 0 1
        matmul {m}, const<float3>{{float(1.0), float(0.0), float(-1.0)}} : float2 = -2 -2
        matmul const<float2>{{float(1.0), float(-1.0)}}, {m} : float3 = -3 -3 -3
        matmul {m}, const<float3x2>{{const<float2>{{float(1.0), float(0.0)}}, const<float2>{{float(0.0), float(1.0)}}, const<float2>{{float(1.0), float(1.0)}}}} : float2x2 = 4 5 10 11
        transpose {m} : float3x2 = 1 4 2 5 3 6
        determinant const<float2x2>{{const<float2>{{float(1.0), float(2.0)}}, const<float2>{{float(3.0), float(4.0)}}}} : float = -2
        determinant {q} : float = 8
        determinant {r} : float = 8
        inverse const<float2x2>{{const<float2>{{float(1.0), float(2.0)}}, const<float2>{{float(3.0), float(4.0)}}}} : float2x2 = -2 1 1.5 -0.5
        inverse {q} : float3x3 = 0.5 -0.0 0 -0.0 0.25 -0.25 0 -0.0 1
        inverse {r} : float4x4 = 1 -0.0 0 -5 -0.0 0.5 -0.0 0 0 -0.0 0.25 -0.0 -0.0 0 -0.0 1
        "
    ));
}
