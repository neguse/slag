// Instructions that start rays and shaders, or ask about the lanes and the time.
struct Bare {}
RaytracingAccelerationStructure scene;
Texture2D<float4> tex;
RWStructuredBuffer<uint4> c;
layout(location = 0) rayPayloadEXT static float4 color;
layout(location = 1) callableDataEXT static float light;
[shader("raygeneration")] void start() {
  uint n = c[0].x; int k = c[0].y; float t = n; float2 v = t; float3 o = t; uint64_t big = n; float4 own;
  HitObject hit = HitObject::MakeNop(); Bare bare;
  spirv_asm { OpTraceRayKHR $tex $n $n $n $n $n $o $t $o $t &color };
  spirv_asm { OpTraceRayKHR $scene $t $n $n $n $n $o $t $o $t &color };
  spirv_asm { OpTraceRayKHR $scene $n $n $n $n $big $o $t $o $t &color };
  spirv_asm { OpTraceRayKHR $scene $n $n $n $n $n $v $t $o $t &color };
  spirv_asm { OpTraceRayKHR $scene $n $n $n $n $n $o $t $o $n &color };
  spirv_asm { OpTraceRayKHR $scene $n $n $n $n $n $o $t $o $t &color.x };
  spirv_asm { OpTraceRayKHR $scene $n $n $n $n $n $o $t $o $t &c[0] };
  spirv_asm { OpTraceRayKHR $scene $n $n $n $n $n $o $t $o $t __rayCallableFromLocation(1) };
  spirv_asm { OpTraceRayKHR $scene $n $n $n $n $n $o $t $o $t $o };
  spirv_asm { OpTraceRayKHR $scene $n $n $n $n $n $o $t $o $t &own };
  spirv_asm { OpExecuteCallableKHR $k &light };
  spirv_asm { OpExecuteCallableKHR $n &color };
  spirv_asm { OpHitObjectReorderExecuteShaderEXT &own &bare };
  spirv_asm { OpHitObjectReorderExecuteShaderEXT &hit &bare $t $n };
  spirv_asm { OpHitObjectReorderExecuteShaderEXT &hit &bare $n };
  spirv_asm { OpHitObjectReorderExecuteShaderEXT &hit &bare $n &bare };
  spirv_asm { %a:$$uint = OpReadClockKHR Subgroup };
  spirv_asm { %a:$$uint = OpGroupNonUniformPartitionNV $n };
  spirv_asm { %a:$$uint4 = OpGroupNonUniformPartitionNV $scene };
  spirv_asm { %a:$$void = OpUndef };
  spirv_asm { %a:$$uint = OpCopyObject $scene };
}
