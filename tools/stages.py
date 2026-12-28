"""Uses each call and each value whose place matters in every stage for every target, and lets the validators judge what slag accepts.

    python3 tools/stages.py [--slagc <path>] [--keep <folder>] [<call or value> ...]

Some calls need a group of threads, neighbours in a quad or a ray, and which stage has them differs from target to target.
A value of the hardware exists only in certain places, such as in each vertex that a stage gives, and a value of the program needs a stage before that gives it.
Where a value can stand, it is also declared with the types in `TYPES`, because the hardware has it with one type or with a few.
Where a stage or a place lacks something, slag has to say so.
Else the compiler of the platform refuses code that the user has never seen, or a driver does it on some machines only.
For HLSL a warning is enough, because its compiler also makes code for devices that have more.
For WGSL it is enough too, because hosts outside of browsers take more than these.
Without names it takes everything in the tables `CALLS` and `VALUES`.
It judges as `tools/validate.py` does, and leaves out what this machine cannot judge.
The exit code is 1 when a validator rejects code that slag gave without a warning, or when slag itself fails.
"""

import argparse
import collections
import concurrent.futures
import os
import pathlib
import re
import shutil
import string
import sys
import tempfile

import validate

# What the calls use. A target only gets what the code reaches, so all of it can always stand there.
DECLARATIONS = """import experimental.workgraph;
struct Vertex { float4 place : SV_Position; float4 v : V; }
struct Payload { float4 color; }
struct Attributes { float2 weights; }
struct Record { uint number; }
struct Factors { float edges[3] : SV_TessFactor; float inside : SV_InsideTessFactor; }
RWStructuredBuffer<float4> results;
RWStructuredBuffer<uint> numbers;
RWStructuredBuffer<uint> counted;
RWStructuredBuffer<Atomic<uint>> atomics;
AppendStructuredBuffer<float> added;
ConsumeStructuredBuffer<float> taken;
RWByteAddressBuffer raw;
ByteAddressBuffer bytes;
RWBuffer<uint> typed;
Texture2D image;
Texture2D<float> depth;
Texture2DMS<float4> many;
RWTexture2D<float4> painted;
RWTexture2D<uint> marked;
RasterizerOrderedTexture2D<float4> ordered;
FeedbackTexture2D<SAMPLER_FEEDBACK_MIN_MIP> feedback;
SamplerState smooth;
SamplerComparisonState compared;
RaytracingAccelerationStructure scene;
"""

# Statements that read the vector `v`, which the stage gets from outside, and may set the vector `r`, which it gives away.
CALLS = {
    # Neighbours.
    "ddx": "r = ddx(v);",
    "ddy": "r = ddy(v);",
    "ddx_coarse": "r = ddx_coarse(v);",
    "ddy_fine": "r = ddy_fine(v);",
    "fwidth": "r = fwidth(v);",
    "QuadReadAcrossX": "r = QuadReadAcrossX(v);",
    "QuadReadAcrossY": "r = QuadReadAcrossY(v);",
    "QuadReadAcrossDiagonal": "r = QuadReadAcrossDiagonal(v);",
    "QuadReadLaneAt": "r = QuadReadLaneAt(v, 1);",
    "QuadAny": "r = QuadAny(v.x > 0) ? 1 : 0;",
    "QuadAll": "r = QuadAll(v.x > 0) ? 1 : 0;",
    # Textures.
    "Sample": "r = image.Sample(smooth, v.xy);",
    "Sample offset": "r = image.Sample(smooth, v.xy, int2(1, -1));",
    "Sample clamp": "r = image.Sample(smooth, v.xy, int2(0), 1.0);",
    "SampleBias": "r = image.SampleBias(smooth, v.xy, 1.0);",
    "SampleLevel": "r = image.SampleLevel(smooth, v.xy, 0.0);",
    "SampleGrad": "r = image.SampleGrad(smooth, v.xy, v.xy, v.zw);",
    "SampleGrad clamp": "r = image.SampleGrad(smooth, v.xy, v.xy, v.zw, int2(0), 1.0);",
    "SampleCmp": "r = depth.SampleCmp(compared, v.xy, 0.5);",
    "SampleCmpBias": "r = depth.SampleCmpBias(compared, v.xy, 0.5, 1.0);",
    "SampleCmpGrad": "r = depth.SampleCmpGrad(compared, v.xy, 0.5, v.xy, v.zw);",
    "SampleCmpLevel": "r = depth.SampleCmpLevel(compared, v.xy, 0.5, 1.0);",
    "SampleCmpLevelZero": "r = depth.SampleCmpLevelZero(compared, v.xy, 0.5);",
    "Gather": "r = image.Gather(smooth, v.xy);",
    "GatherGreen": "r = image.GatherGreen(smooth, v.xy);",
    "GatherRed offsets": "r = image.GatherRed(smooth, v.xy, int2(0), int2(1), int2(2), int2(3));",
    "GatherCmp": "r = depth.GatherCmp(compared, v.xy, 0.5);",
    "Load": "r = image.Load(int3(0));",
    "Load sample": "r = many.Load(int2(0), 0);",
    "Load status": "uint s; r = image.Load(int3(0), int2(0), s); r += CheckAccessFullyMapped(s) ? 1 : 0;",
    "Load nonuniform": "r = image.Load(int3(NonUniformResourceIndex(uint(v.x)), 0, 0));",
    "CalculateLevelOfDetail": "r = image.CalculateLevelOfDetail(smooth, v.xy);",
    "CalculateLevelOfDetailUnclamped": "r = image.CalculateLevelOfDetailUnclamped(smooth, v.xy);",
    "GetDimensions": "uint w, h; image.GetDimensions(w, h); r = float(w + h);",
    "GetDimensions writable": "uint w, h; painted.GetDimensions(w, h); r = float(w + h);",
    "GetSamplePosition": "r = many.GetSamplePosition(0).xyxy;",
    "queryFootprintCoarse": "let f = image.queryFootprintCoarse(1, smooth, v.xy); r = f.lod;",
    "WriteSamplerFeedback": "feedback.WriteSamplerFeedback(image, smooth, v.xy);",
    "WriteSamplerFeedbackBias": "feedback.WriteSamplerFeedbackBias(image, smooth, v.xy, 1.0);",
    "WriteSamplerFeedbackLevel": "feedback.WriteSamplerFeedbackLevel(image, smooth, v.xy, 1.0);",
    "WriteSamplerFeedbackGrad": "feedback.WriteSamplerFeedbackGrad(image, smooth, v.xy, v.xy, v.zw);",
    # The threads of a wave.
    "WaveGetLaneIndex": "r = WaveGetLaneIndex();",
    "WaveGetLaneCount": "r = WaveGetLaneCount();",
    "WaveIsFirstLane": "r = WaveIsFirstLane() ? 1 : 0;",
    "WaveReadLaneAt": "r = WaveReadLaneAt(v, 0);",
    "WaveReadLaneFirst": "r = WaveReadLaneFirst(v);",
    "WaveShuffle": "r = WaveShuffle(v, uint(v.x));",
    "WaveRotate": "r = WaveRotate(v, 1);",
    "WaveMatch": "r = WaveMatch(v.x);",
    "WaveActiveBallot": "r = WaveActiveBallot(v.x > 0);",
    "WaveActiveAnyTrue": "r = WaveActiveAnyTrue(v.x > 0) ? 1 : 0;",
    "WaveActiveAllTrue": "r = WaveActiveAllTrue(v.x > 0) ? 1 : 0;",
    "WaveActiveAllEqual": "r = WaveActiveAllEqual(v.x) ? 1 : 0;",
    "WaveActiveCountBits": "r = WaveActiveCountBits(v.x > 0);",
    "WaveActiveSum": "r = WaveActiveSum(v);",
    "WaveActiveProduct": "r = WaveActiveProduct(v);",
    "WaveActiveMin": "r = WaveActiveMin(v);",
    "WaveActiveMax": "r = WaveActiveMax(int(v.x));",
    "WaveActiveBitAnd": "r = WaveActiveBitAnd(uint(v.x));",
    "WaveActiveBitOr": "r = WaveActiveBitOr(uint(v.x));",
    "WavePrefixCountBits": "r = WavePrefixCountBits(v.x > 0);",
    "WavePrefixSum": "r = WavePrefixSum(v);",
    "WavePrefixProduct": "r = WavePrefixProduct(v);",
    "WaveMultiPrefixSum": "r = WaveMultiPrefixSum(v, uint4(1));",
    "WaveMultiPrefixSum of integers": "r = WaveMultiPrefixSum(uint(v.x), uint4(1));",
    "WaveMultiPrefixBitAnd": "r = WaveMultiPrefixBitAnd(uint(v.x), uint4(1));",
    "WaveClusteredSum": "r = WaveClusteredSum(v, 4);",
    "AllMemoryBarrierWithWaveSync": "AllMemoryBarrierWithWaveSync();",
    "GroupMemoryBarrierWithWaveSync": "GroupMemoryBarrierWithWaveSync();",
    # The threads of a group.
    "GroupMemoryBarrier": "GroupMemoryBarrier();",
    "GroupMemoryBarrierWithGroupSync": "GroupMemoryBarrierWithGroupSync();",
    "DeviceMemoryBarrier": "DeviceMemoryBarrier();",
    "DeviceMemoryBarrierWithGroupSync": "DeviceMemoryBarrierWithGroupSync();",
    "AllMemoryBarrier": "AllMemoryBarrier();",
    "AllMemoryBarrierWithGroupSync": "AllMemoryBarrierWithGroupSync();",
    "groupshared": "together[0] = v.x; r = together[0];",
    "groupshared InterlockedAdd": "InterlockedAdd(counter, 1);",
    "groupshared Atomic": "r = own.add(1, MemoryOrder.AcquireRelease);",
    "workgroupUniformLoad": "r = workgroupUniformLoad(together[0]);",
    "WorkgroupSize": "r = float4(WorkgroupSize(), 1);",
    # Memory.
    "buffer read": "r = results[1];",
    "buffer write": "results[1] = v;",
    "buffer GetDimensions": "uint n, s; results.GetDimensions(n, s); r = float(n + s);",
    "texture read": "r = painted[uint2(1)];",
    "texture write": "painted[uint2(1)] = v;",
    "typed write": "typed[1] = 1;",
    "Append": "added.Append(v.x);",
    "Consume": "r = taken.Consume();",
    "IncrementCounter": "r = counted.IncrementCounter();",
    "InterlockedAdd": "InterlockedAdd(numbers[0], 1);",
    "InterlockedAdd texture": "InterlockedAdd(marked[uint2(0)], 1);",
    "InterlockedAdd typed": "InterlockedAdd(typed[0], 1);",
    "InterlockedAdd raw": "raw.InterlockedAdd(0, 1);",
    "InterlockedAddF32": "raw.InterlockedAddF32(0, 1.0);",
    "InterlockedMax64": "raw.InterlockedMax64(0, uint64_t(3));",
    "InterlockedCompareStore": "InterlockedCompareStore(numbers[0], 1, 2);",
    "Atomic.add": "r = atomics[0].add(1);",
    "Atomic.add ordered": "r = atomics[0].add(1, MemoryOrder.AcquireRelease);",
    "Atomic.load": "r = atomics[0].load();",
    "Atomic.store": "atomics[0].store(1);",
    "Atomic.compareExchange": "r = atomics[0].compareExchange(1, 2);",
    "pointer": "r = pointed[1];",
    "handle": "r = near.Load(int3(0));",
    "ResourceDescriptorHeap": "Texture2D far = ResourceDescriptorHeap[1]; r = far.Load(int3(0));",
    "SamplerDescriptorHeap": "SamplerState far = SamplerDescriptorHeap[1]; r = image.SampleLevel(far, v.xy, 0);",
    # Pixels.
    "GetRenderTargetSampleCount": "r = GetRenderTargetSampleCount();",
    "GetRenderTargetSamplePosition": "r = GetRenderTargetSamplePosition(0).xyxy;",
    "EvaluateAttributeAtSample": "r = EvaluateAttributeAtSample(v, 0);",
    "EvaluateAttributeAtCentroid": "r = EvaluateAttributeAtCentroid(v);",
    "EvaluateAttributeSnapped": "r = EvaluateAttributeSnapped(v, int2(1));",
    "GetAttributeAtVertex": "r = GetAttributeAtVertex(v, 0);",
    "IsHelperLane": "r = IsHelperLane() ? 1 : 0;",
    "discard": "if (v.x > 1) discard;",
    "clip": "clip(v);",
    "ordered read": "r = ordered[uint2(0)];",
    "ordered write": "ordered[uint2(0)] = v;",
    "beginInvocationInterlock": "beginInvocationInterlock(); results[0] = v; endInvocationInterlock();",
    "SubpassLoad": "r = before.SubpassLoad();",
    # Rays.
    "RayQuery": "RayQuery<RAY_FLAG_NONE> q; q.TraceRayInline(scene, 0, 255, {}); q.Proceed(); r = q.CommittedRayT();",
    "TraceRay": "Payload p = { v }; TraceRay(scene, 0, 255, 0, 0, 0, {}, p); r = p.color;",
    "CallShader": "Payload p = { v }; CallShader(0, p); r = p.color;",
    "HitObject.MakeNop": "HitObject h = HitObject::MakeNop(); r = h.IsNop() ? 1 : 0;",
    "HitObject.TraceRay": "Payload p = { v }; HitObject h = HitObject::TraceRay(scene, 0, 255, 0, 0, 0, {}, p); HitObject::Invoke(scene, h, p); r = p.color;",
    "ReorderThread": "ReorderThread(1, 1);",
    "MaybeReorderThread": "HitObject h = HitObject::MakeNop(); MaybeReorderThread(h);",
    "DispatchRaysIndex": "r = float4(DispatchRaysIndex(), 1);",
    "DispatchRaysDimensions": "r = float4(DispatchRaysDimensions(), 1);",
    "WorldRayOrigin": "r = float4(WorldRayOrigin(), 1);",
    "ObjectRayDirection": "r = float4(ObjectRayDirection(), 1);",
    "RayTMin": "r = RayTMin();",
    "RayTCurrent": "r = RayTCurrent();",
    "RayFlags": "r = RayFlags();",
    "InstanceIndex": "r = InstanceIndex();",
    "InstanceID": "r = InstanceID();",
    "PrimitiveIndex": "r = PrimitiveIndex();",
    "GeometryIndex": "r = GeometryIndex();",
    "HitKind": "r = HitKind();",
    "ObjectToWorld3x4": "r = ObjectToWorld3x4()[0];",
    "HitTriangleVertexPosition": "r = float4(HitTriangleVertexPosition(0), 1);",
    "IgnoreHit": "if (v.x > 1) IgnoreHit();",
    "AcceptHitAndEndSearch": "if (v.x > 1) AcceptHitAndEndSearch();",
    "ReportHit": "Attributes a = {}; ReportHit(1.0, 0, a);",
    # Meshes.
    "SetMeshOutputCounts": "SetMeshOutputCounts(3, 1);",
    "DispatchMesh": "DispatchMesh(1, 1, 1, sent);",
    # Numbers that not every device has.
    "double": "double d = v.x; r = float(sqrt(d) * 2.0);",
    "half": "half h = half(v.x); r = float(sin(h));",
    "int64_t": "int64_t n = int64_t(v.x); r = float(n * 3);",
    "countbits": "r = countbits(uint(v.x));",
    "msad4": "r = msad4(uint(v.x), uint2(1, 2), uint4(3));",
    "dot4add_u8packed": "r = dot4add_u8packed(uint(v.x), 3, 4);",
    "determinant": "float3x3 m = float3x3(v.x); r = determinant(m);",
    "CoopVec": "CoopVec<float, 4> c = CoopVec<float, 4>(v.x); r = (c + c)[1];",
    "CoopVec.load": "CoopVec<float, 4> c = CoopVec<float, 4>.load(bytes, 0); r = c[1];",
    "coopVecMatMul": "let c = coopVecMatMul<float, 4, 4>(CoopVec<float, 4>(v.x), CoopVecComponentType.Float32, bytes, 0, CoopVecComponentType.Float32, CoopVecMatrixLayout.RowMajor, false, 16); r = c[1];",
    "CoopMat": "Matrix c = Matrix(v.x); c = c + c; r = c[1];",
    # What only a host sees.
    "abort": "if (v.x > 1) abort();",
    "debugBreak": "if (v.x > 1) debugBreak();",
    "printf": 'printf("%f", v.x);',
    "getRealtimeClockLow": "r = getRealtimeClockLow();",
    "clockARB": "r = clockARB();",
}

# What only some calls need, because it alone would make a program impossible on some targets.
OWN = {
    "groupshared": "groupshared float together[2];",
    "groupshared InterlockedAdd": "groupshared uint counter;",
    "groupshared Atomic": "groupshared Atomic<uint> own;",
    "workgroupUniformLoad": "groupshared float together[2];",
    "pointer": "uniform float4* pointed;",
    "handle": "uniform Texture2D.Handle near;",
    "SubpassLoad": "[[vk::input_attachment_index(0)]] SubpassInput<float4> before;",
    "DispatchMesh": "groupshared Payload sent;",
    "CoopMat": "typealias Matrix = linalg::CoopMat<float, MemoryScope.Subgroup, 4, 4, linalg::CoopMatMatrixUse.MatrixA>;",
}

FOLDED = '[shader("hull")] [domain("tri")] [partitioning("integer")] [outputtopology("triangle_cw")] [outputcontrolpoints(3)] [patchconstantfunc("fold")]'
HULL = f"{FOLDED} Vertex main(InputPatch<Vertex, 3> p, uint n : SV_OutputControlPointID)"
MESH = '[shader("mesh")] [outputtopology("triangle")] [numthreads(1, 1, 1)] void main(uint3 i : SV_DispatchThreadID, OutputVertices<Vertex, 3> a, OutputIndices<uint3, 1> t)'

# Shaders with a place for a call, and the stage in which that place is. The size of a group matters for derivatives.
PLACES = {
    "vertex": ("vertex", '[shader("vertex")] float4 main(float4 v : V) : SV_Position { @ return r; }'),
    "fragment": ("fragment", '[shader("fragment")] float4 main(float4 v : V) : SV_Target { @ return r; }'),
    "group of quads": ("compute", '[shader("compute")] [numthreads(4, 1, 1)] void main(uint3 i : SV_DispatchThreadID) { float4 v = i.xyzz; @ results[i.x] = r; }'),
    "group of one": ("compute", '[shader("compute")] [numthreads(1, 1, 1)] void main(uint3 i : SV_DispatchThreadID) { float4 v = i.xyzz; @ results[i.x] = r; }'),
    "geometry": ("geometry", '[shader("geometry")] [maxvertexcount(3)] void main(triangle Vertex p[3], inout TriangleStream<Vertex> s) { float4 v = p[0].v; @ Vertex q = { r, r }; s.Append(q); s.Append(q); s.Append(q); }'),
    "hull": ("hull", f"Factors fold() {{ return {{ {{ 1, 1, 1 }}, 1 }}; }}\n{HULL} {{ float4 v = p[n].v; @ Vertex q = {{ r, r }}; return q; }}"),
    "patch": ("hull", f"Factors fold(InputPatch<Vertex, 3> p) {{ float4 v = p[0].v; @ return {{ {{ r.x, r.y, r.z }}, r.w }}; }}\n{HULL} {{ return p[n]; }}"),
    "domain": ("domain", '[shader("domain")] [domain("tri")] Vertex main(Factors f, float3 b : SV_DomainLocation, const OutputPatch<Vertex, 3> p) { float4 v = p[0].v; @ Vertex q = { r, r }; return q; }'),
    "mesh": ("mesh", MESH + " { float4 v = i.xyzz; @ SetMeshOutputCounts(3, 1); for (int k = 0; k < 3; k++) { Vertex q = { r, r }; a[k] = q; } t[0] = uint3(0, 1, 2); }"),
    "amplification": ("amplification", 'groupshared Payload given;\n[shader("amplification")] [numthreads(1, 1, 1)] void main(uint3 i : SV_DispatchThreadID) { float4 v = i.xyzz; @ given.color = r; DispatchMesh(1, 1, 1, given); }'),
    "raygeneration": ("raygeneration", '[shader("raygeneration")] void main() { float4 v = results[2]; @ results[0] = r; }'),
    "intersection": ("intersection", '[shader("intersection")] void main() { float4 v = results[2]; @ results[0] = r; }'),
    "anyhit": ("anyhit", '[shader("anyhit")] void main(inout Payload p, in Attributes a) { float4 v = p.color; @ p.color = r; }'),
    "closesthit": ("closesthit", '[shader("closesthit")] void main(inout Payload p, in Attributes a) { float4 v = p.color; @ p.color = r; }'),
    "miss": ("miss", '[shader("miss")] void main(inout Payload p) { float4 v = p.color; @ p.color = r; }'),
    "callable": ("callable", '[shader("callable")] void main(inout Payload p) { float4 v = p.color; @ p.color = r; }'),
    "node with groups": ("node", '[shader("node")] [NodeLaunch("broadcasting")] [NodeDispatchGrid(1, 1, 1)] [numthreads(4, 4, 1)] void main(DispatchNodeInputRecord<Record> n, uint3 i : SV_DispatchThreadID) { float4 v = i.xyzz; @ results[i.x] = r; }'),
    "node with one group": ("node", '[shader("node")] [NodeLaunch("coalescing")] [numthreads(1, 1, 1)] void main([MaxRecords(4)] GroupNodeInputRecords<Record> n, uint3 i : SV_GroupThreadID) { float4 v = i.xyzz; @ results[i.x] = r; }'),
    "node without groups": ("node", '[shader("node")] [NodeLaunch("thread")] void main(ThreadNodeInputRecord<Record> n) { float4 v = n.Get().number; @ results[1] = r; }'),
    # A library has it without any shader, and nobody knows which stage calls it.
    "exported function": ("", 'export float4 outside(float4 v) { @ return r; }'),
}


# Values that a shader exchanges with the hardware or with other stages, each with a type that fits.
VALUES = {
    "SV_Position": "float4",
    "SV_Target": "float4",
    "SV_Target1": "float4",
    "SV_Depth": "float",
    "SV_DepthGreaterEqual": "float",
    "SV_DepthLessEqual": "float",
    "SV_Coverage": "uint",
    "SV_InnerCoverage": "uint",
    "SV_StencilRef": "uint",
    "SV_IsFrontFace": "bool",
    "SV_SampleIndex": "uint",
    "SV_VertexID": "uint",
    "SV_InstanceID": "uint",
    "SV_StartVertexLocation": "int",
    "SV_StartInstanceLocation": "uint",
    "SV_VulkanVertexID": "int",
    "SV_VulkanInstanceID": "int",
    "SV_DrawIndex": "int",
    "SV_PrimitiveID": "uint",
    "SV_Barycentrics": "float3",
    "SV_ViewID": "uint",
    "SV_ViewportArrayIndex": "uint",
    "SV_RenderTargetArrayIndex": "uint",
    "SV_ClipDistance": "float",
    "SV_CullDistance": "float",
    "SV_PointSize": "float",
    "SV_PointCoord": "float2",
    "SV_ShadingRate": "uint",
    "SV_DispatchThreadID": "uint3",
    "SV_GroupID": "uint3",
    "SV_GroupThreadID": "uint3",
    "SV_GroupIndex": "uint",
    "SV_GSInstanceID": "uint",
    "SV_OutputControlPointID": "uint",
    "SV_TessFactor": "float[3]",
    "SV_InsideTessFactor": "float",
    "SV_DomainLocation": "float3",
    "SV_CullPrimitive": "bool",
    "SV_WaveLaneCount": "uint",
    "SV_WaveLaneIndex": "uint",
    "SV_QuadLaneIndex": "uint",
    "SV_WaveIndex": "uint",
    "SV_DeviceIndex": "int",
    "SV_FragSize": "int2",
    "SV_FragInvocationCount": "int",
    "SV_VulkanSamplePosition": "float2",
    # Values of the program, each of which takes another way through a stage.
    "COLOR": "float4",
    "KIND": "uint",
    "WEIGHTS": "float3[3]",
    "TURN": "float2x2",
}

FACTORS = ("SV_TessFactor", "SV_InsideTessFactor")
PLACE = ("SV_Position",)

# Shaders with a place for a value: its stage, the values that the struct around it needs too, and the text.
# There `$loose` declares the value as a parameter, `$fields` as a field, `$set` sets all fields of `o`, and `$x` is one number of the value.
SITES = {
    "input of a vertex shader": ("vertex", (), '[shader("vertex")] float4 main($loose) : SV_Position { return float($x); }'),
    "output of a vertex shader": ("vertex", PLACE, 'struct Own { $fields }\n[shader("vertex")] Own main(float4 v : V) { Own o; $set return o; }'),
    "points that a hull shader takes": ("hull", PLACE, f"struct Own {{ $fields }}\nFactors fold() {{ return {{ {{ 1, 1, 1 }}, 1 }}; }}\n{FOLDED} Vertex main(InputPatch<Own, 3> p, uint n : SV_OutputControlPointID) {{ float r = float(p[n].$x); Vertex q = {{ r, r }}; return q; }}"),
    "input of a hull shader": ("hull", (), f"Factors fold() {{ return {{ {{ 1, 1, 1 }}, 1 }}; }}\n{FOLDED} Vertex main(InputPatch<Vertex, 3> p, $loose) {{ float r = float($x); Vertex q = {{ r, r }}; return q; }}"),
    "points that a hull shader gives": ("hull", PLACE, f"struct Own {{ $fields }}\nFactors fold() {{ return {{ {{ 1, 1, 1 }}, 1 }}; }}\n{FOLDED} Own main(InputPatch<Vertex, 3> p, uint n : SV_OutputControlPointID) {{ Own o; $set return o; }}"),
    "input of the function for a patch": ("hull", (), f"Factors fold(InputPatch<Vertex, 3> p, $loose) {{ float r = float($x); return {{ {{ r, r, r }}, r }}; }}\n{HULL} {{ return p[n]; }}"),
    "output of the function for a patch": ("hull", FACTORS, f"struct Own {{ $fields }}\nOwn fold(InputPatch<Vertex, 3> p) {{ Own o; $set return o; }}\n{HULL} {{ return p[n]; }}"),
    "points that a domain shader takes": ("domain", PLACE, 'struct Own { $fields }\n[shader("domain")] [domain("tri")] float4 main(Factors f, float3 b : SV_DomainLocation, const OutputPatch<Own, 3> p) : SV_Position { return float(p[0].$x); }'),
    "input of a domain shader": ("domain", (), '[shader("domain")] [domain("tri")] float4 main(Factors f, $loose, const OutputPatch<Vertex, 3> p) : SV_Position { return float($x); }'),
    "patch that a domain shader takes": ("domain", FACTORS, 'struct Own { $fields }\n[shader("domain")] [domain("tri")] float4 main(Own o, float3 b : SV_DomainLocation, const OutputPatch<Vertex, 3> p) : SV_Position { return float(o.$x); }'),
    "output of a domain shader": ("domain", PLACE, 'struct Own { $fields }\n[shader("domain")] [domain("tri")] Own main(Factors f, float3 b : SV_DomainLocation, const OutputPatch<Vertex, 3> p) { Own o; $set return o; }'),
    "vertices that a geometry shader takes": ("geometry", PLACE, 'struct Own { $fields }\n[shader("geometry")] [maxvertexcount(3)] void main(triangle Own p[3], inout TriangleStream<Vertex> s) { float r = float(p[0].$x); Vertex q = { r, r }; s.Append(q); s.Append(q); s.Append(q); }'),
    "input of a geometry shader": ("geometry", (), '[shader("geometry")] [instance(2)] [maxvertexcount(3)] void main(triangle Vertex p[3], $loose, inout TriangleStream<Vertex> s) { float r = float($x); Vertex q = { r, r }; s.Append(q); s.Append(q); s.Append(q); }'),
    "output of a geometry shader": ("geometry", PLACE, 'struct Own { $fields }\n[shader("geometry")] [maxvertexcount(3)] void main(triangle Vertex p[3], inout TriangleStream<Own> s) { Own o; $set s.Append(o); s.Append(o); s.Append(o); }'),
    "input of a fragment shader": ("fragment", (), '[shader("fragment")] float4 main($loose) : SV_Target { return float($x); }'),
    "output of a fragment shader": ("fragment", ("SV_Target",), 'struct Own { $fields }\n[shader("fragment")] Own main(float4 v : V) { Own o; $set return o; }'),
    "input of a compute shader": ("compute", (), '[shader("compute")] [numthreads(4, 1, 1)] void main($loose) { results[0] = float($x); }'),
    "output of a compute shader": ("compute", (), 'struct Own { $fields }\n[shader("compute")] [numthreads(4, 1, 1)] void main(out Own o) { $set }'),
    "input of a mesh shader": ("mesh", (), '[shader("mesh")] [outputtopology("triangle")] [numthreads(1, 1, 1)] void main($loose, OutputVertices<Vertex, 3> a, OutputIndices<uint3, 1> t) { SetMeshOutputCounts(3, 1); for (int k = 0; k < 3; k++) { Vertex q = { float($x), 1 }; a[k] = q; } t[0] = uint3(0, 1, 2); }'),
    "vertices of a mesh": ("mesh", PLACE, 'struct Own { $fields }\n[shader("mesh")] [outputtopology("triangle")] [numthreads(1, 1, 1)] void main(OutputVertices<Own, 3> a, OutputIndices<uint3, 1> t) { SetMeshOutputCounts(3, 1); Own o; $set a[0] = o; a[1] = o; a[2] = o; t[0] = uint3(0, 1, 2); }'),
    "primitives of a mesh": ("mesh", (), f"struct Own {{ $fields }}\n{MESH[:-1]}, OutputPrimitives<Own, 1> b) {{ SetMeshOutputCounts(3, 1); for (int k = 0; k < 3; k++) {{ Vertex q = {{ 1, 1 }}; a[k] = q; }} t[0] = uint3(0, 1, 2); Own o; $set b[0] = o; }}"),
    "input of an amplification shader": ("amplification", (), 'groupshared Payload given;\n[shader("amplification")] [numthreads(1, 1, 1)] void main($loose) { given.color = float($x); DispatchMesh(1, 1, 1, given); }'),
    "input of a ray generation shader": ("raygeneration", (), '[shader("raygeneration")] void main($loose) { results[0] = float($x); }'),
    "input of a miss shader": ("miss", (), '[shader("miss")] void main(inout Payload p, $loose) { p.color = float($x); }'),
    "input of a node": ("node", (), '[shader("node")] [NodeLaunch("broadcasting")] [NodeDispatchGrid(1, 1, 1)] [numthreads(4, 1, 1)] void main(DispatchNodeInputRecord<Record> n, $loose) { results[0] = float($x); }'),
}


# Types with other numbers than most values have, with more of them, and with another order.
TYPES = ["bool", "int8_t", "int3", "double2", "uint64_t", "float[9]", "half2x2"]


def with_call(call, place):
    """A whole shader with a call in a place."""
    stage, shader = PLACES[place]
    if call == "GetAttributeAtVertex" and stage == "fragment":
        # The input itself has to say that it is not interpolated.
        shader = shader.replace("float4 v : V", "pervertex float4 v : V")
    code = shader.replace("@", f"float4 r = v; {CALLS[call]}")
    return f"{DECLARATIONS}{OWN.get(call, '')}\n{code}\n"


def with_value(value, site, type=None):
    """A whole shader with a value in a place."""

    def parts(type):
        """A type without the length of an array, the length, and how to come to a number in it."""
        elem, _, length = type.partition("[")
        number = "[0][0]" if re.search(r"\dx\d$", elem) else ".x" if re.search(r"[a-z]\d$", elem) else ""
        return elem, length.rstrip("]"), ("[0]" if length else "") + number

    def declared(type, name, semantic):
        elem, length, _ = parts(type)
        return f"{elem} {name}{f'[{length}]' if length else ''} : {semantic}"

    def filled(type, name):
        elem, length, _ = parts(type)
        places = [f"[{k}]" for k in range(int(length))] if length else [""]
        return " ".join(f"o.{name}{p} = {elem}(1);" for p in places)

    _, others, shader = SITES[site]
    type = type or VALUES[value]
    fields = [(type, "x", value)] + [(VALUES[o], f"y{k}", o) for k, o in enumerate(others) if o != value]
    return DECLARATIONS + string.Template(shader).substitute(
        loose=declared(type, "x", value),
        fields=" ".join(declared(*f) + ";" for f in fields),
        set=" ".join(filled(t, name) for t, name, _ in fields),
        x="x" + parts(type)[2],
    ) + "\n"


def main():
    parser = argparse.ArgumentParser(description=__doc__.split("\n")[0])
    parser.add_argument("--slagc", default=str(validate.ROOT / "target/release/slagc"))
    parser.add_argument("--keep", help="a folder for the generated files")
    parser.add_argument("names", nargs="*", metavar="call or value")
    args = parser.parse_args()
    unknown = [n for n in args.names if n not in CALLS and n not in VALUES]
    if unknown:
        sys.exit(f"not in the tables: {', '.join(unknown)}")
    judges = {t: validate.judge_of(t) for t in validate.TARGETS}
    folder = pathlib.Path(args.keep or tempfile.mkdtemp(prefix="slag-stages-"))
    folder.mkdir(parents=True, exist_ok=True)

    def check(job):
        title, stage, target = job
        name = re.sub(r"\W+", "-", title)
        file = folder / f"{name}.slang"
        out = folder / f"{name}.{validate.TARGETS[target][0]}"
        out.unlink(missing_ok=True)
        entry = "main" if stage else ""
        chosen = ["-entry", entry] if entry else ["-whole-program"]
        options = ["-target", target, *chosen, "-experimental-feature"]
        code, text = validate.run([args.slagc, str(file), *options, "-o", str(out)])
        if "panicked" in text or "[S0002]" in text:
            return "slag failed", text
        if code != 0:
            return "refused", ""
        if judges[target] is None:
            return "not judged", ""
        code, said = validate.judged(judges[target], out, entry, stage)
        if code == 0:
            return "accepted", ""
        if validate.unknown_extension(said):
            return "not judged", ""
        if target in ("hlsl", "wgsl") and re.search(r"warning\[(E55204|E36107|E31211|S0515)\]", text):
            return "warned", ""
        return "rejected", said

    counts = {t: collections.Counter() for t in validate.TARGETS}
    is_wrong = False
    pool = concurrent.futures.ThreadPoolExecutor(os.cpu_count())

    def try_all(shaders):
        """Judges shaders, each with its title, its stage, its text and the targets, and gives the titles and targets of those that are accepted."""
        nonlocal is_wrong
        jobs = []
        for title, stage, text, targets in shaders:
            name = re.sub(r"\W+", "-", title)
            (folder / f"{name}.slang").write_text(text)
            jobs += [(title, stage, t) for t in targets]
        accepted = set()
        for (title, _, target), (state, text) in zip(jobs, pool.map(check, jobs)):
            counts[target][state] += 1
            if state == "accepted":
                accepted.add((title, target))
            if text:
                is_wrong = True
                print(f"{title}, for {target}: {state}\n{text}")
        return accepted

    def targets_of(stage):
        """Only Direct3D has nodes."""
        return ["hlsl", "dxil"] if stage == "node" else list(validate.TARGETS)

    calls = [c for c in CALLS if c in (args.names or CALLS)]
    try_all([(f"{c} in {p}", PLACES[p][0], with_call(c, p), targets_of(PLACES[p][0])) for c in calls for p in PLACES])
    pairs = {f"{v} as {s}": (v, s) for v in VALUES for s in SITES if v in (args.names or VALUES)}
    fits = try_all([(title, SITES[s][0], with_value(v, s), targets_of(SITES[s][0])) for title, (v, s) in pairs.items()])
    others = [(f"{title} with {type}", type, title) for title in pairs for type in TYPES]
    try_all([(name, SITES[pairs[title][1]][0], with_value(*pairs[title], type), [t for t in validate.TARGETS if (title, t) in fits]) for name, type, title in others])
    for target, judge in judges.items():
        states = ", ".join(f"{n} {s}" for s, n in sorted(counts[target].items()))
        print(f"{target:6} {states} ({judge[0] if judge else 'no validator here'})")
    if not args.keep:
        shutil.rmtree(folder)
    sys.exit(1 if is_wrong else 0)


if __name__ == "__main__":
    main()
