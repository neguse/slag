"""Which word and which attribute stands before which declaration, statement or type."""

import itertools

PRELUDE = """enum E { A, B }
struct S1 { int a; }
interface I1 { }
static const int N = 4;
int u;
"""
BATCH = 120

WORDS = """
    in out inout ref __ref __constref __borrow __refReadOnly const static uniform groupshared dynamic_uniform __global extern export
    __exported __extern_cpp public private internal inline override __require param dyn __builtin __prefix __postfix row_major
    column_major nointerpolation noperspective linear sample centroid pervertex precise constexpr highp lowp mediump shared volatile
    coherent globallycoherent restrict readonly writeonly unorm snorm point line triangle lineadj triangleadj vertices indices
    primitives payload hitAttributeEXT __implicit_conversion no_diff flat some each expand optional unsigned signed
    layout(binding=1) layout(location=1) layout(rgba8) layout(push_constant) layout(local_size_x=1)
""".split()
# No declaration takes one of these alone, so there is nothing to ask about it with another one.
ALONE = "ref __refReadOnly __require flat some expand optional unsigned signed".split()
ATTRIBUTES = """
    [Differentiable] [ForwardDifferentiable] [BackwardDifferentiable] [TreatAsDifferentiable] [PreferRecompute] [PreferCheckpoint]
    [mutating] [nonmutating] [constref] [__constref] [__ref] [__readNone] [NoSideEffect] [__NoSideEffect] [ForceInline]
    [__unsafeForceInlineEarly] [noinline] [noRefInline] [sealed] [open] [Flags] [UnscopedEnum] [KnownBuiltin("x")] [deprecated("x")]
    [anyValueSize(16)] [Specialize] [ValueTypeOnly] [builtin] [NoDiscard] [unroll] [unroll(2)] [loop] [fastopt] [flatten] [branch]
    [forcecase] [call] [ForceUnroll] [ForceUnroll(2)] [MaxIters(2)] [allow_uav_condition] [earlydepthstencil] [postdepthcoverage]
    [numthreads(1,1,1)] [WaveSize(4)] [shader("compute")] [shader("fragment")] [require(spirv)] [allow("30081")] [vk::binding(1)]
    [vk::location(1)] [vk::push_constant] [push_constant] [shader_record] [vk::index(0)] [vk::offset(0)] [vk::image_format("rgba8")]
    [format("rgba8")] [vk::input_attachment_index(1)] [vk::constant_id(1)] [SpecializationConstant] [raypayload] [NonUniformReturn]
    [DerivativeGroupQuad] [DerivativeGroupLinear] [MaximallyReconverges] [QuadDerivatives] [RequireFullQuads] [NoDiffThis]
    [DerivativeMember(a)] [ForwardDerivative(f)] [BackwardDerivative(f)] [PrimalSubstitute(f)] [disable_array_flattening]
    [DllExport] [DllImport("x")] [COM("a")] [PyExport("x")] [CudaKernel] [AutoPyBindCUDA] [OverloadRank(1)] [RemovedSince(2026,"x")]
    [ExperimentalModule] [unknown] [unknown(1)] [vk::unknown] [maxvertexcount(3)] [instance(2)] [domain("tri")]
    [partitioning("integer")] [outputtopology("triangle_cw")] [outputcontrolpoints(3)] [patchconstantfunc("x")] [maxtessfactor(2.0)]
    [__AttributeUsage(_AttributeTargets.Struct)] [__extern] [__requiresNVAPI] [__AlwaysFoldIntoUseSiteAttribute] [vk::shader_record]
    [vk::invariant] [Shader64BitIndexing]
""".split()
PLACES = {
    "global": "{} float g@;",
    "global with value": "{} float g@ = 1;",
    "two globals": "{} float g@, h@;",
    "static global": "{} static float g@ = 1;",
    "static const global": "{} static const float g@ = 1;",
    "global let": "{} let g@ = 1;",
    "global var": "{} var g@ = 1;",
    "global texture": "{} Texture2D g@;",
    "global image": "{} RWTexture2D<float4> g@;",
    "global buffer": "{} RWStructuredBuffer<int> g@;",
    "global array": "{} float g@[2];",
    "global matrix": "{} float4x4 g@;",
    "global struct": "{} S1 g@;",
    "global constant buffer": "{} ConstantBuffer<S1> g@;",
    "global sampler": "{} SamplerState g@;",
    "local": "void f@() {{ {} float x = 1; }}",
    "local without value": "void f@() {{ {} float x; }}",
    "two locals": "void f@() {{ {} float x, y; }}",
    "two locals with values": "void f@() {{ {} float x = 1, y = 2; }}",
    "local let": "void f@() {{ {} let x = 1; }}",
    "local var": "void f@() {{ {} var x = 1; }}",
    "local array": "void f@() {{ {} float x[2] = {{ 1, 2 }}; }}",
    "local matrix": "void f@() {{ {} float4x4 x; }}",
    "local integer": "void f@() {{ {} int x = 1; }}",
    "local in for": "void f@() {{ for ({} int i = 0; i < 2; i++) {{ }} }}",
    "parameter": "void f@({} float x) {{ }}",
    "parameter array": "void f@({} float x[2]) {{ }}",
    "parameter struct": "void f@({} S1 x) {{ }}",
    "parameter matrix": "void f@({} float4x4 x) {{ }}",
    "parameter integer": "void f@({} int x) {{ }}",
    "parameter texture": "void f@({} Texture2D x) {{ }}",
    "parameter with value": "void f@({} float x = 1) {{ }}",
    "parameter by name": "func f@({} x : float) {{ }}",
    "entry parameter": '[shader("fragment")] float4 f@({} float4 x : A) : SV_Target {{ return x; }}',
    "entry parameter without semantic": '[shader("compute")] [numthreads(1,1,1)] void f@({} float4 x) {{ }}',
    "field": "struct S@ {{ {} float x; }}",
    "two fields": "struct S@ {{ {} float x, y; }}",
    "field with value": "struct S@ {{ {} float x = 1; }}",
    "field matrix": "struct S@ {{ {} float4x4 x; }}",
    "field integer": "struct S@ {{ {} int x; }}",
    "field texture": "struct S@ {{ {} Texture2D x; }}",
    "field with semantic": "struct S@ {{ {} float4 x : A; }}",
    "bit field": "struct S@ {{ {} int x : 3; }}",
    "method": "struct S@ {{ {} float m() {{ return 1; }} }}",
    "constructor": "struct S@ {{ int a; {} __init(int b) {{ a = b; }} }}",
    "property": "struct S@ {{ int a; {} property int p {{ get {{ return a; }} set {{ a = newValue; }} }} }}",
    "accessor": "struct S@ {{ int a; property int p {{ {} get {{ return a; }} }} }}",
    "setter": "struct S@ {{ int a; property int p {{ get {{ return a; }} {} set {{ a = newValue; }} }} }}",
    "subscript": "struct S@ {{ int a; {} __subscript(int i) -> int {{ get {{ return a; }} }} }}",
    "struct in struct": "struct S@ {{ {} struct T {{ }}; }}",
    "typealias in struct": "struct S@ {{ {} typealias T = int; }}",
    "function": "{} float f@() {{ return 1; }}",
    "function with void": "{} void f@() {{ }}",
    "generic function": "{} T f@<T>(T x) {{ return x; }}",
    "function without body": "{} float f@(float x);",
    "func": "{} func f@() -> int {{ return 1; }}",
    "compute entry": '[shader("compute")] [numthreads(1,1,1)] {} void f@() {{ }}',
    "fragment entry": '[shader("fragment")] {} float4 f@() : SV_Target {{ return 0; }}',
    "struct": "{} struct S@ {{ int a; }}",
    "struct and semicolon": "{} struct S@ {{ int a; }};",
    "struct with variable": "{} struct S@ {{ int a; }} v@;",
    "generic struct": "{} struct S@<T> {{ T a; }}",
    "class": "{} class C@ {{ }}",
    "enum": "{} enum E@ {{ A, B }}",
    "enum case": "enum E@ {{ {} A, B }}",
    "interface": "{} interface I@ {{ }}",
    "interface method": "interface I@ {{ {} int m(); }}",
    "interface property": "interface I@ {{ {} property int p {{ get; }} }}",
    "interface constant": "interface I@ {{ {} static const int x; }}",
    "associated type": "interface I@ {{ {} associatedtype T; }}",
    "extension": "struct S@ {{ }}; {} extension S@ {{ }}",
    "typedef": "{} typedef int T@;",
    "typealias": "{} typealias T@ = int;",
    "namespace": "{} namespace N@ {{ }}",
    "using": "namespace N@ {{ }} {} using N@;",
    "cbuffer": "{} cbuffer C@ {{ float x@; }}",
    "cbuffer member": "cbuffer C@ {{ {} float x@; }}",
    "cbuffer matrix": "cbuffer C@ {{ {} float4x4 x@; }}",
    "function in cbuffer": "cbuffer C@ {{ float x@; {} void f@() {{ }} }}",
    "for": "void f@() {{ {} for (int i = 0; i < 2; i++) {{ }} }}",
    "while": "void f@() {{ {} while (false) {{ }} }}",
    "do": "void f@() {{ {} do {{ }} while (false); }}",
    "if": "void f@(int a) {{ {} if (a > 0) {{ }} }}",
    "switch": "void f@(int a) {{ {} switch (a) {{ case 0: break; }} }}",
    "block": "void f@() {{ {} {{ }} }}",
    "expression": "void f@(int a) {{ {} a = 1; }}",
    "return": "int f@() {{ {} return 1; }}",
    "case": "void f@(int a) {{ switch (a) {{ {} case 0: break; }} }}",
    "empty": "void f@() {{ {} ; }}",
    "type parameter": "void f@<{} T>() {{ }}",
    "value parameter": "void f@<{} int N>() {{ }}",
    "let parameter": "void f@<{} let N : int>() {{ }}",
    "type in a cast": "void f@(float x) {{ let y = ({} float)x; }}",
    "type argument": "StructuredBuffer<{} float4> g@;",
    "type of texture": "Texture2D<{} float4> g@;",
    "type of alias": "typealias T@ = {} float;",
    "result type": "func f@() -> {} float {{ return 1; }}",
    "lambda": "void f@() {{ let g = ({} int x) => x; }}",
    "local struct": "void f@() {{ {} struct T {{ }}; }}",
}
# Where two words stand together.
PLACES_OF_TWO = ["global", "local", "parameter", "field", "function", "method", "global matrix"]


def questions():
    for word, (place, form) in itertools.product(WORDS + ATTRIBUTES, PLACES.items()):
        yield place, word, form.format(word)
    usual = [word for word in WORDS if word not in ALONE]
    for a, b, place in itertools.product(usual, usual, PLACES_OF_TWO):
        yield place, f"{a} {b}", PLACES[place].format(f"{a} {b}")
