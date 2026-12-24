struct Material { float4 color; Texture2D map; }
struct Scene { int count; ParameterBlock<Material> material; }

ParameterBlock<Material> materials[4];
Scene scenes[2];
StructuredBuffer<Scene> listed;
struct Holder { ParameterBlock<float> parts[2]; }

// One block with everything in it is fine, and so is a block in a block.
struct All { Material materials[4]; ParameterBlock<Material> last; }
ParameterBlock<All> all;

void f(Scene s)
{
    Scene two[] = { s, s };
    let same = two;
}
