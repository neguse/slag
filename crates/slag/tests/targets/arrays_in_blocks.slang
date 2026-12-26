// targets: metal hlsl-6.0 glsl spirv
// Data and resources of a block lie in arrays of structs, however deep, and also when the array is the whole block.
struct Surface { RWStructuredBuffer<float> list; Texture2D<float4> image; int count; }
struct Group { Surface surfaces[2]; int padding; }
struct Scene { Group groups[3]; RWStructuredBuffer<float> all; }
struct Tool { float scale; ParameterBlock<Array<Surface, 2>> surfaces; ConstantBuffer<float> weights[3]; }

ParameterBlock<Array<Scene, 2>> scenes;
ParameterBlock<Array<Array<Texture2D<float4>, 5>, 2>> images;
ParameterBlock<Array<Surface, 4>> surfaces;
ParameterBlock<Tool> tool;
RWStructuredBuffer<float> result;

[shader("compute")] [numthreads(1, 1, 1)]
void draw(uint3 id : SV_DispatchThreadID)
{
    result[0] = scenes[id.x].groups[id.y].surfaces[1].list[id.z] + scenes[1].all[0];
    result[1] = scenes[0].groups[2].padding + scenes[0].groups[id.z].surfaces[0].count;
    result[2] = scenes[1].groups[2].surfaces[1].image.Load(int3(0)).x + images[id.x][3].Load(int3(0)).x;
    result[3] = surfaces[id.x].list[1] + surfaces[2].count;
    result[4] = tool.surfaces[1].list[1] + tool.surfaces[id.x].count + tool.scale * tool.weights[id.y] + tool.weights[2];
}
