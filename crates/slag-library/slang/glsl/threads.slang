// Operations over the threads of a subgroup, which is what GLSL calls a wave.

#define NUMBER __BuiltinArithmeticType
#define LOGICAL __BuiltinLogicalType
#define ANY __BuiltinType
#define COMMA ,

#define MOST cuda_glsl_hlsl_metal_spirv_wgsl

// Everything that is declared with `NEEDS` needs what it stands for at that place of the file.
#define NEEDS

#define THREADS(NAME, OP, BOUND) \
    NEEDS [__op(OP)] T NAME<T : BOUND>(T value); \
    NEEDS [__op(OP)] vector<T, N> NAME<T : BOUND, let N : int>(vector<T, N> value);
#define THREADS_WITH(NAME, OP, BOUND, REST) \
    NEEDS [__op(OP)] T NAME<T : BOUND>(T value, REST); \
    NEEDS [__op(OP)] vector<T, N> NAME<T : BOUND, let N : int>(vector<T, N> value, REST);

// Numbers of threads.

[require(glsl_spirv, subgroup_workgroup_index)] property uint gl_NumSubgroups { get { return WaveGetNumWaves(); } }
[require(glsl_spirv, subgroup_workgroup_index)] property uint gl_SubgroupID { get { return WaveGetWaveIndex(); } }
property uint gl_SubgroupSize { [require(cpp_cuda_glsl_hlsl_metal_spirv_wgsl, subgroup_basic)] get { return WaveGetLaneCount(); } }
property uint gl_SubgroupInvocationID { [require(cpp_cuda_glsl_hlsl_metal_spirv_wgsl, subgroup_basic)] get { return WaveGetLaneIndex(); } }

#define LANES(NAME, FUNCTION) \
    property uvec4 NAME { [require(MOST, subgroup_ballot)] get { return FUNCTION(); } }

LANES(gl_SubgroupEqMask, WaveGetLaneEqMask)
LANES(gl_SubgroupGeMask, WaveGetLaneGeMask)
LANES(gl_SubgroupGtMask, WaveGetLaneGtMask)
LANES(gl_SubgroupLeMask, WaveGetLaneLeMask)
LANES(gl_SubgroupLtMask, WaveGetLaneLtMask)

#undef NEEDS
#define NEEDS [require(cuda_glsl_hlsl_metal_spirv, subgroup_basic)]

NEEDS [__op("barrier.sync.wave.shared.buffers.images")] void subgroupBarrier();
NEEDS [__op("barrier.wave.shared.buffers.images")] void subgroupMemoryBarrier();
NEEDS [__op("barrier.wave.buffers")] void subgroupMemoryBarrierBuffer();
NEEDS [__op("barrier.wave.images")] void subgroupMemoryBarrierImage();
NEEDS [__op("barrier.wave.shared")] void subgroupMemoryBarrierShared();

[require(MOST, subgroup_basic)] [__op("wave.is_first_lane")] bool subgroupElect();
[require(MOST, subgroup_vote)] [__op("wave.all_true")] bool subgroupAll(bool value);
[require(MOST, subgroup_vote)] [__op("wave.any_true")] bool subgroupAny(bool value);
[require(cuda_glsl_hlsl_spirv, subgroup_vote)] [__op("wave.all_equal")] bool subgroupAllEqual<T : ANY>(T value);
[require(cuda_glsl_hlsl_spirv, subgroup_vote)] [__op("wave.all_equal")] bool subgroupAllEqual<T : ANY, let N : int>(vector<T, N> value);

// These votes are older than subgroups and were part of an extension.
[require(glsl_hlsl_spirv, shaderinvocationgroup)] [__op("wave.any_true")] bool anyInvocation(bool value);
[require(glsl_hlsl_spirv, shaderinvocationgroup)] [__op("wave.all_true")] bool allInvocations(bool value);
[require(glsl_hlsl_spirv, shaderinvocationgroup)] [__op("wave.all_equal")] bool allInvocationsEqual(bool value);

// Sums and the like over all threads, over those up to this one, and over those before it.

#undef NEEDS
#define NEEDS [require(MOST, subgroup_arithmetic)]

THREADS(subgroupAdd, "wave.sum", NUMBER)
THREADS(subgroupMul, "wave.product", NUMBER)
THREADS(subgroupMin, "wave.min", NUMBER)
THREADS(subgroupMax, "wave.max", NUMBER)
THREADS(subgroupExclusiveAdd, "wave.prefix_sum", NUMBER)
THREADS(subgroupExclusiveMul, "wave.prefix_product", NUMBER)

#undef NEEDS
#define NEEDS [require(glsl_metal_spirv_wgsl, subgroup_arithmetic)]

THREADS(subgroupAnd, "wave.and", LOGICAL)
THREADS(subgroupOr, "wave.or", LOGICAL)
THREADS(subgroupXor, "wave.xor", LOGICAL)
THREADS(subgroupInclusiveAdd, "wave.inclusive_sum", NUMBER)
THREADS(subgroupInclusiveMul, "wave.inclusive_product", NUMBER)

#undef NEEDS
#define NEEDS [require(glsl_spirv, subgroup_arithmetic)]

THREADS(subgroupInclusiveMin, "wave.inclusive_min", NUMBER)
THREADS(subgroupInclusiveMax, "wave.inclusive_max", NUMBER)
THREADS(subgroupInclusiveAnd, "wave.inclusive_and", LOGICAL)
THREADS(subgroupInclusiveOr, "wave.inclusive_or", LOGICAL)
THREADS(subgroupInclusiveXor, "wave.inclusive_xor", LOGICAL)

#undef NEEDS
#define NEEDS [require(cuda_glsl_spirv, subgroup_arithmetic)]

THREADS(subgroupExclusiveMin, "wave.prefix_min", NUMBER)
THREADS(subgroupExclusiveMax, "wave.prefix_max", NUMBER)

#undef NEEDS
#define NEEDS [require(glsl_spirv, subgroup_arithmetic)] [require(cuda_hlsl, subgroup_partitioned)]

#define EXCLUSIVE_BITS(NAME, FUNCTION) \
    [ForceInline] NEEDS T NAME<T : LOGICAL>(T value) { return FUNCTION(value); } \
    [ForceInline] NEEDS vector<T, N> NAME<T : LOGICAL, let N : int>(vector<T, N> value) { return FUNCTION(value); }

EXCLUSIVE_BITS(subgroupExclusiveAnd, WavePrefixBitAnd)
EXCLUSIVE_BITS(subgroupExclusiveOr, WavePrefixBitOr)
EXCLUSIVE_BITS(subgroupExclusiveXor, WavePrefixBitXor)

// Values of other threads.

#undef NEEDS
#define NEEDS [require(MOST, subgroup_ballot)]

THREADS_WITH(subgroupBroadcast, "wave.read_lane", ANY, uint id)
THREADS(subgroupBroadcastFirst, "wave.read_first", ANY)

#undef NEEDS
#define NEEDS [require(MOST, subgroup_shuffle)]

THREADS_WITH(subgroupShuffle, "wave.shuffle", ANY, uint index)

// A thread whose partner does not exist gets an undefined value.
#define FROM_PARTNER(NAME, GIVEN, PARTNER) \
    [ForceInline] NEEDS T NAME<T : ANY>(T value, uint GIVEN) { return subgroupShuffle(value, PARTNER); } \
    [ForceInline] NEEDS vector<T, N> NAME<T : ANY, let N : int>(vector<T, N> value, uint GIVEN) { return subgroupShuffle(value, PARTNER); }

#undef NEEDS
#define NEEDS [require(glsl_metal_spirv_wgsl, subgroup_shuffle)]

FROM_PARTNER(subgroupShuffleXor, mask, WaveGetLaneIndex() ^ mask)

#undef NEEDS
#define NEEDS [require(glsl_metal_spirv_wgsl, subgroup_shufflerelative)]

FROM_PARTNER(subgroupShuffleUp, delta, WaveGetLaneIndex() - delta)
FROM_PARTNER(subgroupShuffleDown, delta, WaveGetLaneIndex() + delta)

#undef NEEDS
#define NEEDS [require(glsl_hlsl_metal_spirv, subgroup_quad)]

THREADS_WITH(subgroupQuadBroadcast, "wave.quad_read_lane", ANY, uint id)

#undef NEEDS
#define NEEDS [require(glsl_hlsl_metal_spirv_wgsl, subgroup_quad)]

THREADS(subgroupQuadSwapHorizontal, "wave.quad_read_x", ANY)
THREADS(subgroupQuadSwapVertical, "wave.quad_read_y", ANY)
THREADS(subgroupQuadSwapDiagonal, "wave.quad_read_diagonal", ANY)

#undef NEEDS
#define NEEDS [require(glsl_metal_spirv, subgroup_rotate)]

THREADS_WITH(subgroupRotate, "wave.rotate", ANY, uint delta)

#undef NEEDS
#define NEEDS [require(glsl_spirv, subgroup_rotate)]

THREADS_WITH(subgroupClusteredRotate, "wave.rotate", ANY, uint delta COMMA constexpr uint clusterSize)

// Sets of threads.

[require(MOST, subgroup_ballot)] [__op("wave.ballot")] uvec4 subgroupBallot(bool value);

#undef NEEDS
#define NEEDS [require(cuda_glsl_hlsl_spirv, subgroup_ballot)]

[ForceInline] NEEDS bool subgroupInverseBallot(uvec4 value) { return subgroupBallotBitExtract(value, WaveGetLaneIndex()); }
[ForceInline] NEEDS bool subgroupBallotBitExtract(uvec4 value, uint index) { return (value[index / 32] >> index % 32 & 1) != 0; }

#undef NEEDS
#define NEEDS [require(glsl_spirv, subgroup_ballot)]

// The bits that stand for no thread do not count.
[ForceInline] uvec4 __present(uvec4 value) { return value & (WaveGetLaneLtMask() | WaveGetLaneGeMask()); }
[ForceInline] uint __count(uvec4 value)
{
    uvec4 each = countbits(value);
    return each.x + each.y + each.z + each.w;
}

[ForceInline] NEEDS uint subgroupBallotBitCount(uvec4 value) { return __count(__present(value)); }
[ForceInline] NEEDS uint subgroupBallotInclusiveBitCount(uvec4 value) { return __count(value & WaveGetLaneLeMask()); }
[ForceInline] NEEDS uint subgroupBallotExclusiveBitCount(uvec4 value) { return __count(value & WaveGetLaneLtMask()); }
[ForceInline] NEEDS uint subgroupBallotFindLSB(uvec4 value)
{
    uvec4 set = __present(value);
    for (uint i = 0; i < 4; i++)
    {
        if (set[i] != 0)
            return i * 32 + firstbitlow(set[i]);
    }
    return 0xFFFFFFFF;
}
[ForceInline] NEEDS uint subgroupBallotFindMSB(uvec4 value)
{
    uvec4 set = __present(value);
    for (int i = 3; i >= 0; i--)
    {
        if (set[i] != 0)
            return i * 32 + firstbithigh(set[i]);
    }
    return 0xFFFFFFFF;
}

// Sums over neighbours. The size of a cluster is a constant and a power of two.

#undef NEEDS
#define NEEDS [require(glsl_spirv, subgroup_clustered)]

THREADS_WITH(subgroupClusteredAdd, "wave.sum", NUMBER, constexpr uint clusterSize)
THREADS_WITH(subgroupClusteredMul, "wave.product", NUMBER, constexpr uint clusterSize)
THREADS_WITH(subgroupClusteredMin, "wave.min", NUMBER, constexpr uint clusterSize)
THREADS_WITH(subgroupClusteredMax, "wave.max", NUMBER, constexpr uint clusterSize)
THREADS_WITH(subgroupClusteredAnd, "wave.and", LOGICAL, constexpr uint clusterSize)
THREADS_WITH(subgroupClusteredOr, "wave.or", LOGICAL, constexpr uint clusterSize)
THREADS_WITH(subgroupClusteredXor, "wave.xor", LOGICAL, constexpr uint clusterSize)

// Sums over the threads of a set.

#define IN_SET(NAME, OP, BOUND) THREADS_WITH(NAME, OP, BOUND, uvec4 ballot)
#define INCLUSIVE_IN_SET(NAME, FUNCTION, BOUND) \
    [ForceInline] NEEDS T NAME<T : BOUND>(T value, uvec4 ballot) { return FUNCTION(value, ballot); } \
    [ForceInline] NEEDS vector<T, N> NAME<T : BOUND, let N : int>(vector<T, N> value, uvec4 ballot) { return FUNCTION(value, ballot); }

#undef NEEDS
#define NEEDS [require(cuda_glsl_spirv, subgroup_partitioned)]

IN_SET(subgroupPartitionedAddNV, "wave.sum", NUMBER)
IN_SET(subgroupPartitionedMulNV, "wave.product", NUMBER)
IN_SET(subgroupPartitionedMinNV, "wave.min", NUMBER)
IN_SET(subgroupPartitionedMaxNV, "wave.max", NUMBER)
IN_SET(subgroupPartitionedAndNV, "wave.and", LOGICAL)
IN_SET(subgroupPartitionedOrNV, "wave.or", LOGICAL)
IN_SET(subgroupPartitionedXorNV, "wave.xor", LOGICAL)

#undef NEEDS
#define NEEDS [require(cuda_glsl_hlsl_spirv, subgroup_partitioned)]

INCLUSIVE_IN_SET(subgroupPartitionedInclusiveAddNV, WaveMultiPrefixInclusiveSum, NUMBER)
INCLUSIVE_IN_SET(subgroupPartitionedInclusiveMulNV, WaveMultiPrefixInclusiveProduct, NUMBER)
INCLUSIVE_IN_SET(subgroupPartitionedInclusiveAndNV, WaveMultiPrefixInclusiveBitAnd, LOGICAL)
INCLUSIVE_IN_SET(subgroupPartitionedInclusiveOrNV, WaveMultiPrefixInclusiveBitOr, LOGICAL)
INCLUSIVE_IN_SET(subgroupPartitionedInclusiveXorNV, WaveMultiPrefixInclusiveBitXor, LOGICAL)
IN_SET(subgroupPartitionedExclusiveAddNV, "wave.prefix_sum", NUMBER)
IN_SET(subgroupPartitionedExclusiveMulNV, "wave.prefix_product", NUMBER)
IN_SET(subgroupPartitionedExclusiveAndNV, "wave.prefix_and", LOGICAL)
IN_SET(subgroupPartitionedExclusiveOrNV, "wave.prefix_or", LOGICAL)
IN_SET(subgroupPartitionedExclusiveXorNV, "wave.prefix_xor", LOGICAL)
NEEDS [__op("wave.match")] uvec4 subgroupPartitionNV<T : ANY>(T value);

#undef NEEDS
#define NEEDS [require(glsl_spirv, subgroup_partitioned)]

IN_SET(subgroupPartitionedInclusiveMinNV, "wave.inclusive_min", NUMBER)
IN_SET(subgroupPartitionedInclusiveMaxNV, "wave.inclusive_max", NUMBER)
IN_SET(subgroupPartitionedExclusiveMinNV, "wave.prefix_min", NUMBER)
IN_SET(subgroupPartitionedExclusiveMaxNV, "wave.prefix_max", NUMBER)
