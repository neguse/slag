"""Programs that nobody would write, for `tools/changes.py`: values at places where they are rare, and system values that no stage gets.

Real programs use a small part of the ways in which a type and a place can meet.
Most targets refuse many of these programs, and what they say then counts as well.
"""

import re

import validate

GLOBALS = """RWStructuredBuffer<uint> o; RWByteAddressBuffer raw; Texture2D tx; Texture2D tx2; SamplerState sm; StructuredBuffer<uint> sb;
RWStructuredBuffer<uint> rsb; RaytracingAccelerationStructure ras; groupshared uint sh; uniform uint* dp;
struct SC { float a; int b; }; ConstantBuffer<SC> cbs; interface IQ { uint get(); };
struct QA : IQ { uint a; uint get() { return a; } }; struct QB : IQ { float b; float c; uint get() { return uint(b); } };
struct HT { Texture2D t; uint n; }; struct HP { uint* p; uint n; }; struct HS { String s; uint n; }; struct EM {}; struct HE { EM e; };
enum EN { X, Y }; struct HB { bool b; bool3 c; };
"""
SHARED = "Ptr<uint, Access.ReadWrite, AddressSpace.GroupShared>"
COOP = "linalg::CoopMat<float, MemoryScope.Workgroup, 4, 16, linalg::CoopMatMatrixUse.MatrixAccumulator>"
# The type of each value, and the statements that make a variable `x` with it.
VALUES = {
    "query": ("RayQuery<0>", "RayQuery<0> x;"),
    "hit": ("HitObject", "HitObject x = HitObject.MakeNop();"),
    "text": ("String", 'String x = "a";'),
    "shared": (SHARED, SHARED + " x = __getAddress(sh);"),
    "shared_unset": (SHARED, SHARED + " x;"),
    "device": ("uint*", "uint* x = dp;"),
    "device_unset": ("uint*", "uint* x;"),
    "device_null": ("uint*", "uint* x = nullptr;"),
    "texture": ("Texture2D", "Texture2D x = tx;"),
    "texture_unset": ("Texture2D", "Texture2D x;"),
    "sampler": ("SamplerState", "SamplerState x = sm;"),
    "buffer": ("StructuredBuffer<uint>", "StructuredBuffer<uint> x = sb;"),
    "rw_buffer": ("RWStructuredBuffer<uint>", "RWStructuredBuffer<uint> x = rsb;"),
    "raw_buffer": ("RWByteAddressBuffer", "RWByteAddressBuffer x = raw;"),
    "scene": ("RaytracingAccelerationStructure", "RaytracingAccelerationStructure x = ras;"),
    "constants": ("ConstantBuffer<SC>", "ConstantBuffer<SC> x = cbs;"),
    "holds_texture": ("HT", "HT x = { tx, 3 };"),
    "holds_pointer": ("HP", "HP x = { dp, 3 };"),
    "holds_text": ("HS", 'HS x = { "b", 3 };'),
    "textures": ("Array<Texture2D, 2>", "Array<Texture2D, 2> x = { tx, tx2 };"),
    "interface": ("IQ", "IQ x; if (id.x > 1) x = QA(id.y); else x = QB(id.y, id.z);"),
    "coop_vector": ("CoopVec<float, 4>", "CoopVec<float, 4> x = CoopVec<float, 4>(float(id.x));"),
    "coop_matrix": (COOP, f"{COOP} x = {COOP}(2.0);"),
    "empty": ("EM", "EM x = {};"),
    "holds_empty": ("HE", "HE x = {};"),
    "no_texture": ("Optional<Texture2D>", "Optional<Texture2D> x = id.x > 1 ? Optional<Texture2D>(tx) : none;"),
    "optional_pointer": ("Optional<uint*>", "Optional<uint*> x = none; if (id.x > 1) x = dp;"),
    "optional_text": ("Optional<String>", 'Optional<String> x = none; if (id.x > 1) x = "a";'),
    "handle": ("Texture2D.Handle", "Texture2D.Handle x = Texture2D.Handle(id.xy);"),
    "tuple": ("Tuple<Texture2D, uint>", "Tuple<Texture2D, uint> x = makeTuple(tx, id.x);"),
    "bools": ("HB", "HB x = { id.x > 1, id > 2 };"),
    "enum": ("EN", "EN x = id.x > 1 ? EN::X : EN::Y;"),
    "atomic": ("Atomic<uint>", "Atomic<uint> x;"),
    "half": ("half3", "half3 x = half3(id);"),
    "bool_matrix": ("bool2x3", "bool2x3 x = bool2x3(id > 1, id > 2);"),
    "wide": ("float4x4", "float4x4 x = float4x4(1.0);"),
    "void_pointer": ("void*", "void* x = dp;"),
    "pointer_pointer": ("uint**", "uint** x = (uint**)dp;"),
}
COMPUTE = '[shader("compute")] [numthreads(1,1,1)] void main(uint3 id : SV_DispatchThreadID)'
TAKES = "[noinline] void f(%T v) { o[0] = 2; }"
HOLDS = "struct PL { %T v; uint n; };"
VARYING = "struct V { float4 p : SV_Position; %T v : A; };"
# What stands outside of a compute shader, and what it does with `x`. Without the first, the second is all of the program.
PLACES = {
    "raw_store": ("", "raw.Store(0, x);"),
    "raw_store_t": ("", "raw.Store<%T>(0, x);"),
    "raw_load": ("", "x = raw.Load<%T>(0); o[1] = 1; raw.Store<%T>(16, x);"),
    "structured": ("RWStructuredBuffer<%T> dst;", "dst[id.x] = x;"),
    "structured_load": ("RWStructuredBuffer<%T> dst;", "%T y = dst[id.x]; dst[1] = y;"),
    "structured_field": ("struct W { %T v; uint n; }; RWStructuredBuffer<W> dst;", "dst[id.x].v = x; W w = { x, 1 }; dst[1] = w;"),
    "append": ("AppendStructuredBuffer<%T> dst;", "dst.Append(x);"),
    "pointer": ("uniform Ptr<%T> dst;", "*dst = x; dst[2] = x;"),
    "shared_memory": ("groupshared %T dst;", "dst = x; %T y = dst; dst = y;"),
    "shared_array": ("groupshared %T dst[4];", "dst[id.x] = x; %T y = dst[id.y]; dst[0] = y;"),
    "static_var": (
        "static %T dst; void g() { o[3] = 1; } [noinline] void h(%T v) { dst = v; g(); }",
        "dst = x; h(x); %T y = dst; dst = y;",
    ),
    "print": ("", 'printf("%d", x);'),
    "print_none": ("", 'printf("a", x);'),
    "print_two": ("", 'printf("%d %s", 1, x);'),
    "argument": ("[noinline] void f(%T v, uint i) { %T w = v; o[i] = sizeof(uint); }", "f(x, id.x);"),
    "argument_print": ('[noinline] void f(%T v, uint i) { printf("%p", v); }', "f(x, id.x);"),
    "argument_inout": ("[noinline] void f(inout %T v, uint i) { %T w = v; v = w; o[i] = 2; }", "f(x, id.x); f(x, id.y);"),
    "argument_out": ("[noinline] void f(out %T v, %T w) { v = w; }", "%T y; f(y, x); f(x, y);"),
    "result": ("[noinline] %T f(%T v) { return v; }", "%T y = f(x); y = f(y); o[0] = 1;"),
    "choice": ("", "%T y = x; %T z = id.x > 2 ? x : y; o[0] = 1; y = z;"),
    "choice_if": (TAKES, "%T y; if (id.x > 2) y = x; f(y);"),
    "choice_loop": (TAKES, "%T y = x; for (int i = 0; i < 3; i++) { f(y); if (i > id.x) y = x; }"),
    "equal": ("", "%T y = x; o[0] = x == y ? 1 : 0;"),
    "list": (TAKES, "%T y[3] = { x, x, x }; f(y[id.x]); y[id.y] = x; f(y[1]);"),
    "cast": ("", "o[0] = bit_cast<uint>(x);"),
    "cast2": ("", "uint2 y = bit_cast<uint2>(x); o[0] = y.x;"),
    "cast_back": ("", "%T y = bit_cast<%T>(id.xy); raw.Store(0, y);"),
    "reinterpret": ("", "uint4 y = reinterpret<uint4, %T>(x); o[0] = y.x;"),
    "payload": (
        None,
        HOLDS + ' [shader("raygeneration")] void main() { uint3 id = DispatchRaysIndex(); %X PL p = { x, 1 }; RayDesc r = {};'
        " TraceRay(ras, 0, 255, 0, 0, 0, r, p); o[0] = p.n; }",
    ),
    "payload_miss": (None, HOLDS + ' [shader("miss")] void main(inout PL p) { uint3 id = DispatchRaysIndex(); %X p.v = x; p.n = 1; }'),
    "callable": (
        None,
        HOLDS + ' [shader("raygeneration")] void main()'
        " { uint3 id = DispatchRaysIndex(); %X PL p = { x, 1 }; CallShader(0, p); o[0] = p.n; }",
    ),
    "attributes": (
        None,
        HOLDS + ' [shader("intersection")] void main() { uint3 id = DispatchRaysIndex(); %X PL p = { x, 1 }; ReportHit(1.0, 0, p); }',
    ),
    "vertex_out": (None, VARYING + ' [shader("vertex")] V main(uint n : SV_VertexID) { uint3 id = n; %X V r; r.p = 1; r.v = x; return r; }'),
    "fragment_in": (None, VARYING + " " + TAKES + ' [shader("fragment")] float4 main(V v) : SV_Target { f(v.v); return 1; }'),
    "target": (None, '[shader("fragment")] %T main(float4 p : SV_Position) : SV_Target { uint3 id = uint3(p.xyz); %X return x; }'),
    "mesh_payload": (
        None,
        HOLDS + ' groupshared PL pl; [shader("amplification")] [numthreads(1,1,1)] void main(uint3 id : SV_DispatchThreadID)'
        " { %X pl.v = x; pl.n = 1; DispatchMesh(1, 1, 1, pl); }",
    ),
    "mesh_out": (
        None,
        VARYING + ' [shader("mesh")] [numthreads(1,1,1)] [outputtopology("triangle")]'
        " void main(uint3 id : SV_DispatchThreadID, OutputVertices<V, 3> v, OutputIndices<uint3, 1> t)"
        " { %X SetMeshOutputCounts(3, 1); V r; r.p = 1; r.v = x; v[0] = r; v[1] = r; v[2] = r; t[0] = uint3(0, 1, 2); }",
    ),
    "uniform_param": ("uniform %T u; " + TAKES, "f(u);"),
    "entry_uniform": (None, TAKES + " " + COMPUTE[:-1] + ", uniform %T u) { f(u); }"),
    "in_constants": ("struct W { %T v; uint n; }; ConstantBuffer<W> cw; " + TAKES, "f(cw.v); o[1] = cw.n;"),
    "in_block": ("struct W { %T v; uint n; }; ParameterBlock<W> cw; " + TAKES, "f(cw.v); o[1] = cw.n;"),
    "maybe": (TAKES, "Optional<%T> y = none; if (id.x > 4) y = x; if (let z = y) f(z);"),
    "pair": (TAKES, "let y = makeTuple(x, 1); f(y._0);"),
    "generic_box": (
        "interface IB { uint get(); }; struct Box<T> : IB { T v; uint n; uint get() { return n; } } uint call(IB b) { return b.get(); }",
        "IB b; if (id.x > 3) { Box<%T> c; c.v = x; c.n = 3; b = c; } else { b = Box<uint>(1, 2); } o[0] = call(b);",
    ),
    "sizes": ("", "o[0] = sizeof(%T); o[1] = alignof(%T);"),
    "exchange": ("groupshared %T dst;", "%T was; InterlockedExchange(dst, x, was);"),
    "wave": ("", "%T y = WaveReadLaneFirst(x); o[0] = 1; %T z = y;"),
    "asm": ("", "o[0] = spirv_asm { result:$$uint = OpCopyObject $x; };"),
    "asm_same": ("", "%T y = spirv_asm { result:$$%A = OpCopyObject $x; }; o[0] = 1;"),
    "lambda": (
        "uint call<F : IFunc<uint, uint>>(F f, uint x) { return f(x); }",
        "o[0] = call((uint a) => { %T y = x; return a + 1; }, id.x);",
    ),
    "assert": ("", 'assert(id.x > 1, "a"); o[0] = x ? 1 : 2;'),
    "number": ("", "o[0] = uint(x);"),
    "add": ("", "o[0] = uint(x + x);"),
    "const_static": ("", "static const %T y = x; o[0] = 1;"),
    "hash": ("", "o[0] = getStringHash(x);"),
    "spec": ("[SpecializationConstant] const %T u = {};", "o[0] = sizeof(%T);"),
    "exported": (None, 'export %T turn(%T v, inout %T w) { w = v; return v; } [shader("raygeneration")] void main() { o[0] = 1; }'),
}

# A field with one of these types gets the name of a system value, and the program uses its struct as plain data.
FIELDS = {
    "float": "float",
    "uint": "uint",
    "bool": "bool",
    "half2": "half2",
    "float4": "float4",
    "wide": "uint64_t",
    "matrix": "float3x4",
    "floats": "float[2]",
    "vectors": "float4[3]",
    "struct": "A",
    "structs": "A[2]",
    "named_structs": "N[2]",
}
NAMED = """struct A { float x; }; struct N { float4 p : SV_Position; float2 t[2] : TEXCOORD; };
struct F { %T e : %S; uint n; };
RWStructuredBuffer<F> dst; StructuredBuffer<F> src;
"""
USES = {
    "buffer": ("", "dst[id.y] = x; let y = src[1].e; dst[2].e = y; dst[3] = {};"),
    "shared": ("groupshared F sh;", "sh = x; dst[1] = sh; sh.e = src[2].e; dst[2].e = sh.e;"),
    "argument": (
        "[noinline] F f(F v, inout F w, out F z) { w.e = v.e; z = w; return v; }",
        "F a = src[4]; F b; F c = f(x, a, b); dst[2] = c; dst[3] = b; dst[4] = a;",
    ),
    "constants": ("ConstantBuffer<F> cb;", "dst[1] = cb; x.e = cb.e; dst[2] = x;"),
    "raw": ("RWByteAddressBuffer raw;", "raw.Store<F>(0, x); dst[1] = raw.Load<F>(64);"),
    "nested": (
        "struct W { F f[2]; uint m; }; RWStructuredBuffer<W> all;",
        "W w = all[id.y]; w.f[1] = x; all[1] = w; dst[1] = w.f[id.z & 1];",
    ),
    "payload": (
        None,
        'RaytracingAccelerationStructure ras; [shader("raygeneration")] void main()'
        " { F x = src[DispatchRaysIndex().x]; RayDesc r = {}; TraceRay(ras, 0, 255, 0, 0, 0, r, x); dst[0] = x; }",
    ),
    "mesh_payload": (
        None,
        'groupshared F pl; [shader("amplification")] [numthreads(1,1,1)] void main(uint3 id : SV_DispatchThreadID)'
        " { pl = src[id.x]; DispatchMesh(1, 1, 1, pl); }",
    ),
    "block": ("ParameterBlock<F> cb;", "dst[1] = cb; x.e = cb.e; dst[2] = x;"),
    "vertex": (
        None,
        '[noinline] float f(F v) { return v.n; } [shader("vertex")] float4 main(uint n : SV_VertexID) : SV_Position'
        " { F x = src[n]; F y[2] = { x, src[0] }; return f(y[n & 1]); }",
    ),
    "hull": (
        None,
        "struct P { float4 p : SV_Position; }; struct H { float e[3] : SV_TessFactor; float i : SV_InsideTessFactor; };\n"
        "H factors(InputPatch<P, 3> p) { F x = src[1]; H h; h.e[0] = x.n; h.e[1] = 1; h.e[2] = 2; h.i = 1; return h; }\n"
        '[shader("hull")] [domain("tri")] [partitioning("integer")] [outputtopology("triangle_cw")] [outputcontrolpoints(3)]'
        ' [patchconstantfunc("factors")]\n'
        "P main(InputPatch<P, 3> p, uint i : SV_OutputControlPointID) { F x = src[i]; P r = p[i]; r.p.x = x.n; return r; }",
    ),
}


def values_at_places():
    """Each kind of value at each place."""
    for value, (ty, make) in VALUES.items():
        for place, (above, body) in PLACES.items():
            text = GLOBALS + (body if above is None else f"{above}\n{COMPUTE} {{ %X {body} }}\n")
            in_asm = f"({ty})" if " " in ty else ty
            yield f"{value}.{place}", text.replace("%X", make).replace("%T", ty).replace("%A", in_asm)


def plain_system_values():
    """Each system value as the semantic of a field that no stage gets, so that no target has a reason to look at it."""
    source = (validate.ROOT / "crates/slag-ir/src/types.rs").read_text(encoding="utf-8")
    for name in re.findall(r'"(SV_\w+)",', source):
        for field, ty in FIELDS.items():
            for use, (above, body) in USES.items():
                text = NAMED + (body if above is None else f"{above}\n{COMPUTE} {{ F x = src[id.x]; {body} }}\n")
                yield f"{name[3:]}.{field}.{use}", text.replace("%T", ty).replace("%S", name)


SETS = {"values": values_at_places, "system-values": plain_system_values}
