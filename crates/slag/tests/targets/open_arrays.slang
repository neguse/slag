// Arrays of resources that are passed on without their length are found where they are declared.
interface ISet { float4 at(uint i, float2 uv); }

struct Set : ISet
{
    Sampler2D textures[];
    __init(Sampler2D textures[]) { this.textures = textures; }
    float4 at(uint i, float2 uv) { return textures[NonUniformResourceIndex(i)].SampleLevel(uv, 0); }
}

float4 blend<S : ISet>(S set, uint i) { return set.at(i, float2(0.5)) + set.at(i + 1, float2(0.25)); }
float4 both(Sampler2D textures[], uint i) { return blend(Set(textures), i); }

Sampler2D textures[4];
Texture2D<float> depths[2];
RWStructuredBuffer<float4> result;

[shader("compute")]
[numthreads(1, 1, 1)]
void run(uint3 id : SV_DispatchThreadID)
{
    let all = textures;
    let far = depths;
    result[0] = both(all, id.x) * far[id.y].Load(int3(id));
}
