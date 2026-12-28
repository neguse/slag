// What only one stage has, and what a program says to the device it runs on.

#define NEEDS [require(glsl_hlsl_spirv, fragmentprocessing)]

// The inputs of a fragment shader, computed for another place than the pixel.
NEEDS [__op("attribute.centroid")] T EvaluateAttributeAtCentroid<T : __BuiltinArithmeticType>(__constref T x);
NEEDS [__op("attribute.centroid")] vector<T, N> EvaluateAttributeAtCentroid<T : __BuiltinArithmeticType, let N : int>(__constref vector<T, N> x);
NEEDS [__op("attribute.centroid")] matrix<T, N, M> EvaluateAttributeAtCentroid<T : __BuiltinArithmeticType, let N : int, let M : int>(__constref matrix<T, N, M> x);
NEEDS [__op("attribute.sample")] T EvaluateAttributeAtSample<T : __BuiltinArithmeticType>(__constref T x, uint sampleindex);
NEEDS [__op("attribute.sample")] vector<T, N> EvaluateAttributeAtSample<T : __BuiltinArithmeticType, let N : int>(__constref vector<T, N> x, uint sampleindex);
NEEDS [__op("attribute.sample")] matrix<T, N, M> EvaluateAttributeAtSample<T : __BuiltinArithmeticType, let N : int, let M : int>(__constref matrix<T, N, M> x, uint sampleindex);
NEEDS [__op("attribute.snapped")] T EvaluateAttributeSnapped<T : __BuiltinArithmeticType>(__constref T x, int2 offset);
NEEDS [__op("attribute.snapped")] vector<T, N> EvaluateAttributeSnapped<T : __BuiltinArithmeticType, let N : int>(__constref vector<T, N> x, int2 offset);
NEEDS [__op("attribute.snapped")] matrix<T, N, M> EvaluateAttributeSnapped<T : __BuiltinArithmeticType, let N : int, let M : int>(__constref matrix<T, N, M> x, int2 offset);
#undef NEEDS

#define NEEDS [require(glsl_hlsl_spirv, getattributeatvertex)]
NEEDS [__op("attribute.vertex")] T GetAttributeAtVertex<T : __BuiltinType>(__constref T attribute, uint vertexIndex);
NEEDS [__op("attribute.vertex")] vector<T, N> GetAttributeAtVertex<T : __BuiltinType, let N : int>(__constref vector<T, N> attribute, uint vertexIndex);
NEEDS [__op("attribute.vertex")] matrix<T, N, M> GetAttributeAtVertex<T : __BuiltinType, let N : int, let M : int>(__constref matrix<T, N, M> attribute, uint vertexIndex);
#undef NEEDS

[require(hlsl, sm_4_0)] [require(metal)] [__op("target_samples")] uint GetRenderTargetSampleCount();
[require(hlsl, sm_4_0)] [require(metal)] [__op("sample_position")] float2 GetRenderTargetSamplePosition(int Index);

// Threads of the same pixel run what is between these one after the other.
[require(glsl_spirv, GL_ARB_fragment_shader_interlock, fragment)] [__op("interlock.begin")] void beginInvocationInterlock();
[require(glsl_spirv, GL_ARB_fragment_shader_interlock, fragment)] [__op("interlock.end")] void endInvocationInterlock();

// The groups of a compute shader.
[require(compute)] [require(meshshading)] [__op("system_value.group_size")] int3 WorkgroupSize();
[require(glsl_spirv, GLSL_430_SPIRV_1_0_compute)] [require(glsl_metal_spirv, meshshading)] [require(metal, compute)] [require(wgsl, compute)] [__op("system_value.group_count")] uint3 WorkgroupCount();

[__op("uniform_load")] T __loadForGroup<T>(__ref T v);
[__op("uniform_load")] T __loadForGroup<T : IAtomicable>(__ref Atomic<T> v);

// Reads a variable of the group and tells WGSL that all threads get the same value.
T workgroupUniformLoad<T>(__ref T v)
{
    __target_switch
    {
    case wgsl: return __loadForGroup(v);
    default: return v;
    }
}
T workgroupUniformLoad<T : IAtomicable>(__ref Atomic<T> v)
{
    __target_switch
    {
    case wgsl: return __loadForGroup(v);
    default: return v.load();
    }
}

#define NEEDS [require(cpp_cuda_glsl_hlsl_spirv, shaderclock)]
[NonUniformReturn] NEEDS uint getRealtimeClockLow() { return getRealtimeClock().x; }
[NonUniformReturn] NEEDS [__op("clock.device")] uint2 getRealtimeClock();
[require(glsl_spirv, GL_ARB_shader_clock)] [__op("clock.subgroup")] uint2 clock2x32ARB();
[require(glsl_spirv, GL_ARB_shader_clock64)] [__op("clock.subgroup")] uint64_t clockARB();
#undef NEEDS

[require(cpp_hlsl)] [__op("abort")] void abort();
[require(abort)] [__op("abort")] void abort<each T>(NativeString format, expand each T args);
[require(cpp_cuda_glsl_hlsl_llvm, breakpoint)] [__op("debug_break")] void debugBreak();

// Tells the check for uniform values that a value is the same for all threads that work together.
[__magic("same_value")] T asDynamicUniform<T>(T v);

// What an earlier subpass has written for the same pixel.

[__magic("subpass")] [require(glsl_hlsl_metal_spirv, subpass)]
struct __SubpassImpl<T, let isMS : int> {}
typealias SubpassInput<T = float4, let isMS : int = 0> = __SubpassImpl<T, isMS>;
typealias SubpassInputMS<T = float4, let isMS : int = 1> = __SubpassImpl<T, isMS>;
extension<T> __SubpassImpl<T, 0>
{
    [require(glsl_hlsl_metal_spirv, subpass)] [__op("subpass_load")] T SubpassLoad();
}
extension<T> __SubpassImpl<T, 1>
{
    [require(glsl_hlsl_metal_spirv, subpass)] [__op("subpass_load")] T SubpassLoad(int sample);
}
