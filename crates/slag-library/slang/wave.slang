// Operations over the threads of a wave or of a square of four pixels.

#define NUMBER __BuiltinArithmeticType
#define LOGICAL __BuiltinLogicalType
#define ANY __BuiltinType
#define COMMA ,

#define MOST cuda_glsl_hlsl_metal_spirv_wgsl

// Everything that is declared with `NEEDS` needs what it stands for at that place of the file.
#define NEEDS

// A matrix goes through the instruction row by row, because no target takes it as a whole.
#define OVER_THREADS_SCALAR(NAME, OP, BOUND) \
    NEEDS [__op(OP)] T NAME<T : BOUND>(T expr); \
    NEEDS [__op(OP)] vector<T, N> NAME<T : BOUND, let N : int>(vector<T, N> expr);
#define OVER_THREADS_MATRIX(NAME, BOUND) \
    NEEDS matrix<T, N, M> NAME<T : BOUND, let N : int, let M : int>(matrix<T, N, M> expr) \
    { \
        matrix<T, N, M> result; \
        for (int i = 0; i < N; i++) \
            result[i] = NAME(expr[i]); \
        return result; \
    }
#define OVER_THREADS(NAME, OP, BOUND) \
    OVER_THREADS_SCALAR(NAME, OP, BOUND) \
    OVER_THREADS_MATRIX(NAME, BOUND)
#define FROM_THREAD_SCALAR(NAME, OP, INDEX) \
    NEEDS [__op(OP)] T NAME<T : ANY>(T value, INDEX lane); \
    NEEDS [__op(OP)] vector<T, N> NAME<T : ANY, let N : int>(vector<T, N> value, INDEX lane);
#define FROM_THREAD_MATRIX(NAME, INDEX) \
    NEEDS matrix<T, N, M> NAME<T : ANY, let N : int, let M : int>(matrix<T, N, M> value, INDEX lane) \
    { \
        matrix<T, N, M> result; \
        for (int i = 0; i < N; i++) \
            result[i] = NAME(value[i], lane); \
        return result; \
    }
#define FROM_THREAD(NAME, OP, INDEX) \
    FROM_THREAD_SCALAR(NAME, OP, INDEX) \
    FROM_THREAD_MATRIX(NAME, INDEX)

#undef NEEDS
#define NEEDS [require(MOST, subgroup_arithmetic)]

OVER_THREADS(WaveActiveSum, "wave.sum", NUMBER)
OVER_THREADS(WaveActiveProduct, "wave.product", NUMBER)
OVER_THREADS(WaveActiveMin, "wave.min", NUMBER)
OVER_THREADS(WaveActiveMax, "wave.max", NUMBER)
OVER_THREADS(WaveActiveBitAnd, "wave.and", LOGICAL)
OVER_THREADS(WaveActiveBitOr, "wave.or", LOGICAL)
OVER_THREADS(WaveActiveBitXor, "wave.xor", LOGICAL)
OVER_THREADS(WavePrefixSum, "wave.prefix_sum", NUMBER)
OVER_THREADS_SCALAR(WavePrefixProduct, "wave.prefix_product", NUMBER)

#undef NEEDS
#define NEEDS [require(cuda_glsl_hlsl_spirv_wgsl, subgroup_arithmetic)]

OVER_THREADS_MATRIX(WavePrefixProduct, NUMBER)

#undef NEEDS
#define NEEDS [require(cuda_glsl_spirv, subgroup_arithmetic)]

OVER_THREADS(WavePrefixMin, "wave.prefix_min", NUMBER)
OVER_THREADS(WavePrefixMax, "wave.prefix_max", NUMBER)

#undef NEEDS
#define NEEDS [require(glsl_spirv, subgroup_arithmetic)] [require(cuda_hlsl, subgroup_partitioned)]

// HLSL has these only for sets of threads.
#define PREFIX_BITS_OF(TYPE, GENERICS, NAME, OP, IN_SET) \
    [__op(OP)] TYPE __##NAME GENERICS(TYPE expr); \
    NEEDS TYPE NAME GENERICS(TYPE expr) \
    { \
        __target_switch \
        { \
        case hlsl: \
            return IN_SET(expr, WaveActiveBallot(true)); \
        default: \
            return __##NAME(expr); \
        } \
    }
#define PREFIX_BITS(NAME, OP, IN_SET) \
    PREFIX_BITS_OF(T, <T : LOGICAL>, NAME, OP, IN_SET) \
    PREFIX_BITS_OF(vector<T COMMA N>, <T : LOGICAL COMMA let N : int>, NAME, OP, IN_SET) \
    OVER_THREADS_MATRIX(NAME, LOGICAL)

PREFIX_BITS(WavePrefixBitAnd, "wave.prefix_and", WaveMultiPrefixBitAnd)
PREFIX_BITS(WavePrefixBitOr, "wave.prefix_or", WaveMultiPrefixBitOr)
PREFIX_BITS(WavePrefixBitXor, "wave.prefix_xor", WaveMultiPrefixBitXor)

#undef NEEDS
#define NEEDS [require(MOST, subgroup_ballot)]

OVER_THREADS(WaveReadLaneFirst, "wave.read_first", ANY)
FROM_THREAD(WaveBroadcastLaneAt, "wave.read_lane", constexpr int)

#undef NEEDS
#define NEEDS [require(MOST, subgroup_shuffle)]

FROM_THREAD(WaveReadLaneAt, "wave.read_lane", int)
FROM_THREAD_SCALAR(WaveShuffle, "wave.shuffle", int)

#undef NEEDS
#define NEEDS [require(cuda_hlsl, subgroup_shuffle)]

FROM_THREAD_MATRIX(WaveShuffle, int)

#undef NEEDS
#define NEEDS [require(MOST, subgroup_quad)]

OVER_THREADS_SCALAR(QuadReadAcrossX, "wave.quad_read_x", ANY)
OVER_THREADS_SCALAR(QuadReadAcrossY, "wave.quad_read_y", ANY)
OVER_THREADS_SCALAR(QuadReadAcrossDiagonal, "wave.quad_read_diagonal", ANY)

#undef NEEDS
#define NEEDS [require(cuda_glsl_hlsl_metal_spirv, subgroup_quad)]

FROM_THREAD_SCALAR(QuadReadLaneAt, "wave.quad_read_lane", uint)

#undef NEEDS
#define NEEDS

OVER_THREADS_MATRIX(QuadReadAcrossX, ANY)
OVER_THREADS_MATRIX(QuadReadAcrossY, ANY)
OVER_THREADS_MATRIX(QuadReadAcrossDiagonal, ANY)
// Most targets want to know the number of the thread, so the call has to stay where it is known.
#undef NEEDS
#define NEEDS [ForceInline]

FROM_THREAD_MATRIX(QuadReadLaneAt, uint)

#undef NEEDS
#define NEEDS

[require(cuda_glsl_hlsl_spirv, subgroup_vote)] [__op("wave.all_equal")] bool WaveActiveAllEqual<T : ANY>(T value);
[require(cuda_glsl_hlsl_spirv, subgroup_vote)] [__op("wave.all_equal")] bool WaveActiveAllEqual<T : ANY, let N : int>(vector<T, N> value);
[require(cuda_hlsl, subgroup_vote)]
bool WaveActiveAllEqual<T : ANY, let N : int, let M : int>(matrix<T, N, M> value)
{
    bool result = true;
    for (int i = 0; i < N; i++)
        result = WaveActiveAllEqual(value[i]) && result;
    return result;
}
[require(cuda_glsl_hlsl_spirv, subgroup_partitioned)] [__op("wave.match")] uint4 WaveMatch<T : ANY>(T value);
[require(cuda_glsl_hlsl_spirv, subgroup_partitioned)] [__op("wave.match")] uint4 WaveMatch<T : ANY, let N : int>(vector<T, N> value);
[require(cuda_glsl_hlsl_spirv, subgroup_partitioned)]
uint4 WaveMatch<T : ANY, let N : int, let M : int>(matrix<T, N, M> value)
{
    uint4 result = uint4(0xFFFFFFFF);
    for (int i = 0; i < N; i++)
        result &= WaveMatch(value[i]);
    return result;
}

[require(MOST, subgroup_vote)] [__op("wave.all_true")] bool WaveActiveAllTrue(bool condition);
[require(MOST, subgroup_vote)] [__op("wave.any_true")] bool WaveActiveAnyTrue(bool condition);
[require(MOST, subgroup_ballot)] [__op("wave.ballot")] uint4 WaveActiveBallot(bool condition);
[require(cuda_glsl_hlsl_metal_spirv, subgroup_basic_ballot)] [__op("wave.count_true")] uint WaveActiveCountBits(bool value);
[require(cuda_glsl_hlsl_metal_spirv, subgroup_ballot)] [__op("wave.prefix_count_true")] uint WavePrefixCountBits(bool value);
[require(MOST, subgroup_basic)] [__op("wave.is_first_lane")] bool WaveIsFirstLane();
[require(MOST, subgroup_basic)] [__op("wave.lane_count")] uint WaveGetLaneCount();
[require(MOST, subgroup_basic)] [__op("wave.lane_index")] uint WaveGetLaneIndex();
[require(cuda_glsl_hlsl_metal_spirv, quad_control)] [__op("wave.quad_any")] bool QuadAny(bool expr);
[require(cuda_glsl_hlsl_metal_spirv, quad_control)] [__op("wave.quad_all")] bool QuadAll(bool expr);
[__op("system_value.wave_count")] uint __waveCount();
[__op("system_value.SV_WaveIndex")] uint __waveIndex();
[__op("system_value.SV_GroupIndex")] uint __threadIndex();
// Where the language does not say more, the threads of a wave follow each other in the group, and only the last wave can have fewer.
[require(MOST, subgroup_workgroup_index)] uint WaveGetNumWaves()
{
    __target_switch
    {
    case hlsl:
    case metal:
        __stage_switch
        {
        case compute:
        case mesh:
        case amplification:
            int3 size = WorkgroupSize();
            uint most = WaveGetLaneCount();
            return (uint(size.x * size.y * size.z) + most - 1) / most;
        default:
            static_assert(false, "WaveGetNumWaves needs a stage that runs in groups");
            return 0;
        }
    default: return __waveCount();
    }
}
[require(MOST, subgroup_workgroup_index)] uint WaveGetWaveIndex()
{
    __target_switch
    {
    case hlsl: return __threadIndex() / WaveGetLaneCount();
    default: return __waveIndex();
    }
}
[require(glsl_hlsl_metal_spirv, helper_lane)] [__op("is_helper")] bool IsHelperLane();

[require(MOST, subgroup_ballot)] uint4 WaveGetActiveMulti() { return WaveActiveBallot(true); }
[require(MOST, subgroup_ballot)] uint4 WaveGetConvergedMulti() { return WaveActiveBallot(true); }

// The threads whose number compares with that of this one, as a set of bits.
[require(MOST, subgroup_ballot)] uint4 WaveGetLaneEqMask()
{
    uint lane = WaveGetLaneIndex();
    uint4 mask = uint4(0);
    mask[lane / 32] = 1u << lane % 32;
    return mask;
}
[require(MOST, subgroup_ballot)] uint4 WaveGetLaneLtMask()
{
    uint lane = WaveGetLaneIndex();
    uint4 mask;
    for (uint i = 0; i < 4; i++)
        mask[i] = __firstBits(lane, i);
    return mask;
}
[require(MOST, subgroup_ballot)] uint4 WaveGetLaneLeMask() { return WaveGetLaneLtMask() | WaveGetLaneEqMask(); }
[require(MOST, subgroup_ballot)] uint4 WaveGetLaneGeMask()
{
    uint size = WaveGetLaneCount();
    uint4 all;
    for (uint i = 0; i < 4; i++)
        all[i] = __firstBits(size, i);
    return all & ~WaveGetLaneLtMask();
}
[require(MOST, subgroup_ballot)] uint4 WaveGetLaneGtMask() { return WaveGetLaneGeMask() & ~WaveGetLaneEqMask(); }

// Word `word` of a set that holds the numbers below `count`.
uint __firstBits(uint count, uint word)
{
    uint first = word * 32;
    if (count >= first + 32)
        return 0xFFFFFFFF;
    return count <= first ? 0 : (1u << count - first) - 1;
}
