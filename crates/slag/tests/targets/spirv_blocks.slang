// targets: spirv
struct Pair
{
    int first;
    float3 second;
}

struct Record
{
    uint count;
    float4 color;
}

struct Pushed
{
    Record* records;
    uint64_t address;
}

RWStructuredBuffer<Pair> pairs;
RWStructuredBuffer<uint> counts;
RWStructuredBuffer<float4> results;
Texture2D<float4> texture;
Texture2D<uint> numbers;
SamplerState sampler;
Sampler2D<float4> both;
[format("rgba8")]
RWTexture2D<float4> image;
RWTexture2D<half2> small;
[[vk::push_constant]] ConstantBuffer<Pushed> pushed;

groupshared uint shared[4];
static float own;

// Every place that a program can name has an address.
[shader("compute")] [numthreads(4, 1, 1)]
void places(uint3 id : SV_DispatchThreadID)
{
    int five = 5;
    uint one = 1;
    float half = 0.5;
    int single = 3;
    int list[3] = { 1, 2, 3 };
    Pair pair = { 5, float3(id) };
    spirv_asm { OpStore &single $five; OpStore &list[id.x] $five; OpStore &pair.first $five; };
    spirv_asm { OpStore &own $half; OpStore &pairs[2].first $five; };
    uint old = spirv_asm { result:$$uint = OpAtomicIAdd &counts[id.y] Device AcquireRelease|UniformMemory $one };
    old += spirv_asm { result:$$uint = OpAtomicIAdd &shared[1] Workgroup None $one };
    float3 read = spirv_asm { result:$$float3 = OpLoad &pairs[0].second };

    Record* records = pushed.records;
    uint count = spirv_asm { result:$$uint = OpLoad &records->count };
    count += spirv_asm { %z:$$uint = OpLoad &records[2].count Aligned 4; result:$$uint = OpCopyObject %z };
    counts[0] = single + list[1] + pair.first + old + uint(own) + uint(read.y) + count;
}

// What belongs into other sections of the module gets there, and stands there once.
[noinline]
uint declared(uint x)
{
    return spirv_asm
    {
        OpCapability Int16;
        OpName $x "given";
        %short = OpTypeInt 16 1;
        %last:%short = OpConstant 65535;
        %two = OpConstant $$uint 2;
        %same = OpConstant $$uint 2;
        %pair:$$uint2 = OpConstantComposite %two %same;
        %wide:$$uint = OpSConvert %last;
        %place = OpTypePointer Private $$uint;
        %variable:%place = OpVariable Private;
        OpStore %variable %wide;
        %number:$$uint = OpSpecConstant 7;
        OpDecorate %number SpecId 3;
        %sum:$$uint = OpSpecConstantOp OpIAdd %number %same;
        %loaded:$$uint = OpLoad %variable;
        result:$$uint = OpIMul %loaded %sum
    };
}

[noinline]
uint local(uint x)
{
    if (x > 2)
        x = spirv_asm
        {
            %place = OpTypePointer Function $$uint;
            %variable:%place = OpVariable Function;
            OpStore %variable $x;
            result:$$uint = OpLoad %variable
        };
    return x;
}

T scaled<T : __BuiltinFloatingPointType, let N : int>(T x)
{
    return spirv_asm { %n:$$int = OpConstant !N; %f:$$T = OpConvertSToF %n; result:$$T = OpFMul $x %f };
}

[shader("compute")] [numthreads(4, 1, 1)]
void numbers_of_all_kinds()
{
    uint3 id = spirv_asm { result:$$uint3 = OpLoad builtin(GlobalInvocationId:uint3) };
    uint lane = spirv_asm { OpCapability GroupNonUniform; result:$$uint = OpLoad builtin(SubgroupLocalInvocationId:uint) };
    bool isFirst = spirv_asm { result:$$bool = OpGroupNonUniformElect Subgroup };
    uint sum = spirv_asm { result:$$uint = OpGroupNonUniformIAdd Subgroup Reduce $lane };
    spirv_asm { OpControlBarrier Workgroup Workgroup AcquireRelease|WorkgroupMemory };
    counts[id.x] = declared(isFirst ? sum : lane) + local(lane) + declared(1);

    float4 v = results[0];
    float x = v.x;
    float length = spirv_asm { result:$$float = OpExtInst glsl450 Length $v };
    float larger = spirv_asm { %set = OpExtInstImport "GLSL.std.450"; result:$$float = OpExtInst %set FMax $x $length };
    float4x4 m = float4x4(1);
    m[1] = results[2];
    float4 product = spirv_asm { result:$$float4 = OpMatrixTimesVector $m $v };
    results[1] = product + float4(length, larger, scaled<float, 3>(x), scaled<half, 4>(half(v.y)));
    spirv_asm { %text = OpString "x=%f"; %r:$$void = OpExtInst debugPrintf 1 %text $x };
    // What describes the source stands before all functions, and only what is about the code next to it stands here.
    spirv_asm
    {
        %set = OpExtInstImport "NonSemantic.Shader.DebugInfo.100";
        %path = OpString "elsewhere.slang";
        %name = OpString "wide";
        %zero = OpConstant $$uint 0;
        %one = OpConstant $$uint 1;
        %bits = OpConstant $$uint 64;
        %three = OpConstant $$uint 3;
        %wide:$$void = OpExtInst %set DebugTypeBasic %name %bits %three %zero;
        %file:$$void = OpExtInst %set DebugSource %path;
        %line:$$void = OpExtInst %set DebugLine %file %one %one %one %three;
        %end:$$void = OpExtInst %set DebugNoLine;
    };
}

[shader("fragment")]
float4 texels(float4 at : SV_Position) : SV_Target
{
    spirv_asm { OpExecutionMode __entryPoint EarlyFragmentTests; };
    float2 uv = at.xy;
    int2 p = int2(uv);
    half2 two = half2(uv);
    float zero = 0;
    float4 a = spirv_asm
    {
        %pair = OpTypeSampledImage __imageType(texture);
        %both:%pair = OpSampledImage $texture $sampler;
        result:$$float4 = OpImageSampleExplicitLod %both $uv Lod $zero
    };
    a += spirv_asm { result:$$float4 = OpImageSampleImplicitLod $both $uv };
    spirv_asm { OpImageWrite $image $p $a; OpImageWrite $small $p __convertTexel(two); };
    uint n = spirv_asm { %r:__sampledType(uint) = OpImageFetch $numbers $p Lod $(0); __truncate $$uint result __sampledType(uint) %r };
    a += spirv_asm { %part:__imageType(both) = OpImage $both; result:$$float4 = OpImageFetch %part $p Lod $(0) };
    half2 read = spirv_asm
    {
        %same:__imageType(small) = OpCopyObject $small;
        %r:__sampledType(half2) = OpImageRead %same $p;
        __truncate $$half2 result __sampledType(half2) %r
    };
    float change = spirv_asm { OpCapability DerivativeControl; %x:$$float = OpCompositeExtract $uv 0; result:$$float = OpDPdxFine %x };
    for (int i = 0; i < 4; i++)
    {
        if (at.x > i)
            spirv_asm { OpTerminateInvocation };
        a += change;
    }
    if (n > 3)
        spirv_asm { OpKill };
    return a + read.xyxy;
}
