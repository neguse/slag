// Names of C, GLSL, WGSL and Metal for what has another name here.
struct Input { char a; i8 b; short c; i16 d; long e; i64 f; uchar g; u8 h; ushort i; u16 j; ulong k; u64 l; }
struct Numbers { unsigned a; u32 b; signed c; i32 d; f16 e; f32 f; f64 g; }
struct Vectors { vec2 a; ivec3 b; uvec4 c; bvec2 d; dvec3 e; f16vec4 f; i8vec2 g; u16vec3 h; vec4f i; vec3h j; vec2i k; vec3u l; }
struct Matrices { mat2 a; mat3x4 b; dmat4 c; f16mat2x3 d; mat4x4f e; mat3x2h f; }
sampler smooth;
sampler_comparison nearer;
image2D colors;
uimage2DArray counts;
iimage3D cells;
groupshared atomic_int first;
groupshared atomic_uint second;
groupshared uint shared;
RWStructuredBuffer<float> b;

void math(float x, uint u, int i, float3 v) {
    b[0] = mix(x, 1.0, 0.5) + inversesqrt(x) + inverseSqrt(x) + roundEven(x);
    b[1] = dFdx(x) + dfdx(x) + dpdx(x) + dFdxFine(x) + dpdxFine(x) + dFdxCoarse(x) + dpdxCoarse(x);
    b[2] = dFdy(x) + dfdy(x) + dpdy(x) + dFdyFine(x) + dpdyFine(x) + dFdyCoarse(x) + dpdyCoarse(x);
    b[3] = floatBitsToInt(x) + floatBitsToUint(x) + intBitsToFloat(i) + uintBitsToFloat(u);
    b[4] = bitCount(u) + countOneBits(u) + popcount(u) + bitfieldReverse(u) + reverseBits(u) + reverse_bits(u);
    b[5] = findMSB(u) + firstLeadingBit(u) + findLSB(u) + firstTrailingBit(u);
    b[6] = vec3(1.0, x, 2.0).y + f32(u) + mat2(1.0, 2.0, 3.0, 4.0)[0][1];
}
void threads(float x, uint u, bool c) {
    barrier();
    workgroupBarrier();
    storageBarrier();
    memoryBarrier();
    memoryBarrierShared();
    memoryBarrierBuffer();
    memoryBarrierImage();
    atomicAdd(shared, u);
    atomicMin(shared, u);
    atomicMax(shared, u);
    atomicAnd(shared, u);
    atomicOr(shared, u);
    atomicXor(shared, u);
    b[7] = subgroupAdd(x) + subgroupMul(x) + subgroupMin(x) + subgroupMax(x) + subgroupExclusiveAdd(x) + subgroupExclusiveMul(x);
    b[8] = subgroupAll(c) || subgroupAny(c) || subgroupElect() ? subgroupBroadcast(x, 0) : subgroupBroadcastFirst(x);
    b[9] = subgroupBallot(c).x;
}
void rays() {
    uint3 place = gl_LaunchIDEXT + gl_LaunchSizeEXT;
    float3 ray = gl_WorldRayOriginEXT + gl_WorldRayDirectionEXT + gl_ObjectRayOriginEXT + gl_ObjectRayDirectionEXT;
    float distance = gl_RayTminEXT + gl_HitTEXT + gl_InstanceCustomIndexEXT;
}
void helpers() { bool isHelper = gl_HelperInvocation; }
