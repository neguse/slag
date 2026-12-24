// Mathematical functions, bits, packing, derivatives and barriers that GLSL has under names of its own.

#define FLOAT __BuiltinFloatingPointType
#define LOGICAL __BuiltinLogicalType
#define VECTOR vector<T, N>

// Everything that is declared with `NEEDS` needs what it stands for at that place of the file.
#define NEEDS

#define UNARY(NAME, OP) \
    NEEDS [__op(OP)] T NAME<T : FLOAT>(T x); \
    NEEDS [__op(OP)] VECTOR NAME<T : FLOAT, let N : int>(VECTOR x);

// Comparisons of vectors, component by component. The operators compare whole vectors.
#define COMPARISON(NAME, OP) \
    [__op(OP)] vector<bool, N> NAME<T, let N : int>(VECTOR x, VECTOR y);

COMPARISON(lessThan, "lt")
COMPARISON(lessThanEqual, "le")
COMPARISON(greaterThan, "gt")
COMPARISON(greaterThanEqual, "ge")
COMPARISON(equal, "eq")
COMPARISON(notEqual, "ne")
[__op("not")] vector<bool, N> not<let N : int>(vector<bool, N> x);

[__op("mul")] matrix<T, N, M> matrixCompMult<T : FLOAT, let N : int, let M : int>(matrix<T, N, M> left, matrix<T, N, M> right);

#undef NEEDS
#define NEEDS [require(cpp_cuda_glsl_hlsl_metal_spirv_llvm, sm_4_0_version)]

UNARY(roundEven, "round")

#undef NEEDS
#define NEEDS [require(cpp_cuda_glsl_hlsl_spirv_llvm, sm_4_0_version)]

UNARY(inversesqrt, "rsqrt")
NEEDS [__op("atan2")] T atan<T : FLOAT>(T y, T x);
NEEDS [__op("atan2")] VECTOR atan<T : FLOAT, let N : int>(VECTOR y, VECTOR x);

// The result has the sign of the second operand, other than that of `fmod`.
#define FLOOR_MOD(TYPE) \
    __target_switch \
    { \
    case spirv: return spirv_asm { result:$$TYPE = OpFMod $x $y }; \
    default: return x - y * floor(x / y); \
    }
[ForceInline] NEEDS T mod<T : FLOAT>(T x, T y) { FLOOR_MOD(T) }
[ForceInline] NEEDS VECTOR mod<T : FLOAT, let N : int>(VECTOR x, T y) { return mod(x, VECTOR(y)); }
[ForceInline] NEEDS VECTOR mod<T : FLOAT, let N : int>(VECTOR x, VECTOR y) { FLOOR_MOD(VECTOR) }
#undef FLOOR_MOD

[ForceInline] NEEDS VECTOR min<T : FLOAT, let N : int>(VECTOR x, T y) { return min(x, VECTOR(y)); }
[ForceInline] NEEDS VECTOR max<T : FLOAT, let N : int>(VECTOR x, T y) { return max(x, VECTOR(y)); }
[ForceInline] NEEDS VECTOR clamp<T : FLOAT, let N : int>(VECTOR x, T minBound, T maxBound) { return clamp(x, VECTOR(minBound), VECTOR(maxBound)); }

NEEDS [__op("lerp")] T mix<T : FLOAT>(T x, T y, T a);
NEEDS [__op("lerp")] VECTOR mix<T : FLOAT, let N : int>(VECTOR x, VECTOR y, VECTOR a);
[ForceInline] NEEDS VECTOR mix<T : FLOAT, let N : int>(VECTOR x, VECTOR y, T a) { return lerp(x, y, VECTOR(a)); }
[__op("select")] T __choose<T, C>(C condition, T yes, T no);
[ForceInline] NEEDS T mix<T>(T x, T y, bool a) { return __choose(a, y, x); }
[ForceInline] NEEDS VECTOR mix<T, let N : int>(VECTOR x, VECTOR y, vector<bool, N> a) { return __choose(a, y, x); }

// The same bits as another type.

#undef NEEDS
#define NEEDS [require(cpp_cuda_glsl_hlsl_spirv_llvm, shader5_sm_4_0)]
#define SAME_BITS(NAME, TO, FROM) \
    NEEDS [__op("bitcast")] TO NAME(FROM x); \
    NEEDS [__op("bitcast")] vector<TO, N> NAME<let N : int>(vector<FROM, N> x);

SAME_BITS(floatBitsToInt, int, float)
SAME_BITS(floatBitsToUint, uint, float)
SAME_BITS(intBitsToFloat, float, int)
SAME_BITS(uintBitsToFloat, float, uint)

[require(cpp_cuda_glsl_hlsl_spirv_llvm, shader5_sm_5_0)] [__op("bitcast")] double packDouble2x32(uvec2 v);
[require(cpp_cuda_glsl_hlsl_spirv_llvm, shader5_sm_5_0)] [__op("bitcast")] uvec2 unpackDouble2x32(double v);

#undef NEEDS
#define NEEDS [require(cpp_cuda_glsl_hlsl_spirv_llvm, pack_vector)]
#define PIECES(NAME, WHOLE, PARTS) \
    NEEDS [__op("bitcast")] PARTS NAME(WHOLE u);

PIECES(unpack8, uint32_t, u8vec4)
PIECES(unpack8, int32_t, i8vec4)
PIECES(unpack8, uint16_t, u8vec2)
PIECES(unpack8, int16_t, i8vec2)
PIECES(unpack16, uint32_t, u16vec2)
PIECES(unpack16, int32_t, i16vec2)
PIECES(pack32, u16vec2, uint32_t)
PIECES(pack32, i16vec2, int32_t)
PIECES(pack32, u8vec4, uint32_t)
PIECES(pack32, i8vec4, int32_t)

#undef NEEDS
#define NEEDS [require(cpp_cuda_glsl_hlsl_metal_spirv_wgsl_llvm, pack_vector)]

NEEDS [__op("unpack.unorm2x16")] vec2 unpackUnorm2x16(uint p);
NEEDS [__op("unpack.snorm2x16")] vec2 unpackSnorm2x16(uint p);
NEEDS [__op("unpack.unorm4x8")] vec4 unpackUnorm4x8(uint p);
NEEDS [__op("unpack.snorm4x8")] vec4 unpackSnorm4x8(uint p);
NEEDS [__op("unpack.half2x16")] vec2 unpackHalf2x16(uint p);
[require(cpp_cuda_glsl_hlsl_spirv_llvm, shader5_sm_4_0)] [__op("f16tof32")] float half2float(uint h);

// Geometry and matrices.

#undef NEEDS
#define NEEDS [require(cpp_cuda_glsl_hlsl_spirv_llvm, GLSL_400)]

[ForceInline] NEEDS T faceforward<T : FLOAT>(T n, T i, T ng) { return ng * i < __cast<T>(0) ? n : -n; }

NEEDS [OverloadRank(15)]
[ForceInline] matrix<T, R, C> outerProduct<T : FLOAT, let C : int, let R : int>(vector<T, C> c, vector<T, R> r)
{
    matrix<T, R, C> result;
    for (int j = 0; j < R; j++)
        result[j] = c * r[j];
    return result;
}

[require(glsl, GLSL_400)] [require(spirv)] [__op("inverse")] matrix<T, N, N> inverse<T : FLOAT, let N : int>(matrix<T, N, N> m);

// Integers.

// The sum is smaller than its parts exactly when it did not fit.
#define WITH_CARRY(TYPE, GENERICS) \
    [ForceInline] NEEDS TYPE uaddCarry GENERICS(TYPE x, TYPE y, out TYPE carry) \
    { \
        TYPE sum = x + y; \
        carry = __cast<TYPE>(sum < x); \
        return sum; \
    } \
    [ForceInline] NEEDS TYPE usubBorrow GENERICS(TYPE x, TYPE y, out TYPE borrow) \
    { \
        borrow = __cast<TYPE>(x < y); \
        return x - y; \
    }
#define COMMA ,

WITH_CARRY(uint, )
WITH_CARRY(vector<uint COMMA N>, <let N : int>)

[__op("mul_wide")] T __wideProduct<T>(T x, T y, out T high);
#define WIDE_PRODUCT(NAME, TYPE, GENERICS) \
    [ForceInline] NEEDS void NAME GENERICS(TYPE x, TYPE y, out TYPE msb, out TYPE lsb) { lsb = __wideProduct(x, y, msb); }

WIDE_PRODUCT(umulExtended, uint, )
WIDE_PRODUCT(umulExtended, vector<uint COMMA N>, <let N : int>)
WIDE_PRODUCT(imulExtended, int, )
WIDE_PRODUCT(imulExtended, vector<int COMMA N>, <let N : int>)

#define OF_BITS(NAME, OP, T) \
    NEEDS [__op(OP)] T NAME(T value); \
    NEEDS [__op(OP)] vector<T, N> NAME<let N : int>(vector<T, N> value);

OF_BITS(bitfieldReverse, "reversebits", int)
OF_BITS(bitfieldReverse, "reversebits", uint)

#undef NEEDS
#define NEEDS [require(cpp_cuda_glsl_hlsl_spirv_llvm, shader5_sm_5_0)]

OF_BITS(bitCount, "countbits", int)
OF_BITS(bitCount, "countbits", uint)
OF_BITS(findLSB, "firstbitlow", int)
OF_BITS(findLSB, "firstbitlow", uint)
OF_BITS(findMSB, "firstbithigh", int)
OF_BITS(findMSB, "firstbithigh", uint)

// Differences between neighbouring pixels.

#define DERIVATIVE(NAME, OP) \
    NEEDS [__op(OP)] float NAME(float p); \
    NEEDS [__op(OP)] vector<float, N> NAME<let N : int>(vector<float, N> p);

#undef NEEDS
#define NEEDS [require(glsl_hlsl_spirv, fragmentprocessing)]

DERIVATIVE(dFdx, "ddx")
DERIVATIVE(dFdy, "ddy")

#undef NEEDS
#define NEEDS [require(glsl_hlsl_spirv, fragmentprocessing_derivativecontrol)]

DERIVATIVE(dFdxFine, "ddx.fine")
DERIVATIVE(dFdyFine, "ddy.fine")
DERIVATIVE(dFdxCoarse, "ddx.coarse")
DERIVATIVE(dFdyCoarse, "ddy.coarse")
DERIVATIVE(fwidthFine, "fwidth.fine")
DERIVATIVE(fwidthCoarse, "fwidth.coarse")

// The inputs of a fragment shader, computed for another place than the pixel.

#undef NEEDS
#define NEEDS [require(glsl_spirv, fragmentprocessing)] [__GLSLRequireShaderInputParameter(0)]

NEEDS [__op("attribute.centroid")] float interpolateAtCentroid(__constref float interpolant);
NEEDS [__op("attribute.centroid")] vector<float, N> interpolateAtCentroid<let N : int>(__constref vector<float, N> interpolant);
NEEDS [__op("attribute.sample")] float interpolateAtSample(__constref float interpolant, int sample);
NEEDS [__op("attribute.sample")] vector<float, N> interpolateAtSample<let N : int>(__constref vector<float, N> interpolant, int sample);
NEEDS [__op("attribute.snapped")] float interpolateAtOffset(__constref float interpolant, vec2 offset);
NEEDS [__op("attribute.snapped")] vector<float, N> interpolateAtOffset<let N : int>(__constref vector<float, N> interpolant, vec2 offset);

// No target computes noise.

#define NOISE(NAME, TYPE) \
    [ForceInline] [deprecated("Always returns 0")] TYPE NAME(float x) { return TYPE(0.0); } \
    [ForceInline] [deprecated("Always returns 0")] TYPE NAME<let N : int>(vector<float, N> x) { return TYPE(0.0); }

NOISE(noise1, float)
NOISE(noise2, vec2)
NOISE(noise3, vec3)
NOISE(noise4, vec4)

// Threads.

[require(glsl_hlsl_spirv, memorybarrier)] [__op("barrier.sync.shared")] void barrier();

#undef NEEDS
#define NEEDS [require(glsl_hlsl_spirv, shadermemorycontrol)]

NEEDS [__op("barrier.shared.buffers.images.device")] void memoryBarrier();
NEEDS [__op("barrier.buffers.device")] void memoryBarrierBuffer();
NEEDS [__op("barrier.images.device")] void memoryBarrierImage();

#undef NEEDS
#define NEEDS [require(glsl_hlsl_spirv, shadermemorycontrol_compute)]

NEEDS [__op("barrier.buffers.device")] void memoryBarrierAtomicCounter();
NEEDS [__op("barrier.shared")] void memoryBarrierShared();
NEEDS [__op("barrier.shared.buffers.images")] void groupMemoryBarrier();

[require(cpp_cuda_glsl_hlsl_spirv, nonuniformqualifier)] [__op("nonuniform")] T nonuniformEXT<T : __BuiltinArithmeticType>(T index);
[ForceInline] void debugPrintfEXT<each T>(NativeString format, expand each T args) { printf(format, args); }
