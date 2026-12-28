// Functions of GLSL take no buffers.

struct Light { float3 color; float power; }

export float3 lit(StructuredBuffer<Light> lights, uint i) { return lights[i].color * lights[i].power; }
export float3 shone(ConstantBuffer<Light> light) { return light.color; }
