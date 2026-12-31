// targets: spirv
// A buffer or a struct with resources becomes variables of the module, and no type of SPIR-V stands for those.

struct Material { Texture2D<float4> color; float roughness; }
struct Data { float3 value; }

RWStructuredBuffer<uint> result;

[numthreads(1, 1, 1)]
[shader("compute")]
void main(uint3 id : SV_DispatchThreadID)
{
    uint x = id.x;
    spirv_asm { %a:$$RWStructuredBuffer<float4> = OpUndef; };
    spirv_asm { %a:$$ByteAddressBuffer = OpUndef; };
    spirv_asm { %a:$$ConstantBuffer<Data>[2] = OpUndef; };
    spirv_asm { %a:$$Material = OpUndef; };
    spirv_asm { %a:$$Optional<Texture2D<float4>> = OpUndef; };
    // These have types of their own.
    spirv_asm { %a = OpTypePointer UniformConstant $$Texture2D<float4>; };
    spirv_asm { %a:$$Data = OpUndef; };
    result[0] = x;
}
