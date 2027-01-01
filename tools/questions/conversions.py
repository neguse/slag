"""Which type converts to which, wherever a value meets a type."""

import itertools

PRELUDE = """enum E { A, B }
enum F : uint8_t { C, D }
[Flags] enum G { H, I }
struct S1 { int a; }
struct S2 { float a; float b; }
struct S0 { }
struct SC { int a; __init(int x) { a = x; } }
interface IFoo { int get(); }
struct SI : IFoo { int a; int get() { return a; } }
struct SR { Texture2D t; int a; }
class K { int a; }
"""
BATCH = 250

TYPES = [
    *("bool", "int8_t", "uint8_t", "int16_t", "uint16_t", "int", "uint", "int64_t", "uint64_t", "half", "float", "double"),
    *("intptr_t", "uintptr_t", "min16int", "min16uint", "min16float"),
    *("float1", "float2", "float3", "float4", "int1", "int2", "int3", "uint2", "uint3", "bool1", "bool2", "bool3", "half2", "half3"),
    *("double2", "int16_t2", "uint8_t2", "int64_t2", "uint64_t3"),
    *("float1x1", "float1x2", "float2x1", "float2x2", "float3x3", "float2x3", "float3x2", "float4x4", "int2x2", "bool2x2", "half2x2"),
    *("double3x3", "int1x1"),
    *("int[1]", "int[2]", "float[2]", "float[3]", "float[]", "int[]", "float2[2]", "float[2][2]", "S1[2]"),
    *("E", "F", "G", "S0", "S1", "S2", "SC", "SI", "SR", "K", "IFoo", "dyn IFoo"),
    *("Optional<int>", "Optional<float>", "Optional<S1>", "Tuple<int>", "Tuple<int, float>", "Tuple<float, int>"),
    *("DifferentialPair<float>", "Atomic<int>", "String", "NativeString", "void"),
    *("int*", "float*", "void*", "S1*", "Ptr<int, Access.Read>"),
    *("Texture2D", "Texture2D<float>", "RWTexture2D<float4>", "SamplerState", "StructuredBuffer<int>", "RWStructuredBuffer<int>"),
    *("StructuredBuffer<float>", "ByteAddressBuffer", "RWByteAddressBuffer", "ConstantBuffer<S1>", "ParameterBlock<S1>"),
    *("DescriptorHandle<Texture2D>", "DescriptorHandle<SamplerState>", "Buffer<float>"),
]
VALUES = [
    *("0", "1", "-1", "1u", "3000000000", "1ll", "1ull", "0x80000000", "1.5", "0.0", "1.5h", "1.5l", "true", "false", "nullptr", "none"),
    *('"text"', "'a'", "{}", "{ 1 }", "{ 1, 2 }", "{ 1.5, 2.5, 3.5, 4.5 }", "{ { 1 }, { 2 } }", "E.A", "makeTuple(1, 2.0)"),
    *("makeOptional(1)", "S1(1)", "int2(1, 2)", "float3(1, 2, 3)", "float4(0).xyz", "int3(1, 2, 3).zx", "float4(0).xxx"),
    *("float2x2(1, 0, 0, 1)", "SI(1)", "SI()"),
]
# How a value `{v}` gets to the type `{b}`. The parameters that make the value stand in `{a}`, each with a comma behind it.
PLACES = {
    "init": "void f@({a}int i) {{ {b} b = {v}; }}",
    "assign": "void f@({a}{b} b) {{ b = {v}; }}",
    "argument": "void t@({b} b) {{ }} void f@({a}int i) {{ t@({v}); }}",
    "return": "{b} f@({a}int i) {{ return {v}; }}",
    "cast": "void f@({a}int i) {{ let b = ({b}){v}; }}",
    "construct": "void f@({a}int i) {{ let b = {b}({v}); }}",
    "list": "void f@({a}int i) {{ {b} b = {{ {v} }}; }}",
    "element": "void f@({a}int i) {{ {b} b[1] = {{ {v} }}; }}",
    "field": "struct H@ {{ {b} b; }}; void f@({a}int i) {{ H@ h = {{ {v} }}; }}",
    "same type": "T g@<T>(T x, T y) {{ return x; }} void f@({a}{b} b) {{ let d = g@({v}, b); }}",
}
# These need a variable.
PLACES_OF_VARIABLES = {
    "inout": "void t@(inout {b} b) {{ }} void f@({a}int i) {{ t@({v}); }}",
    "out": "void t@(out {b} b) {{ b = {{}}; }} void f@({a}int i) {{ t@({v}); }}",
}


def questions():
    # Upstream remembers when a type does not convert to another one by itself, and then it also refuses a cast between them.
    # So questions about the same two types must not share a file, and the places come first.
    for (place, form), a, b in itertools.product({**PLACES, **PLACES_OF_VARIABLES}.items(), TYPES, TYPES):
        yield place, f"{a} | {b}", form.format(a=f"{a} a, ", b=b, v="a")
    for (place, form), value, b in itertools.product(PLACES.items(), VALUES, TYPES):
        yield place, f"{value} | {b}", form.format(a="", b=b, v=value)
