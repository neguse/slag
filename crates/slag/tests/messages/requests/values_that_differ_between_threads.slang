Texture2D<float4> textures[8];
RWStructuredBuffer<float4> result;

struct Material { dynamic_uniform int texture; }

float4 color(dynamic_uniform int texture) { return textures[texture].Load(int3(0)); }

[shader("compute")]
[numthreads(4, 1, 1)]
void main(int id : SV_DispatchThreadID, uniform int from_the_host)
{
    result[0] = color(from_the_host);
    result[1] = color(id);
    result[2] = color(asDynamicUniform(id));
    Material m;
    m.texture = from_the_host;
    m.texture = id;
    result[3] = color(m.texture);
}
