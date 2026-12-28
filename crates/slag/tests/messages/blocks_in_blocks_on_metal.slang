// targets: metal
struct Lights
{
    StructuredBuffer<float4> colors;
}

struct Scene
{
    ConstantBuffer<Lights> lights;
}

ParameterBlock<Scene> scene;
RWStructuredBuffer<float4> result;

[shader("compute")]
[numthreads(1, 1, 1)]
void read()
{
    result[0] = scene.lights.colors[0];
}
