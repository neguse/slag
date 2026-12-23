// Cooperative vectors: vectors of any length, whose products with matrices in memory some targets compute in one instruction.

#define NUMBER __BuiltinArithmeticType
#define FLOAT __BuiltinFloatingPointType
#define INT __BuiltinIntegerType
#define LAYOUT IBufferDataLayout
#define VECTOR CoopVec<T, N>
#define OF(BOUND) <T : BOUND, let N : int>

// Everything here needs the vectors. What OptiX has too says so with a second row of alternatives.
#define NEEDS [require(cooperative_vector)]
#define WITH_OPTIX [require(cooperative_vector)] [require(optix_coopvec)]
#define POINTERS [require(spirv, cooperative_vector)]
#define COHERENT [require(cooperative_vector, vk_mem_model)]

#define SAME(MARK, OP, RESULT, NAME) [__op(OP)] MARK RESULT NAME
#define CHANGE(NAME, FORM) [require(hlsl)] [mutating] void NAME { this = FORM; }

// The number of the element at an offset, which has to be a multiple of its size.
#define ELEMENT(OFFSET) (uint(OFFSET) / uint(sizeof(T)))
#define AT , int32_t byteOffset16ByteAligned = 0

[__op("make")] internal CoopVec<T, N> __makeCoopVec<T : NUMBER, let N : int, each U>(expand each U args);

[__magic("coopvec")]
struct CoopVec<T : NUMBER, let N : int> : IArray<T>, IArithmetic
{
    NEEDS __init() { this = __default<VECTOR>(); }
    [__op("splat")] NEEDS __init(T t);
    [__op("cast")] WITH_OPTIX __init<U : NUMBER>(CoopVec<U, N> other);
    [OverloadRank(-10)] NEEDS __init(int i) { this = VECTOR(__cast<T>(i)); }
    [__op("cast")] __init(This x);

    [mutating] WITH_OPTIX void copyFrom<U : NUMBER>(CoopVec<U, N> other) { this = VECTOR(other); }
    [mutating] NEEDS void fill(T t) { this = VECTOR(t); }
    NEEDS static VECTOR replicate(T t) { return VECTOR(t); }

    [ForceInline] [__NoSideEffect] int getCount() { return N; }
    __subscript(int index) -> T
    {
        [Differentiable] NEEDS get { return this[index]; }
        [Differentiable] NEEDS set { this[index] = newValue; }
    }

    bool equals(This other)
    {
        for (int i = 0; i < N; i++)
            if (this[i] != other[i])
                return false;
        return true;
    }
    // The first elements that differ decide.
    bool __before(This other, bool same)
    {
        for (int i = 0; i < N; i++)
        {
            if (this[i] < other[i])
                return true;
            if (this[i] > other[i])
                return false;
        }
        return same;
    }
    bool lessThan(This other) { return __before(other, false); }
    bool lessThanOrEquals(This other) { return __before(other, true); }

    SAME([Differentiable] WITH_OPTIX, "add", This, add(This other));
    SAME([Differentiable] WITH_OPTIX, "sub", This, sub(This other));
    SAME([Differentiable] WITH_OPTIX, "mul", This, mul(This other));
    SAME([Differentiable] NEEDS, "div", This, div(This other));
    SAME([Differentiable] NEEDS, "rem", This, mod(This other));
    SAME([Differentiable] NEEDS, "neg", This, neg());
    SAME(, "add", This, __pureAdd(This other));
    SAME(, "sub", This, __pureSub(This other));
    SAME(, "mul", This, __pureMul(This other));
    SAME(, "div", This, __pureDiv(This other));
    [__op("neg")] static This __pureNeg(This other);
    CHANGE(__mutAdd(This other), this + other)
    CHANGE(__mutSub(This other), this - other)
    CHANGE(__mutMul(This other), this * other)
    CHANGE(__mutDiv(This other), this / other)
    CHANGE(__mutMod(This other), this % other)
    CHANGE(__mutScalarMul(T t), this * VECTOR(t))
    CHANGE(__mutMin(This other), __smaller(this, other))
    CHANGE(__mutMax(This other), __larger(this, other))
    CHANGE(__mutClamp(This minVal, This maxVal), __smaller(__larger(this, minVal), maxVal))
    [__op("min")] internal static This __smaller(This x, This y);
    [__op("max")] internal static This __larger(This x, This y);
}

extension<T : NUMBER, let N : int> VECTOR
{
    [OverloadRank(-1)] NEEDS __init<each U : NUMBER>(expand each U args)
    {
        static_assert(countof(U) == N, "number of arguments to CoopVec constructor must match number of elements");
        this = __makeCoopVec<T, N>(expand __cast<T>(each args));
    }
    [OverloadRank(1)] [Differentiable] NEEDS __init<each U : FLOAT>(expand each U args)
    {
        static_assert(countof(U) == N, "number of arguments to CoopVec constructor must match number of elements");
        this = __makeCoopVec<T, N>(expand __cast<T>(each args));
    }
}

extension<T : FLOAT, let N : int> VECTOR : IDifferentiable
{
    typealias Differential = VECTOR;
    [Differentiable] static Differential dzero() { return __default<VECTOR>(); }
    [Differentiable] static Differential dadd(Differential a, Differential b) { return __internal_add(a, b); }
}
extension<T : FLOAT, let N : int> VECTOR : IDifferentiableArithmetic {}

// Functions of each element.

#define UNARY(NAME, NEEDED, x) [__op(#NAME)] [Differentiable] NEEDED VECTOR NAME OF(FLOAT)(VECTOR x);

[__op("cast")] NEEDS CoopVec<T, N> __int_cast<T : NUMBER, U : NUMBER, let N : int>(CoopVec<U, N> val);
[__op("cast")] NEEDS CoopVec<T, N> __real_cast<T : NUMBER, U : NUMBER, let N : int>(CoopVec<U, N> val);
[__op("cast")] NEEDS CoopVec<T, N> __int_to_float_cast<T : NUMBER, U : NUMBER, let N : int>(CoopVec<U, N> val);
[__op("cast")] NEEDS CoopVec<T, N> __float_to_int_cast<T : NUMBER, U : NUMBER, let N : int>(CoopVec<U, N> val);

NEEDS VECTOR operator* OF(NUMBER)(VECTOR lhs, const T rhs) { return lhs.mul(VECTOR(rhs)); }
NEEDS VECTOR operator* OF(NUMBER)(const T lhs, VECTOR rhs) { return rhs.mul(VECTOR(lhs)); }

[__op("min")] [Differentiable] WITH_OPTIX VECTOR min OF(FLOAT)(VECTOR x, VECTOR y);
[__op("max")] [Differentiable] WITH_OPTIX VECTOR max OF(FLOAT)(VECTOR x, VECTOR y);
[__op("clamp")] [Differentiable] NEEDS VECTOR clamp OF(FLOAT)(VECTOR x, VECTOR minVal, VECTOR maxVal);
[__op("min")] NEEDS VECTOR min OF(INT)(VECTOR x, VECTOR y);
[__op("max")] NEEDS VECTOR max OF(INT)(VECTOR x, VECTOR y);
[__op("clamp")] NEEDS VECTOR clamp OF(INT)(VECTOR x, VECTOR minVal, VECTOR maxVal);
[__op("step")] WITH_OPTIX VECTOR step OF(FLOAT)(VECTOR edge, VECTOR x);
UNARY(sin, NEEDS, x)
UNARY(cos, NEEDS, x)
UNARY(exp, NEEDS, x)
UNARY(log, NEEDS, x)
UNARY(log2, WITH_OPTIX, x)
UNARY(exp2, WITH_OPTIX, x)
UNARY(exp10, NEEDS, x)
UNARY(tanh, WITH_OPTIX, x)
UNARY(atan, NEEDS, yOverX)
[__op("fma")] [Differentiable] NEEDS WITH_OPTIX [require(GL_ARB_gpu_shader5)] VECTOR fma OF(FLOAT)(VECTOR a, VECTOR b, VECTOR c);

// Raw buffers, from which functions can load any type.

interface IPhysicalBuffer
{
    T LoadByteOffset<T>(int offset);
}
interface IRWPhysicalBuffer : IPhysicalBuffer
{
    void StoreByteOffset<T>(int offset, T element);
}
extension ByteAddressBuffer : IPhysicalBuffer
{
    T LoadByteOffset<T>(int offset) { return this.Load<T>(offset); }
}
extension RWByteAddressBuffer : IPhysicalBuffer
{
    T LoadByteOffset<T>(int offset) { return this.Load<T>(offset); }
}
extension RWByteAddressBuffer : IRWPhysicalBuffer
{
    void StoreByteOffset<T>(int offset, T element) { this.Store<T>(offset, element); }
}

// Memory.

// A place is a buffer, an address, or a variable that the threads of a group share.
// Where the target has no instruction, a loop does the same.
[__op("coop_load")] internal VECTOR __coopLoad<T : NUMBER, let N : int, P>(P place, int32_t offset);
[__op("coop_load")] internal VECTOR __coopLoadShared<T : NUMBER, let N : int, P>(const groupshared P place, int32_t offset);
[__op("coop_load")] internal VECTOR __coopLoadCoherent<T : NUMBER, let N : int>(T* place, int32_t offset, constexpr int alignment, constexpr MemoryScope scope);
[__op("coop_store")] internal void __coopStore<T : NUMBER, let N : int, P>(P place, int32_t offset, VECTOR value);
[__op("coop_store")] internal void __coopStoreShared<T : NUMBER, let N : int, P>(__ref groupshared P place, int32_t offset, VECTOR value);
[__op("coop_store")] internal void __coopStoreCoherent<T : NUMBER, let N : int>(T* place, int32_t offset, VECTOR value, constexpr int alignment, constexpr MemoryScope scope);

#define BOTH <T, N>
internal static const int __kMaxUnrolledElements = 1024;

#define LOAD_WITH(INSTRUCTION, ELSE) \
    { \
        __target_switch \
        { \
        case spirv: return INSTRUCTION; \
        default: ELSE \
        } \
    }
#define STORE_WITH(INSTRUCTION, ELSE) \
    { \
        __target_switch \
        { \
        case spirv: INSTRUCTION; break; \
        default: ELSE break; \
        } \
    }
// HLSL has no instruction for shared memory, but the compiler moves each element by itself, which is only sensible for so many.
#define LOAD_SHARED(PLACE) \
    { \
        __target_switch \
        { \
        case spirv: return __coopLoadShared BOTH (PLACE, OFFSET); \
        case hlsl: if (N <= __kMaxUnrolledElements) return __coopLoadShared BOTH (PLACE, OFFSET); else LOAD_BLOCK(PLACE) \
        default: LOAD_EACH(PLACE) \
        } \
    }
#define STORE_SHARED(PLACE) \
    { \
        __target_switch \
        { \
        case spirv: __coopStoreShared(PLACE, OFFSET, this); break; \
        case hlsl: if (N <= __kMaxUnrolledElements) __coopStoreShared(PLACE, OFFSET, this); else { STORE_EACH(PLACE) } break; \
        default: STORE_EACH(PLACE) break; \
        } \
    }
#define LOAD_BLOCK(PLACE) { LOAD_EACH(PLACE) }
#define LOAD_EACH(PLACE) \
    VECTOR result; \
    for (int i = 0; i < N; ++i) \
        result[i] = PLACE[ELEMENT(byteOffset16ByteAligned) + i]; \
    return result;
#define STORE_EACH(PLACE) \
    for (int i = 0; i < N; ++i) \
        PLACE[ELEMENT(byteOffset16ByteAligned) + i] = this[i];

// The bits of a number, whatever its type is.
internal uint64_t __bitsOf<T>(T x)
{
    switch (sizeof(T))
    {
    case 1: return bit_cast<uint8_t>(x);
    case 2: return bit_cast<uint16_t>(x);
    case 4: return bit_cast<uint32_t>(x);
    default: return bit_cast<uint64_t>(x);
    }
}
internal T __ofBits<T>(uint64_t bits)
{
    switch (sizeof(T))
    {
    case 1: return bit_cast<T>(uint8_t(bits));
    case 2: return bit_cast<T>(uint16_t(bits));
    case 4: return bit_cast<T>(uint32_t(bits));
    default: return bit_cast<T>(bits);
    }
}

// The same for memory whose numbers are of another type. `AT_WORD` is the number with a given index in the memory.
#define LOAD_ANY(AT_WORD) \
    VECTOR result; \
    for (int i = 0; i < N; ++i) \
    { \
        uint64_t bits = 0; \
        for (uint done = 0; done < sizeof(T);) \
        { \
            uint at = uint(byteOffset16ByteAligned) + i * sizeof(T) + done; \
            uint k = at / sizeof(U), inside = at % sizeof(U); \
            bits |= __bitsOf<U>(AT_WORD) >> (8 * inside) << (8 * done); \
            done += sizeof(U) - inside; \
        } \
        result[i] = __ofBits<T>(bits); \
    } \
    return result;
#define STORE_ANY(AT_WORD) \
    static_assert(sizeof(U) <= sizeof(T), "a store to larger numbers would have to keep the rest of them; use memory with smaller numbers"); \
    for (int i = 0; i < N; ++i) \
        for (uint part = 0; part < sizeof(T) / sizeof(U); part++) \
        { \
            uint k = uint(byteOffset16ByteAligned) / sizeof(U) + i * (sizeof(T) / sizeof(U)) + part; \
            AT_WORD = __ofBits<U>(__bitsOf<T>(this[i]) >> (8 * sizeof(U) * part)); \
        }

#define FITS static_assert(N <= M, "The destination vector size is smaller than the input.");
#define SCOPE , constexpr MemoryScope memoryScope = MemoryScope::Device
#define OFFSET byteOffset16ByteAligned

extension<T : NUMBER, let N : int> VECTOR
{
#define FROM_BYTES(BUFFER) \
    [__NoSideEffect] WITH_OPTIX static VECTOR load(BUFFER buffer AT) \
        LOAD_WITH(__coopLoad BOTH (buffer, OFFSET), return buffer.Load<VECTOR>(OFFSET);)
#define FROM_LIST(BUFFER) \
    [__NoSideEffect] NEEDS static VECTOR load<L : LAYOUT = DefaultDataLayout>(BUFFER<T, L> buffer AT) \
        LOAD_WITH(__coopLoad BOTH (buffer, OFFSET), LOAD_EACH(buffer))

    FROM_BYTES(ByteAddressBuffer)
    FROM_BYTES(RWByteAddressBuffer)
    FROM_LIST(StructuredBuffer)
    FROM_LIST(RWStructuredBuffer)
    [ForceInline] [__NoSideEffect] POINTERS static VECTOR load(T* buffer AT)
        LOAD_WITH(__coopLoad BOTH (buffer, OFFSET), LOAD_EACH(buffer))
    COHERENT static VECTOR loadCoherent(T* buffer AT SCOPE)
        LOAD_WITH(__coopLoadCoherent BOTH (buffer, OFFSET, 16, memoryScope), LOAD_EACH(buffer))
    [ForceInline] [__NoSideEffect] WITH_OPTIX static VECTOR load<let M : int>(const groupshared T[M] data AT)
    {
        FITS
        LOAD_SHARED(data)
    }
    [ForceInline] [__NoSideEffect] POINTERS static VECTOR loadAny<U : NUMBER, let M : int>(const groupshared U[M] data AT)
    {
        FITS
        LOAD_WITH(__coopLoadShared BOTH (data, OFFSET), LOAD_ANY(data[k]))
    }
    [ForceInline] [__NoSideEffect] POINTERS static VECTOR loadAny<U : NUMBER, let M : int, let L : int>(const groupshared vector<U, L>[M] data AT)
        LOAD_WITH(__coopLoadShared BOTH (data, OFFSET), LOAD_ANY(data[k / L][k % L]))

    NEEDS void store(RWByteAddressBuffer buffer AT)
        STORE_WITH(__coopStore(buffer, OFFSET, this), buffer.Store<VECTOR>(OFFSET, this);)
    NEEDS void store<L : LAYOUT = DefaultDataLayout>(RWStructuredBuffer<T, L> buffer AT)
        STORE_WITH(__coopStore(buffer, OFFSET, this), STORE_EACH(buffer))
    [ForceInline] POINTERS void store(T* buffer AT)
        STORE_WITH(__coopStore(buffer, OFFSET, this), STORE_EACH(buffer))
    COHERENT void storeCoherent(T* buffer AT SCOPE)
        STORE_WITH(__coopStoreCoherent(buffer, OFFSET, this, 16, memoryScope), STORE_EACH(buffer))
    [ForceInline] NEEDS void store<let M : int>(__ref groupshared T[M] data AT)
    {
        FITS
        STORE_SHARED(data)
    }
    [ForceInline] POINTERS void storeAny<U, let M : int>(__ref groupshared U[M] data AT)
    {
        FITS
        STORE_WITH(__coopStoreShared(data, OFFSET, this), STORE_ANY(data[k]))
    }
    [ForceInline] POINTERS void storeAny<U, let M : int, let L : int>(__ref groupshared vector<U, L>[M] data AT)
        STORE_WITH(__coopStoreShared(data, OFFSET, this), STORE_ANY(data[k / L][k % L]))
}

[ForceInline] WITH_OPTIX VECTOR coopVecLoad<let N : int, T : NUMBER>(ByteAddressBuffer buffer AT) { return VECTOR.load(buffer, OFFSET); }
[ForceInline] WITH_OPTIX VECTOR coopVecLoad<let N : int, T : NUMBER>(RWByteAddressBuffer buffer AT) { return VECTOR.load(buffer, OFFSET); }
[ForceInline] NEEDS VECTOR coopVecLoad<let N : int, T : NUMBER, L : LAYOUT = DefaultDataLayout>(StructuredBuffer<T, L> buffer AT) { return VECTOR.load<L>(buffer, OFFSET); }
[ForceInline] NEEDS VECTOR coopVecLoad<let N : int, T : NUMBER, L : LAYOUT = DefaultDataLayout>(RWStructuredBuffer<T, L> buffer AT) { return VECTOR.load<L>(buffer, OFFSET); }
[ForceInline] POINTERS VECTOR coopVecLoad<let N : int, T : NUMBER>(T* buffer AT) { return VECTOR.load(buffer, OFFSET); }
[ForceInline] [require(spirv, cooperative_vector, vk_mem_model)] VECTOR coopVecLoadCoherent<let N : int, T : NUMBER>(T* buffer AT SCOPE) { return VECTOR.loadCoherent(buffer, OFFSET, memoryScope); }
[ForceInline] WITH_OPTIX VECTOR coopVecLoadGroupshared<let N : int, T : NUMBER, let M : int>(const groupshared T[M] data AT) { return VECTOR.load<M>(data, OFFSET); }
