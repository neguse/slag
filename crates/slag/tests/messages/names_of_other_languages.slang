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
struct MoreTypes { i32vec2 a; u32vec3 b; f32vec4 c; f32mat3x2 d; samplerShadow e; }
void bits(half h, int16_t i, uint16_t u, double d, int64_t l, uint64_t m) {
    b[10] = float16BitsToInt16(h) + float16BitsToUint16(h) + int16BitsToFloat16(i) + uint16BitsToFloat16(u);
    b[11] = float(doubleBitsToInt64(d) + int64_t(doubleBitsToUint64(d))) + float(int64BitsToDouble(l) + uint64BitsToDouble(m));
}
void pixels(bool c, uint status) {
    beginInvocationInterlockARB();
    b[12] = subgroupQuadAny(c) || subgroupQuadAll(c) || helperInvocationEXT() || sparseTexelsResidentARB(status) ? 1 : 0;
    endInvocationInterlockARB();
}
void oldRays() {
    uint3 place = gl_LaunchIDNV + gl_LaunchSizeNV;
    float3 ray = gl_WorldRayOriginNV + gl_WorldRayDirectionNV + gl_ObjectRayOriginNV + gl_ObjectRayDirectionNV;
    float distance = gl_RayTminNV + gl_HitTNV + gl_RayTmaxNV + gl_RayTmaxEXT + gl_InstanceCustomIndexNV;
}
void hits() {
    uint n = gl_HitKindEXT + gl_HitKindNV + gl_GeometryIndexEXT + gl_IncomingRayFlagsEXT + gl_IncomingRayFlagsNV;
    float4x3 m = gl_ObjectToWorldEXT + gl_ObjectToWorldNV + gl_WorldToObjectEXT + gl_WorldToObjectNV;
}
void orders() {
    MemoryScope scopes[] = { gl_ScopeDevice, gl_ScopeWorkgroup, gl_ScopeSubgroup, gl_ScopeInvocation, gl_ScopeQueueFamily };
    MemoryOrder orders[] = { gl_SemanticsRelaxed, gl_SemanticsAcquire, gl_SemanticsRelease, gl_SemanticsAcquireRelease };
    linalg.CoopMatMatrixUse uses[] = { gl_MatrixUseA, gl_MatrixUseB, gl_MatrixUseAccumulator };
    linalg.CoopMatMatrixLayout layouts[] = { gl_CooperativeMatrixLayoutRowMajor, gl_CooperativeMatrixLayoutColumnMajor };
}
void vertices() { SetMeshOutputsEXT(3, 1); }
