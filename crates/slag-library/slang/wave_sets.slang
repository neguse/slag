// Operations over some of the threads of a wave: those of a set, or clusters of neighbours.

#define NUMBER __BuiltinArithmeticType
#define LOGICAL __BuiltinLogicalType
#define ANY __BuiltinType
#define COMMA ,

// Everything that is declared with `NEEDS` needs what it stands for at that place of the file.
#define NEEDS

// Declares a function for a number, a vector, and a matrix, which goes through the instruction row by row.
#define VECTORS(NAME, OP, BOUND, REST) \
    NEEDS [__op(OP)] T NAME<T : BOUND>(T value, REST); \
    NEEDS [__op(OP)] vector<T, N> NAME<T : BOUND, let N : int>(vector<T, N> value, REST);
#define MATRIX(NAME, BOUND, REST, GIVEN) \
    NEEDS matrix<T, N, M> NAME<T : BOUND, let N : int, let M : int>(matrix<T, N, M> value, REST) \
    { \
        matrix<T, N, M> result; \
        for (int i = 0; i < N; i++) \
            result[i] = NAME(value[i], GIVEN); \
        return result; \
    }
#define IN_SET(NAME, OP, BOUND) \
    VECTORS(NAME, OP, BOUND, uint4 mask) \
    MATRIX(NAME, BOUND, uint4 mask, mask)

#undef NEEDS
#define NEEDS [require(cuda_glsl_spirv, subgroup_partitioned)]

IN_SET(WaveMultiSum, "wave.sum", NUMBER)
IN_SET(WaveMultiProduct, "wave.product", NUMBER)
IN_SET(WaveMultiMin, "wave.min", NUMBER)
IN_SET(WaveMultiMax, "wave.max", NUMBER)
IN_SET(WaveMultiBitAnd, "wave.and", LOGICAL)
IN_SET(WaveMultiBitOr, "wave.or", LOGICAL)
IN_SET(WaveMultiBitXor, "wave.xor", LOGICAL)
VECTORS(WaveMultiPrefixInclusiveMin, "wave.inclusive_min", NUMBER, uint4 mask)
VECTORS(WaveMultiPrefixInclusiveMax, "wave.inclusive_max", NUMBER, uint4 mask)
VECTORS(WaveMultiPrefixExclusiveMin, "wave.prefix_min", NUMBER, uint4 mask)
VECTORS(WaveMultiPrefixExclusiveMax, "wave.prefix_max", NUMBER, uint4 mask)

#undef NEEDS
#define NEEDS [require(glsl_spirv, subgroup_partitioned)]

MATRIX(WaveMultiPrefixInclusiveMin, NUMBER, uint4 mask, mask)
MATRIX(WaveMultiPrefixInclusiveMax, NUMBER, uint4 mask, mask)
MATRIX(WaveMultiPrefixExclusiveMin, NUMBER, uint4 mask, mask)
MATRIX(WaveMultiPrefixExclusiveMax, NUMBER, uint4 mask, mask)

#undef NEEDS
#define NEEDS [require(cuda_glsl_hlsl_spirv, subgroup_partitioned)]

IN_SET(WaveMultiPrefixSum, "wave.prefix_sum", NUMBER)
IN_SET(WaveMultiPrefixProduct, "wave.prefix_product", NUMBER)
IN_SET(WaveMultiPrefixBitAnd, "wave.prefix_and", LOGICAL)
IN_SET(WaveMultiPrefixBitOr, "wave.prefix_or", LOGICAL)
IN_SET(WaveMultiPrefixBitXor, "wave.prefix_xor", LOGICAL)
IN_SET(WaveMultiPrefixExclusiveSum, "wave.prefix_sum", NUMBER)
IN_SET(WaveMultiPrefixExclusiveProduct, "wave.prefix_product", NUMBER)
IN_SET(WaveMultiPrefixExclusiveBitAnd, "wave.prefix_and", LOGICAL)
IN_SET(WaveMultiPrefixExclusiveBitOr, "wave.prefix_or", LOGICAL)
IN_SET(WaveMultiPrefixExclusiveBitXor, "wave.prefix_xor", LOGICAL)

// HLSL has no function that counts the own value, so it is added there.
#define INCLUSIVE_OF(TYPE, GENERICS, NAME, OP, EXCLUSIVE, WITH) \
    [__op(OP)] TYPE __##NAME GENERICS(TYPE value, uint4 mask); \
    NEEDS TYPE NAME GENERICS(TYPE value, uint4 mask) \
    { \
        __target_switch \
        { \
        case hlsl: \
            return EXCLUSIVE(value, mask) WITH value; \
        default: \
            return __##NAME(value, mask); \
        } \
    }
#define INCLUSIVE(NAME, OP, BOUND, EXCLUSIVE, WITH) \
    INCLUSIVE_OF(T, <T : BOUND>, NAME, OP, EXCLUSIVE, WITH) \
    INCLUSIVE_OF(vector<T COMMA N>, <T : BOUND COMMA let N : int>, NAME, OP, EXCLUSIVE, WITH) \
    MATRIX(NAME, BOUND, uint4 mask, mask)

INCLUSIVE(WaveMultiPrefixInclusiveSum, "wave.inclusive_sum", NUMBER, WaveMultiPrefixExclusiveSum, +)
INCLUSIVE(WaveMultiPrefixInclusiveProduct, "wave.inclusive_product", NUMBER, WaveMultiPrefixExclusiveProduct, *)
INCLUSIVE(WaveMultiPrefixInclusiveBitAnd, "wave.inclusive_and", LOGICAL, WaveMultiPrefixExclusiveBitAnd, &)
INCLUSIVE(WaveMultiPrefixInclusiveBitOr, "wave.inclusive_or", LOGICAL, WaveMultiPrefixExclusiveBitOr, |)
INCLUSIVE(WaveMultiPrefixInclusiveBitXor, "wave.inclusive_xor", LOGICAL, WaveMultiPrefixExclusiveBitXor, ^)

[require(cuda_hlsl, subgroup_partitioned)] [__op("wave.prefix_count_true")] uint WaveMultiPrefixCountBits(bool value, uint4 mask);

// The size of a cluster is a constant and a power of two.
#undef NEEDS
#define NEEDS [require(glsl_spirv, subgroup_clustered)]

VECTORS(WaveClusteredSum, "wave.sum", NUMBER, constexpr uint clusterSize)
VECTORS(WaveClusteredProduct, "wave.product", NUMBER, constexpr uint clusterSize)
VECTORS(WaveClusteredMin, "wave.min", NUMBER, constexpr uint clusterSize)
VECTORS(WaveClusteredMax, "wave.max", NUMBER, constexpr uint clusterSize)
VECTORS(WaveClusteredBitAnd, "wave.and", LOGICAL, constexpr uint clusterSize)
VECTORS(WaveClusteredBitOr, "wave.or", LOGICAL, constexpr uint clusterSize)
VECTORS(WaveClusteredBitXor, "wave.xor", LOGICAL, constexpr uint clusterSize)

#undef NEEDS
#define NEEDS [require(cuda_glsl_metal_spirv, subgroup_rotate)]

VECTORS(WaveRotate, "wave.rotate", ANY, uint delta)

#undef NEEDS
#define NEEDS [require(cuda_glsl_spirv, subgroup_rotate)]

VECTORS(WaveClusteredRotate, "wave.rotate", ANY, uint delta COMMA constexpr uint clusterSize)

// A set of threads as one word, for waves of at most 32 threads.
typedef uint WaveMask;

[require(cuda_glsl_hlsl_spirv, subgroup_ballot)] WaveMask WaveGetConvergedMask() { return WaveActiveBallot(true).x; }
[require(cuda_glsl_hlsl_metal_spirv, subgroup_ballot_activemask)] WaveMask WaveGetActiveMask() { return WaveActiveBallot(true).x; }

// Only CUDA lets a program name the threads that take part.
// Everywhere else the active ones do, so the functions below leave the set out unless an operation takes one.
[require(cuda_glsl_hlsl_spirv, subgroup_basic)] bool WaveMaskIsFirstLane(WaveMask mask) { return WaveIsFirstLane(); }
[require(cuda_glsl_hlsl_spirv, subgroup_vote)] bool WaveMaskAllTrue(WaveMask mask, bool condition) { return WaveActiveAllTrue(condition); }
[require(cuda_glsl_hlsl_spirv, subgroup_vote)] bool WaveMaskAnyTrue(WaveMask mask, bool condition) { return WaveActiveAnyTrue(condition); }
[require(cuda_glsl_hlsl_spirv, subgroup_ballot)] WaveMask WaveMaskBallot(WaveMask mask, bool condition) { return WaveActiveBallot(condition).x; }
[require(cuda_glsl_hlsl_spirv, subgroup_basic_ballot)] uint WaveMaskCountBits(WaveMask mask, bool value) { return WaveActiveCountBits(value); }
[require(cuda_glsl_hlsl_spirv, subgroup_ballot)] uint WaveMaskPrefixCountBits(WaveMask mask, bool value) { return WavePrefixCountBits(value); }

#define FOR_NUMBER(RESULT, NAME, BOUND, BODY) \
    NEEDS RESULT(T) NAME<T : BOUND>(WaveMask mask, T value) BODY
#define FOR_VECTOR(RESULT, NAME, BOUND, BODY) \
    NEEDS RESULT(vector<T COMMA N>) NAME<T : BOUND, let N : int>(WaveMask mask, vector<T, N> value) BODY
#define FOR_MATRIX(RESULT, NAME, BOUND, BODY) \
    NEEDS RESULT(matrix<T COMMA N COMMA M>) NAME<T : BOUND, let N : int, let M : int>(WaveMask mask, matrix<T, N, M> value) BODY
#define FOR_ALL(RESULT, NAME, BOUND, BODY) \
    FOR_NUMBER(RESULT, NAME, BOUND, BODY) \
    FOR_VECTOR(RESULT, NAME, BOUND, BODY) \
    FOR_MATRIX(RESULT, NAME, BOUND, BODY)
#define SAME(TYPE) TYPE
#define TRUTH(TYPE) bool
#define SET(TYPE) WaveMask

#define FROM_LANE(NAME, LANE) \
    NEEDS T NAME<T : ANY>(WaveMask mask, T value, LANE lane) { return WaveReadLaneAt(value, lane); } \
    NEEDS vector<T, N> NAME<T : ANY, let N : int>(WaveMask mask, vector<T, N> value, LANE lane) { return WaveReadLaneAt(value, lane); }
#define FROM_LANE_MATRIX(NAME, LANE) \
    NEEDS matrix<T, N, M> NAME<T : ANY, let N : int, let M : int>(WaveMask mask, matrix<T, N, M> value, LANE lane) { return WaveReadLaneAt(value, lane); }

#undef NEEDS
#define NEEDS [require(cuda_glsl_hlsl_spirv, subgroup_ballot)]

FROM_LANE(WaveMaskBroadcastLaneAt, constexpr int)
FOR_NUMBER(SAME, WaveMaskReadLaneFirst, ANY, { return WaveReadLaneFirst(value); })
FOR_VECTOR(SAME, WaveMaskReadLaneFirst, ANY, { return WaveReadLaneFirst(value); })

#undef NEEDS
#define NEEDS [require(cuda_hlsl, subgroup_ballot)]

FROM_LANE_MATRIX(WaveMaskBroadcastLaneAt, constexpr int)

#undef NEEDS
#define NEEDS [require(cuda, subgroup_ballot)]

FOR_MATRIX(SAME, WaveMaskReadLaneFirst, ANY, { return WaveReadLaneFirst(value); })

#undef NEEDS
#define NEEDS [require(cuda_glsl_hlsl_spirv, subgroup_shuffle)]

FROM_LANE(WaveMaskReadLaneAt, int)
FROM_LANE(WaveMaskShuffle, int)

#undef NEEDS
#define NEEDS [require(cuda_hlsl, subgroup_shuffle)]

FROM_LANE_MATRIX(WaveMaskReadLaneAt, int)
FROM_LANE_MATRIX(WaveMaskShuffle, int)

#undef NEEDS
#define NEEDS [require(cuda_glsl_hlsl_spirv, subgroup_vote)]

FOR_NUMBER(TRUTH, WaveMaskAllEqual, ANY, { return WaveActiveAllEqual(value); })
FOR_VECTOR(TRUTH, WaveMaskAllEqual, ANY, { return WaveActiveAllEqual(value); })

#undef NEEDS
#define NEEDS [require(cuda_hlsl, subgroup_vote)]

FOR_MATRIX(TRUTH, WaveMaskAllEqual, ANY, { return WaveActiveAllEqual(value); })

#undef NEEDS
#define NEEDS [require(cuda_glsl_hlsl_spirv, subgroup_partitioned)]

FOR_NUMBER(SET, WaveMaskMatch, ANY, { return WaveMatch(value).x; })
FOR_VECTOR(SET, WaveMaskMatch, ANY, { return WaveMatch(value).x; })

// HLSL can combine a set of threads only for prefixes.
#define COMBINED(WHOLE, IN_SET) \
    { \
        __target_switch \
        { \
        case hlsl: \
            return WHOLE(value); \
        default: \
            return IN_SET(value, uint4(mask, 0, 0, 0)); \
        } \
    }

FOR_ALL(SAME, WaveMaskSum, NUMBER, COMBINED(WaveActiveSum, WaveMultiSum))
FOR_ALL(SAME, WaveMaskProduct, NUMBER, COMBINED(WaveActiveProduct, WaveMultiProduct))
FOR_ALL(SAME, WaveMaskMin, NUMBER, COMBINED(WaveActiveMin, WaveMultiMin))
FOR_ALL(SAME, WaveMaskMax, NUMBER, COMBINED(WaveActiveMax, WaveMultiMax))
FOR_ALL(SAME, WaveMaskBitAnd, LOGICAL, COMBINED(WaveActiveBitAnd, WaveMultiBitAnd))
FOR_ALL(SAME, WaveMaskBitOr, LOGICAL, COMBINED(WaveActiveBitOr, WaveMultiBitOr))
FOR_ALL(SAME, WaveMaskBitXor, LOGICAL, COMBINED(WaveActiveBitXor, WaveMultiBitXor))
FOR_ALL(SAME, WaveMaskPrefixSum, NUMBER, { return WaveMultiPrefixSum(value, uint4(mask, 0, 0, 0)); })
FOR_ALL(SAME, WaveMaskPrefixProduct, NUMBER, { return WaveMultiPrefixProduct(value, uint4(mask, 0, 0, 0)); })

#define PREFIX_BITS(NAME, IN_SET) \
    FOR_NUMBER(SAME, NAME, LOGICAL, { return IN_SET(value, uint4(mask, 0, 0, 0)); }) \
    FOR_VECTOR(SAME, NAME, LOGICAL, { return IN_SET(value, uint4(mask, 0, 0, 0)); })

PREFIX_BITS(WaveMaskPrefixBitAnd, WaveMultiPrefixBitAnd)
PREFIX_BITS(WaveMaskPrefixBitOr, WaveMultiPrefixBitOr)
PREFIX_BITS(WaveMaskPrefixBitXor, WaveMultiPrefixBitXor)
FOR_MATRIX(SAME, WaveMaskPrefixBitOr, LOGICAL, { return WaveMultiPrefixBitOr(value, uint4(mask, 0, 0, 0)); })
FOR_MATRIX(SAME, WaveMaskPrefixBitXor, LOGICAL, { return WaveMultiPrefixBitXor(value, uint4(mask, 0, 0, 0)); })

#undef NEEDS
#define NEEDS [require(cuda_hlsl, subgroup_partitioned)]

FOR_MATRIX(SAME, WaveMaskPrefixBitAnd, LOGICAL, { return WaveMultiPrefixBitAnd(value, uint4(mask, 0, 0, 0)); })

#undef NEEDS
#define NEEDS [require(cuda_glsl_hlsl, subgroup_partitioned)]

FOR_MATRIX(SET, WaveMaskMatch, ANY, { return WaveMatch(value).x; })

#undef NEEDS
#define NEEDS [require(cuda_glsl_spirv, subgroup_partitioned)]

#define PREFIX_LIMIT(NAME, IN_SET) \
    FOR_NUMBER(SAME, NAME, NUMBER, { return IN_SET(value, uint4(mask, 0, 0, 0)); }) \
    FOR_VECTOR(SAME, NAME, NUMBER, { return IN_SET(value, uint4(mask, 0, 0, 0)); }) \
    FOR_MATRIX(SAME, NAME, NUMBER, \
    { \
        matrix<T COMMA N COMMA M> result; \
        for (int i = 0; i < N; i++) \
            result[i] = IN_SET(value[i], uint4(mask, 0, 0, 0)); \
        return result; \
    })

PREFIX_LIMIT(WaveMaskPrefixMin, WaveMultiPrefixExclusiveMin)
PREFIX_LIMIT(WaveMaskPrefixMax, WaveMultiPrefixExclusiveMax)

#undef NEEDS
#define NEEDS [require(cuda_glsl_hlsl_metal_spirv, memorybarrier)]

NEEDS [__op("barrier.sync.wave.shared.buffers.images.device")] void AllMemoryBarrierWithWaveSync();
NEEDS [__op("barrier.sync.wave.shared")] void GroupMemoryBarrierWithWaveSync();
NEEDS void AllMemoryBarrierWithWaveMaskSync(WaveMask mask) { AllMemoryBarrierWithWaveSync(); }
NEEDS void GroupMemoryBarrierWithWaveMaskSync(WaveMask mask) { GroupMemoryBarrierWithWaveSync(); }
