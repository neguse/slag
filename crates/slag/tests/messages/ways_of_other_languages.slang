// What GLSL and WGSL have as functions and variables, and what is written in another way here.
Texture2D t;
RWTexture2D<float4> image;
SamplerState s;
RWStructuredBuffer<float4> b;
groupshared uint shared;

float4 sampled(float2 uv) {
    int2 size = textureSize(t, 0) + textureDimensions(t) + imageSize(image);
    return texture(t, uv) + textureSample(t, s, uv) + textureLod(t, uv, 0) + textureSampleLevel(t, s, uv, 0)
        + textureGrad(t, uv, uv, uv) + textureSampleGrad(t, s, uv, uv, uv) + textureGather(t, uv)
        + texelFetch(t, int2(uv), 0) + textureLoad(t, int2(uv), 0) + imageLoad(image, int2(uv));
}
void written(int2 at, float4 v) {
    imageStore(image, at, v);
    textureStore(image, at, v);
    b[0] = mod(v, 2.0) * arrayLength(b);
    uint old = atomicExchange(shared, 1) + atomicCompSwap(shared, 1, 2);
    float4x4 m = matrixCompMult(float4x4(1), float4x4(2));
}
bool compared(float2 a, float2 b) {
    return any(greaterThan(a, b)) || any(lessThan(a, b)) || any(greaterThanEqual(a, b)) || any(lessThanEqual(a, b))
        || any(equal(a, b)) || any(notEqual(a, b)) || any(not(a == b));
}
void vertex() {
    uint n = gl_VertexIndex + gl_VertexID + gl_InstanceIndex + gl_InstanceID + gl_ViewIndex;
    gl_Position = 0;
    gl_PointSize = 1;
    gl_ClipDistance[0] = 1;
    gl_CullDistance[0] = 1;
    gl_Layer = 0;
    gl_ViewportIndex = 0;
    gl_TessLevelOuter[0] = 1;
    gl_TessLevelInner[0] = 1;
    float3 place = gl_TessCoord;
}
void fragment() {
    float4 at = gl_FragCoord;
    float2 inside = gl_PointCoord;
    float3 corners = gl_BaryCoordEXT;
    int n = gl_FrontFacing ? gl_PrimitiveID : gl_SampleID;
    uint covered = gl_SampleMaskIn[0];
    gl_FragColor = at;
    gl_FragDepth = 0;
    gl_SampleMask[0] = 1;
}
void compute() {
    uint3 n = gl_GlobalInvocationID + gl_LocalInvocationID + gl_WorkGroupID;
    uint k = gl_LocalInvocationIndex + gl_SubgroupSize + gl_SubgroupInvocationID;
}
void primitives() {
    EmitVertex();
    EmitStreamVertex(0);
    EndPrimitive();
    EndStreamPrimitive(0);
    EmitMeshTasksEXT(1, 1, 1);
    float4 first = gl_in[0];
    gl_out[0] = first;
    gl_MeshVerticesEXT[0] = first;
    gl_MeshVerticesNV[0] = first;
    gl_MeshPrimitivesEXT[0] = first;
    gl_MeshPrimitivesNV[0] = first;
    gl_PrimitiveTriangleIndicesEXT[0] = uint3(0, 1, 2);
    gl_PrimitiveIndicesNV[0] = 0;
    gl_PrimitiveLineIndicesEXT[0] = uint2(0, 1);
    gl_PrimitivePointIndicesEXT[0] = 0;
}
void draws() {
    int n = gl_DrawID + gl_DrawIDARB + gl_BaseVertex + gl_BaseVertexARB + gl_BaseInstance + gl_BaseInstanceARB;
    int k = gl_PrimitiveIDIn + gl_ShadingRateEXT;
    gl_PrimitiveShadingRateEXT = 0;
    gl_FragData[0] = 0;
    float3 corners = gl_BaryCoordNoPerspEXT;
}
void residency(float2 uv, float4 texel) {
    texel = textureClampARB(t, uv, 1.0);
    int status = sparseTextureARB(t, uv, texel) + sparseTexelFetchARB(t, int2(uv), 0, texel) + sparseImageLoadARB(image, int2(uv), texel);
}
void hints(bool c) {
    if (expectEXT(c, true)) demote;
    assumeEXT(c);
    atomicStore(shared, atomicLoad(shared));
}
coopmat<float, 1, 8, 8, 0> matrix;
fcoopmatNV<32, 1, 8, 8> second;
icoopmatNV<32, 1, 8, 8> third;
ucoopmatNV<32, 1, 8, 8> fourth;
coopvecNV<float, 4> five;
void matrices() {
    coopMatLoad(matrix, b, 0, 4, 0);
    coopMatLoadNV(matrix, b, 0, 4, false);
    coopMatStore(matrix, b, 0, 4, 0);
    coopMatStoreNV(matrix, b, 0, 4, false);
}
