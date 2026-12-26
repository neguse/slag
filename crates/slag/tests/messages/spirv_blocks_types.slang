// Values whose types an instruction does not take. Only the emitter knows them, because functions with generics have several.
struct R { uint count; float3 v; }
struct P { R* r; uint* u; }
[[vk::push_constant]] ConstantBuffer<P> p;
RWStructuredBuffer<uint> c; Texture2D<float4> tex; SamplerState s; Texture2D<uint> ut; RWTexture2D<float4> rw;
[shader("compute")][numthreads(1,1,1)] void fill(uint3 t : SV_DispatchThreadID) {
  uint* u = p.u; uint x = t.x; float f = x; float3 v = f; float3x4 m = 1; float4 w = f; int2 at = int2(t.xy); R whole = { x, v };
  spirv_asm { %a:$$float = OpFAdd $f $x };
  spirv_asm { %a:$$float = OpFAdd $f $v };
  spirv_asm { %a:$$float = OpIAdd $f $f };
  spirv_asm { %a:$$uint = OpConvertSToF $f };
  spirv_asm { %a:$$bool = OpFOrdLessThan $f $x };
  spirv_asm { %a:$$float3 = OpMatrixTimesVector $m $v };
  spirv_asm { %a:$$float3 = OpCompositeConstruct $f $f };
  spirv_asm { %a:$$R = OpCompositeConstruct $x };
  spirv_asm { %a:$$float = OpCompositeExtract $v 3 };
  spirv_asm { %a:$$uint = OpCompositeExtract $v 1 };
  spirv_asm { %a:$$float2 = OpVectorShuffle $v $v 1 7 };
  spirv_asm { %a:$$float4 = OpImageFetch $x $at };
  spirv_asm { %a:$$float4 = OpImageFetch $tex $f };
  spirv_asm { %a:$$float4 = OpImageFetch $ut $at };
  spirv_asm { %a:$$float4 = OpImageSampleExplicitLod $tex $v Lod $f };
  spirv_asm { %a:$$float = OpExtInst glsl450 Sqrt $x };
  spirv_asm { %a:$$float = OpExtInst glsl450 FMax $f $$float3 };
  spirv_asm { %a:$$float2 = OpExtInst glsl450 Length $v };
  spirv_asm { %a:$$uint = OpAtomicIAdd &c[0] Device None $f };
  spirv_asm { %a:$$uint = OpGroupNonUniformBroadcast Subgroup $x $at };
  spirv_asm { %a:$$uint = OpSelect $x $x $x };
  spirv_asm { %a:$$uint* = OpPtrAccessChain $u $x $x };
  spirv_asm { %a = OpTypeInt 31 0; };
  spirv_asm { %a = OpTypeVector $$float 5; };
  spirv_asm { %s = OpString "x"; %a:$$uint = OpExtInst debugPrintf 1 %s };
  spirv_asm { %a:$$void = OpExtInst debugPrintf 1 $x };
  spirv_asm { %v:$$float = OpFAdd $f $f; OpStore &c[0] %v };
  spirv_asm { %a:$$float = OpCompositeExtract $v !x };
  spirv_asm { %a:$$uint = OpAtomicIAdd &x Device None $x };
  spirv_asm { %a:$$uint64_t = OpBitcast &x };
  uint* list[2] = { u, u };
  spirv_asm { %a:$$uint* = OpCompositeExtract $list 0 };
}
