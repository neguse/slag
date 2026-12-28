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
