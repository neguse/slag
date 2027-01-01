"""Which arguments an attribute takes, and what it can stand at."""

import itertools

PRELUDE = """enum E { A, B }
struct S1 { int a; }
interface I1 { }
static const int N = 4;
static const uint U = 4;
static const bool Y = true;
static const float R = 2.0;
int u;
func h(x : float) -> float { return x; }
#define M 4
"""
BATCH = 120

NAMES = """
    Differentiable ForwardDifferentiable BackwardDifferentiable TreatAsDifferentiable vk::binding vk::push_constant vk::location
    vk::index vk::offset vk::constant_id vk::input_attachment_index vk::image_format vk::shader_record vk::invariant gl::binding
    gl::location unroll ForceUnroll loop fastopt MaxIters flatten branch forcecase call allow_uav_condition shader maxtessfactor
    outputcontrolpoints outputtopology partitioning patchconstantfunc domain maxvertexcount instance earlydepthstencil
    postdepthcoverage numthreads NumThreads WaveSize mutating nonmutating NoDiscard constref __AttributeUsage format allow require
    ForceInline OverloadRank DllImport DllExport PyExport COM sealed open anyValueSize Specialize noinline deprecated RemovedSince
    PreferCheckpoint PreferRecompute KnownBuiltin NonUniformReturn DerivativeGroupQuad ForwardDerivative BackwardDerivative
    PrimalSubstitute ForwardDerivativeOf BackwardDerivativeOf PrimalSubstituteOf DerivativeMember NoDiffThis __vulkanRayPayload
    __vulkanCallablePayload __vulkanHitObjectAttributes spv_target_env_1_3 raypayload SpecializationConstant Flags UnscopedEnum
    unknown vk::unknown vk::spirv_instruction __extern_name noRefInline payload RootSignature WaveOpsIncludeHelperLanes clipplanes
""".split()
ARGUMENTS = [
    *("", "()", "(0)", "(1)", "(-1)", "(2)", "(3)", "(4)", "(5)", "(16)", "(64)", "(1000)", "(1025)", "(65536)", "(1, 1)"),
    *("(1, 1, 1)", "(1, 1, 1, 1)", "(0, 1, 1)", "(1, 0, 1)", "(-1, 1, 1)", "(1, -1)", "(3000000000)", "(3000000000, 1, 1)"),
    *("(0x80000000)", "(0x80000000, 1, 1)", "(1u - 4)", "(1u - 4, 1, 1)", "(4u - 1)", "(4294967295)", "(4294967295, 1, 1)"),
    *("(4294967296)", "(4294967296, 1, 1)", "(5000000000ll, 1, 1)", "(-3000000000)", "(1ll, 1ull, 1u)", "(1.5)", "(2.0)"),
    *("(1.5, 1, 1)", "(1.5h)", "(true)", "(false)", "(true, 1, 1)", '("text")', '("1")', '(1, "text")', '("text", 1)'),
    *('("compute")', '("vertex")', '("pixel")', '("tri")', '("quad")', '("isoline")', '("integer")', '("fractional_odd")'),
    *('("triangle_cw")', '("point")', '("rgba8")', '("r32f")', '("unknown")', '("spirv")', "(spirv)", "(spirv, compute)", "(cuda)"),
    *("(unknown)", "(h)", "(N)", "(N, N, N)", "(U)", "(Y)", "(R)", "(u)", "(u, 1, 1)", "(M)", "(M, 1, 1)", "(1 + 1)"),
    *("(2 * 2, 1, 1)", "(1 << 3)", "(8 / 2)", "(4 / 0)", "(4 % 0, 1, 1)", "(~0)", "(~0u, 1, 1)", "(!0)", "(E.B)", "(E.A)"),
    *("(int(4))", "((int)4)", "((uint)4, 1, 1)", "(int(2.5))", "(sizeof(int))", "(sizeof(int), 1, 1)", "('a')", "(int)", "(S1)"),
    *("(a)", "(x = 1)", "(1, )", "(nullptr)", "(none)", "({})", "({ 1 })", "(int2(1, 2))", "(1 > 0 ? 2 : 3)"),
    *("(_AttributeTargets.Struct)", "(0.0)", "(-1.0)", "(64.0)", "(65.0)", "(1e30)", "(0u)", "(0ll)", "(int8_t(200))"),
    *("(300, 1, 1)", "(1, 1, 3000000000)", "(1024, 1024, 64)"),
]
PLACES = {
    "function": "[{}] void f@() {{ }}",
    "function of numbers": "[{}] float f@(float x) {{ return x; }}",
    "compute entry": '[shader("compute")] [numthreads(1,1,1)] [{}] void f@() {{ }}',
    "entry alone": '[shader("compute")] [{}] void f@() {{ }}',
    "fragment entry": '[shader("fragment")] [{}] float4 f@() : SV_Target {{ return 0; }}',
    "hull entry": (
        "struct C@ {{ float e[3] : SV_TessFactor; float i : SV_InsideTessFactor; }}; C@ p@() {{ C@ c = {{}}; return c; }} "
        'struct V@ {{ float4 p : A; }}; [shader("hull")] [domain("tri")] [partitioning("integer")] [outputtopology("triangle_cw")] '
        '[outputcontrolpoints(3)] [patchconstantfunc("p@")] [{}] '
        "V@ f@(InputPatch<V@, 3> i, uint k : SV_OutputControlPointID) {{ return i[k]; }}"
    ),
    "geometry entry": (
        'struct V@ {{ float4 p : SV_Position; }}; [shader("geometry")] [maxvertexcount(3)] [{}] '
        "void f@(triangle V@ v[3], inout TriangleStream<V@> s) {{ s.Append(v[0]); }}"
    ),
    "method": "struct S@ {{ [{}] float m(float x) {{ return x; }} }}",
    "global": "[{}] float g@;",
    "texture": "[{}] Texture2D g@;",
    "image": "[{}] RWTexture2D<float4> g@;",
    "buffer": "[{}] RWStructuredBuffer<int> g@;",
    "constant": "[{}] static const int g@ = 1;",
    "static": "[{}] static int g@ = 1;",
    "constant buffer": "[{}] ConstantBuffer<S1> g@;",
    "field": "struct S@ {{ [{}] float x; }}",
    "parameter": "void f@([{}] float x) {{ }}",
    "local": "void f@() {{ [{}] float x = 1; }}",
    "struct": "[{}] struct S@ {{ int a; }}",
    "interface": "[{}] interface I@ {{ }}",
    "enum": "[{}] enum E@ {{ A, B }}",
    "loop": "void f@() {{ [{}] for (int i = 0; i < 2; i++) {{ }} }}",
    "while": "void f@() {{ [{}] while (false) {{ }} }}",
    "if": "void f@(int a) {{ [{}] if (a > 0) {{ }} }}",
    "switch": "void f@(int a) {{ [{}] switch (a) {{ case 0: break; }} }}",
    "extension": "struct S@ {{ }}; [{}] extension S@ {{ }}",
    "typealias": "[{}] typealias T@ = int;",
    "cbuffer": "[{}] cbuffer C@ {{ float x@; }}",
    "expression": "void f@(int a) {{ [{}] a = 1; }}",
}


def questions():
    for name, args, (place, form) in itertools.product(NAMES, ARGUMENTS, PLACES.items()):
        yield place, name + args, form.format(name + args)
