// Floats that are only stored and converted.

// The name after `stored` is that of the scalar in the IR.
#define STORED(NAME, MAGIC, SPIRV, CUDA) \
    [__magic(MAGIC)] [require(SPIRV)] [require(CUDA)] \
    struct NAME : IFloatingPointCoopElement \
    { \
        [__op("cast")] __init(int val); \
        [OverloadRank(-10)] [__op("cast")] __init<U : IFloatingPointCoopElement>(U val); \
    }
STORED(FloatE4M3, "stored FloatE4M3", spvFloat8EXT, cuda_sm_8_9)
STORED(FloatE5M2, "stored FloatE5M2", spvFloat8EXT, cuda_sm_8_9)
STORED(BFloat16, "stored BFloat16", spvBFloat16KHR, cuda_sm_8_0)

BFloat16 dot<let N : int>(vector<BFloat16, N> x, vector<BFloat16, N> y)
{
    __target_switch
    {
    case spirv: return __storedDot(x, y);
    case cuda: return __storedDot(x, y);
    }
}
[__op("dot")] BFloat16 __storedDot<let N : int>(vector<BFloat16, N> x, vector<BFloat16, N> y);

extension<T : __BuiltinFloatingPointType> T
{
    [OverloadRank(-5)] [__op("cast")] __init(FloatE4M3 val);
    [OverloadRank(-5)] [__op("cast")] __init(FloatE5M2 val);
    [OverloadRank(-5)] [__op("cast")] __init(BFloat16 val);
}

extension<T : IFloatingPointCoopElement, let N : int> vector<T, N>
{
    [OverloadRank(-1)] __implicit_conversion(500) [__op("cast")] __init<U : IFloatingPointCoopElement>(vector<U, N> other);
}
