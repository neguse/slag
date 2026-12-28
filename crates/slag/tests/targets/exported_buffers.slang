// targets: metal wgsl hlsl-6.6
// Other code hands buffers to these functions. A struct is stored in another way in each kind of them, and each way has a name of its own.

struct Light { float3 color; float power; float2x3 turn; bool on; }
struct Scene { StructuredBuffer<Light> lights; ConstantBuffer<Light> sun; uint count; }

export Light brighter(Light light, float by)
{
    light.power *= by;
    return light;
}
export float3 lit(Scene scene, float3 at)
{
    float3 sum = scene.sun.on ? scene.sun.color : 0;
    for (uint i = 0; i < scene.count; i++)
        sum += scene.lights[i].color * mul(scene.lights[i].turn, at).x;
    return sum;
}
export void keep(RWStructuredBuffer<Light> lights, uint i, Light light) { lights[i] = light; }
export uint word(ByteAddressBuffer bytes, uint at) { return bytes.Load(at); }
