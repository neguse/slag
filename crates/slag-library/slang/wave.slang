// Operations over the threads of a wave or of a square of four pixels.

#define NUMBER __BuiltinArithmeticType
#define LOGICAL __BuiltinLogicalType
#define ANY __BuiltinType

// A matrix goes through the instruction row by row, because no target takes it as a whole.
#define OVER_THREADS(NAME, OP, BOUND) \
    [__op(OP)] T NAME<T : BOUND>(T expr); \
    [__op(OP)] vector<T, N> NAME<T : BOUND, let N : int>(vector<T, N> expr); \
    matrix<T, N, M> NAME<T : BOUND, let N : int, let M : int>(matrix<T, N, M> expr) \
    { \
        matrix<T, N, M> result; \
        for (int i = 0; i < N; i++) \
            result[i] = NAME(expr[i]); \
        return result; \
    }
#define FROM_THREAD(NAME, OP, INDEX) \
    [__op(OP)] T NAME<T : ANY>(T value, INDEX lane); \
    [__op(OP)] vector<T, N> NAME<T : ANY, let N : int>(vector<T, N> value, INDEX lane); \
    matrix<T, N, M> NAME<T : ANY, let N : int, let M : int>(matrix<T, N, M> value, INDEX lane) \
    { \
        matrix<T, N, M> result; \
        for (int i = 0; i < N; i++) \
            result[i] = NAME(value[i], lane); \
        return result; \
    }

OVER_THREADS(WaveActiveSum, "wave.sum", NUMBER)
OVER_THREADS(WaveActiveProduct, "wave.product", NUMBER)
OVER_THREADS(WaveActiveMin, "wave.min", NUMBER)
OVER_THREADS(WaveActiveMax, "wave.max", NUMBER)
OVER_THREADS(WaveActiveBitAnd, "wave.and", LOGICAL)
OVER_THREADS(WaveActiveBitOr, "wave.or", LOGICAL)
OVER_THREADS(WaveActiveBitXor, "wave.xor", LOGICAL)
OVER_THREADS(WavePrefixSum, "wave.prefix_sum", NUMBER)
OVER_THREADS(WavePrefixProduct, "wave.prefix_product", NUMBER)
OVER_THREADS(WavePrefixMin, "wave.prefix_min", NUMBER)
OVER_THREADS(WavePrefixMax, "wave.prefix_max", NUMBER)
OVER_THREADS(WavePrefixBitAnd, "wave.prefix_and", LOGICAL)
OVER_THREADS(WavePrefixBitOr, "wave.prefix_or", LOGICAL)
OVER_THREADS(WavePrefixBitXor, "wave.prefix_xor", LOGICAL)
OVER_THREADS(WaveReadLaneFirst, "wave.read_first", ANY)
OVER_THREADS(QuadReadAcrossX, "wave.quad_read_x", ANY)
OVER_THREADS(QuadReadAcrossY, "wave.quad_read_y", ANY)
OVER_THREADS(QuadReadAcrossDiagonal, "wave.quad_read_diagonal", ANY)
FROM_THREAD(WaveReadLaneAt, "wave.read_lane", int)
FROM_THREAD(WaveBroadcastLaneAt, "wave.read_lane", int)
FROM_THREAD(WaveShuffle, "wave.shuffle", int)
FROM_THREAD(QuadReadLaneAt, "wave.quad_read_lane", uint)

[__op("wave.all_equal")] bool WaveActiveAllEqual<T : ANY>(T value);
[__op("wave.all_equal")] bool WaveActiveAllEqual<T : ANY, let N : int>(vector<T, N> value);
bool WaveActiveAllEqual<T : ANY, let N : int, let M : int>(matrix<T, N, M> value)
{
    bool result = true;
    for (int i = 0; i < N; i++)
        result = WaveActiveAllEqual(value[i]) && result;
    return result;
}
[__op("wave.match")] uint4 WaveMatch<T : ANY>(T value);
[__op("wave.match")] uint4 WaveMatch<T : ANY, let N : int>(vector<T, N> value);
uint4 WaveMatch<T : ANY, let N : int, let M : int>(matrix<T, N, M> value)
{
    uint4 result = uint4(0xFFFFFFFF);
    for (int i = 0; i < N; i++)
        result &= WaveMatch(value[i]);
    return result;
}

[__op("wave.all_true")] bool WaveActiveAllTrue(bool condition);
[__op("wave.any_true")] bool WaveActiveAnyTrue(bool condition);
[__op("wave.ballot")] uint4 WaveActiveBallot(bool condition);
[__op("wave.count_true")] uint WaveActiveCountBits(bool value);
[__op("wave.prefix_count_true")] uint WavePrefixCountBits(bool value);
[__op("wave.is_first_lane")] bool WaveIsFirstLane();
[__op("wave.lane_count")] uint WaveGetLaneCount();
[__op("wave.lane_index")] uint WaveGetLaneIndex();
[__op("wave.quad_any")] bool QuadAny(bool expr);
[__op("wave.quad_all")] bool QuadAll(bool expr);
uint WaveGetNumWaves();
uint WaveGetWaveIndex();
bool IsHelperLane();

uint4 WaveGetActiveMulti() { return WaveActiveBallot(true); }
uint4 WaveGetConvergedMulti() { return WaveActiveBallot(true); }

// The threads whose number compares with that of this one, as a set of bits.
uint4 WaveGetLaneEqMask()
{
    uint lane = WaveGetLaneIndex();
    uint4 mask = uint4(0);
    mask[lane / 32] = 1u << lane % 32;
    return mask;
}
uint4 WaveGetLaneLtMask()
{
    uint lane = WaveGetLaneIndex();
    uint4 mask;
    for (uint i = 0; i < 4; i++)
        mask[i] = __firstBits(lane, i);
    return mask;
}
uint4 WaveGetLaneLeMask() { return WaveGetLaneLtMask() | WaveGetLaneEqMask(); }
uint4 WaveGetLaneGeMask()
{
    uint size = WaveGetLaneCount();
    uint4 all;
    for (uint i = 0; i < 4; i++)
        all[i] = __firstBits(size, i);
    return all & ~WaveGetLaneLtMask();
}
uint4 WaveGetLaneGtMask() { return WaveGetLaneGeMask() & ~WaveGetLaneEqMask(); }

// Word `word` of a set that holds the numbers below `count`.
uint __firstBits(uint count, uint word)
{
    uint first = word * 32;
    if (count >= first + 32)
        return 0xFFFFFFFF;
    return count <= first ? 0 : (1u << count - first) - 1;
}
