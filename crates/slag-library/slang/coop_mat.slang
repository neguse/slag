// Cooperative matrices: matrices whose numbers are spread over the threads of a wave or a group.
// Names, parameters, requirements and ranks are those of upstream, because overload resolution depends on them.

#define ELEMENT ICoopElement
#define USE CoopMatMatrixUse
#define ORDER let matrixLayout : CoopMatMatrixLayout
#define LAYOUT IBufferDataLayout
#define SHAPE let S : MemoryScope, let M : int, let N : int
#define OF(BOUND) <T : BOUND, SHAPE, let R : USE>
#define MATRIX CoopMat<T, S, M, N, R>
#define SUM(T, M, N) CoopMat<T, S, M, N, CoopMatMatrixUse.MatrixAccumulator>
#define FIRST(T, M, N) CoopMat<T, S, M, N, CoopMatMatrixUse.MatrixA>
#define SECOND(T, M, N) CoopMat<T, S, M, N, CoopMatMatrixUse.MatrixB>

#define NEEDS [require(cooperative_matrix)]
#define COUNTED [require(cuda_hlsl_spirv, cooperative_matrix)]
#define CONVERTS [require(cooperative_matrix_conversion)]
#define REDUCES [require(cooperative_matrix_reduction)]
#define MAPS [require(cooperative_matrix_map_element)]
#define IN_BYTES [require(cooperative_matrix, byteaddressbuffer)]
#define IN_LISTS [require(cuda_metal_spirv, cooperative_matrix)]
#define COHERENT [require(cooperative_matrix_spirv, vk_mem_model)]
#define IN_VECTORS [require(cooperative_matrix_spirv)]
#define SMALL_FLOATS [require(cuda_sm_8_0, cuda_hlsl_spirv, cooperative_matrix)] [require(spvBFloat16KHR, cooperative_matrix)]

// The numbers of this thread, one after the other.
#define EACH(FORM) This result; for (int i = 0; i < getCount(); ++i) result[i] = FORM; return result;
// The first numbers that differ decide.
#define BEFORE(SAME, X, Y) \
    for (int i = 0; i < getCount(); ++i) \
    { \
        if (X < Y) return true; \
        if (X > Y) return false; \
    } \
    return SAME;

namespace linalg
{
enum CoopMatMatrixUse
{
    MatrixA = 0,
    MatrixB = 1,
    MatrixAccumulator = 2,
}
enum CoopMatMatrixLayout
{
    RowMajor = 0,
    ColumnMajor = 1,
}

[__magic("coopmat")]
NEEDS struct CoopMat OF(ELEMENT) : IArray<T>
{
    // No target needs a value before the program sets one.
    // Where the program runs, the end of the constructor would count as reading what nobody wrote.
    NEEDS __init()
    {
        __target_switch
        {
        case cpp: this = MATRIX(T(0));
        default: {}
        }
    }
    [__op("splat")] NEEDS __init(T t);
    [__op("cast")] CONVERTS __init<U : ELEMENT, let R1 : USE>(CoopMat<U, S, M, N, R1> other);
    NEEDS __init(This x) { this = x; }
    // Only another use needs an extension.
    // Another type of the numbers does not.
    [__op("cast")] NEEDS internal static This __sameUse<U : ELEMENT>(CoopMat<U, S, M, N, R> other);
    [OverloadRank(-10)] NEEDS __init(int i) { this = MATRIX(T(i)); }
    [mutating] NEEDS void fill(T t) { this = MATRIX(t); }
    [mutating] NEEDS void clear() { this = MATRIX(T(0)); }
    [mutating] CONVERTS void copyFrom<U : ELEMENT, let R1 : USE>(CoopMat<U, S, M, N, R1> other) { this = MATRIX(other); }
    // Only CUDA has these. It keeps a matrix in registers of 32 bits, which a thread can read and write.
    [__NoSideEffect] [require(cuda, cooperative_matrix)] uint __fragmentRead(int regIndex);
    [mutating] [require(cuda, cooperative_matrix)] void __fragmentWrite(int regIndex, uint value);
    [mutating] [require(cuda, cooperative_matrix)] void __ChangeMajor();

    // How many numbers a thread has follows from the type. HLSL still asks a matrix, and only one that has a value.
    [__op("coop_mat_length")] internal static uint __lengthOf(This matrix);
    [__NoSideEffect] COUNTED int getCount() { return __lengthOf(this); }
    COUNTED static uint GetLength()
    {
        __target_switch
        {
        case hlsl: return __lengthOf(MATRIX(T(0)));
        default: This any; return __lengthOf(any);
        }
    }
    [__op("elem")] internal static T __numberOf(This matrix, int index);
    [__op("elem_ptr")] internal static T __placeOf(__ref This matrix, int index);
    [__op("with_elem")] internal static This __changed(This matrix, int index, T value);
    COUNTED __subscript(int index) -> T
    {
        [__NoSideEffect] [nonmutating] get { return __numberOf(this, index); }
        // The numbers have no addresses in HLSL.
        [mutating] set
        {
            __target_switch
            {
            case hlsl: this = __changed(this, index, newValue);
            default: __placeOf(this, index) = newValue;
            }
        }
    }
    [__NoSideEffect] static int GetRowCount() { return M; }
    [__NoSideEffect] static int GetColumnCount() { return N; }

    [__op("coop_mat_transpose")] [require(spirv, cooperative_matrix_conversion)] SECOND(T, N, M) Transpose();

    REDUCES SUM(T, M, RN) ReduceRow<let RN : int>(functype(T, T) -> T combineOp) { return __reduce<T, S, M, RN, 1>(combineOp, this); }
    REDUCES SUM(T, RM, N) ReduceColumn<let RM : int>(functype(T, T) -> T combineOp) { return __reduce<T, S, RM, N, 2>(combineOp, this); }
    REDUCES SUM(T, RM, RN) ReduceRowAndColumn<let RM : int, let RN : int>(functype(T, T) -> T combineOp) { return __reduce<T, S, RM, RN, 3>(combineOp, this); }
    REDUCES SUM(T, M / 2, N / 2) Reduce2x2(functype(T, T) -> T combineOp) { return __reduce<T, S, M / 2, N / 2, 4>(combineOp, this); }

    MAPS This MapElement(functype(uint32_t, uint32_t, T) -> T mapOp) { return __mapFunction(mapOp, this); }
    MAPS This MapElement<TFunc : IFunc<T, uint32_t, uint32_t, T>>(TFunc mapOp) { return __mapObject(mapOp, this); }
}

extension<T : ELEMENT, SHAPE> SUM(T, M, N)
{
    [__op("cast")] [require(spvCooperativeMatrixConversionsNV)] CoopMat<T, S, M, N, R1> convertUse<let R1 : USE>();
}
[__op("cast")] CONVERTS CoopMat<T, S, M, N, R1> __int_cast<T : ELEMENT, let R1 : USE, U : ELEMENT, SHAPE, let R : USE>(CoopMat<U, S, M, N, R> val);
[__op("cast")] CONVERTS CoopMat<T, S, M, N, R1> __real_cast<T : ELEMENT, let R1 : USE, U : ELEMENT, SHAPE, let R : USE>(CoopMat<U, S, M, N, R> val);
[__op("cast")] CONVERTS CoopMat<T, S, M, N, R1> __int_to_float_cast<T : ELEMENT, let R1 : USE, U : ELEMENT, SHAPE, let R : USE>(CoopMat<U, S, M, N, R> val);
[__op("cast")] CONVERTS CoopMat<T, S, M, N, R1> __float_to_int_cast<T : ELEMENT, let R1 : USE, U : ELEMENT, SHAPE, let R : USE>(CoopMat<U, S, M, N, R> val);

// Calculations.

// HLSL has no instructions that calculate with whole matrices, apart from the product.
#define WHOLE(NAME, OP, SIGN) \
    [__op(OP)] internal static This __whole##NAME(This x, This y); \
    This NAME(This other) \
    { \
        __target_switch \
        { \
        case hlsl: EACH(this[i] SIGN other[i]) \
        default: return __whole##NAME(this, other); \
        } \
    }

extension OF(__BuiltinArithmeticType) MATRIX : IArithmetic
{
    WHOLE(add, "add", +)
    WHOLE(sub, "sub", -)
    WHOLE(mul, "mul", *)
    WHOLE(div, "div", /)
    [__op("neg")] internal static This __wholeneg(This x);
    This neg()
    {
        __target_switch
        {
        case hlsl: EACH(-this[i])
        default: return __wholeneg(this);
        }
    }
    COUNTED This mod(This other) { EACH(this[i] % other[i]) }
    COUNTED bool equals(This other)
    {
        for (int i = 0; i < getCount(); ++i)
            if (this[i] != other[i])
                return false;
        return true;
    }
    COUNTED bool lessThan(This other) { BEFORE(false, this[i], other[i]) }
    COUNTED bool lessThanOrEquals(This other) { BEFORE(true, this[i], other[i]) }
}

// No target calculates with these numbers, whose range is that of a `float`.
#define X float(this[i])
#define Y float(other[i])
extension<SHAPE, let R : USE> CoopMat<BFloat16, S, M, N, R> : IArithmetic
{
    SMALL_FLOATS This add(This other) { EACH(BFloat16(X + Y)) }
    SMALL_FLOATS This sub(This other) { EACH(BFloat16(X - Y)) }
    SMALL_FLOATS This mul(This other) { EACH(BFloat16(X * Y)) }
    SMALL_FLOATS This div(This other) { EACH(BFloat16(X / Y)) }
    SMALL_FLOATS This neg() { EACH(BFloat16(-X)) }
    SMALL_FLOATS This mod(This other) { EACH(BFloat16(X % Y)) }
    SMALL_FLOATS bool equals(This other)
    {
        for (int i = 0; i < getCount(); ++i)
            if (X != Y)
                return false;
        return true;
    }
    SMALL_FLOATS bool lessThan(This other) { BEFORE(false, X, Y) }
    SMALL_FLOATS bool lessThanOrEquals(This other) { BEFORE(true, X, Y) }
}
#undef X
#undef Y

#define PRODUCT_OF <T : ELEMENT, U : ELEMENT, V : ELEMENT, W : ELEMENT, let S : MemoryScope, let M : int, let K : int, let N : int>(FIRST(U, M, K) matA, SECOND(V, K, N) matB, SUM(W, M, N) matC)
[__op("coop_mat_mul_add")] internal SUM(T, M, N) __product PRODUCT_OF;
[__op("coop_mat_mul_add.saturating")] internal SUM(T, M, N) __productInRange PRODUCT_OF;
NEEDS SUM(T, M, N) coopMatMulAdd<T : ELEMENT, let saturatingAccumulation : bool, U : ELEMENT, V : ELEMENT, W : ELEMENT, let S : MemoryScope, let M : int, let K : int, let N : int>(FIRST(U, M, K) matA, SECOND(V, K, N) matB, SUM(W, M, N) matC)
{
    if (saturatingAccumulation)
        return __productInRange<T>(matA, matB, matC);
    else
        return __product<T>(matA, matB, matC);
}

// Functions of each number, and of several of them.

// The interpreter calls the function for the numbers of each thread, which is what the instructions mean.
[__op("coop_mat_place")] internal uint2 __placeIn OF(ELEMENT)(MATRIX matrix, int index);
[__op("coop_mat_elem")] internal T __numberAt OF(ELEMENT)(MATRIX matrix, uint row, uint column);
[__op("coop_mat_map")] internal MATRIX __mapWhole<T : ELEMENT, SHAPE, let R : USE, each P, each A>(functype(uint32_t, uint32_t, T, expand each P) -> T f, MATRIX first, expand each A others);
[__op("coop_mat_reduce")] internal SUM(T, RM, RN) __reduceWhole<T : ELEMENT, let S : MemoryScope, let RM : int, let RN : int, let M : int, let N : int, let R : USE>(functype(T, T) -> T f, MATRIX matrix, uint what);
internal T __applyTo<T, F : IFunc<T, uint32_t, uint32_t, T, expand each Ts>, each Ts>(uint32_t row, uint32_t column, T x, expand each Ts others, F f) { return f(row, column, x, expand each others); }

#define MAP(NAME, GENERICS, TYPE, INSTRUCTION) \
    internal MATRIX NAME<T : ELEMENT, SHAPE, let R : USE GENERICS, each Ts : ELEMENT>(TYPE f, MATRIX first, expand CoopMat<each Ts, S, M, N, R> others) \
    { \
        __target_switch \
        { \
        case cpp: \
            MATRIX result; \
            for (int i = 0; i < first.getCount(); ++i) \
            { \
                let at = __placeIn(first, i); \
                if (at.x < M) \
                    result[i] = f(at.x, at.y, first[i], expand (each others)[i]); \
            } \
            return result; \
        default: return INSTRUCTION; \
        } \
    }
#define AND_TYPE , F : IFunc<T, uint32_t, uint32_t, T, expand each Ts>
#define FUNCTION functype(uint32_t, uint32_t, T, expand each Ts) -> T
MAP(__mapFunction, , FUNCTION, __mapWhole(f, first, expand each others))
MAP(__mapObject, AND_TYPE, F, __mapWhole(__applyTo<T, F, expand each Ts>, first, expand each others, f))

internal SUM(T, RM, RN) __reduce<T : ELEMENT, let S : MemoryScope, let RM : int, let RN : int, let what : uint, let M : int, let N : int, let R : USE>(functype(T, T) -> T f, MATRIX matrix)
{
    __target_switch
    {
    case cpp:
        // The place of a number of the result says which numbers it stands for.
        SUM(T, RM, RN) result;
        let rows = what == 1 ? 1 : what == 4 ? 2 : M;
        let columns = what == 2 ? 1 : what == 4 ? 2 : N;
        for (int i = 0; i < result.getCount(); ++i)
        {
            let at = __placeIn(result, i);
            if (at.x >= RM)
                break;
            let row = what == 4 ? at.x * 2 : what == 1 ? at.x : 0;
            let column = what == 4 ? at.y * 2 : what == 2 ? at.y : 0;
            T sum = __numberAt(matrix, row, column);
            for (int k = 1; k < rows * columns; ++k)
                sum = f(sum, __numberAt(matrix, row + k / columns, column + k % columns));
            result[i] = sum;
        }
        return result;
    default: return __reduceWhole<T, S, RM, RN>(f, matrix, what);
    }
}

extension<T : ELEMENT, SHAPE, let R : USE, each Ts : ELEMENT> Tuple<MATRIX, expand CoopMat<each Ts, S, M, N, R>>
{
    MATRIX MapElement(functype(uint32_t, uint32_t, T, expand each Ts) -> T mapOp) { return __mapFunction<T, S, M, N, R, expand each Ts>(mapOp, expand each this); }
    MATRIX MapElement<TFunc : IFunc<T, uint32_t, uint32_t, T, expand each Ts>>(TFunc mapOp) { return __mapObject<T, S, M, N, R, TFunc, expand each Ts>(mapOp, expand each this); }
}

// Memory. A place is a buffer, an address, or a variable that the threads of a group share.
// Its elements can be longer or shorter than the numbers of the matrix, and `element` and `stride` count what it holds.
// In a raw buffer they count numbers of the matrix.

[__op("coop_mat_load")] internal MATRIX __loadFrom<T : ELEMENT, SHAPE, let R : USE, P>(P place, uint element, uint stride, CoopMatMatrixLayout order);
[__op("coop_mat_load")] internal MATRIX __loadShared<T : ELEMENT, SHAPE, let R : USE, P>(const groupshared P place, uint element, uint stride, CoopMatMatrixLayout order);
[__op("coop_mat_load")] internal MATRIX __loadCoherent<T : ELEMENT, SHAPE, let R : USE>(T* place, uint element, uint stride, CoopMatMatrixLayout order, constexpr int alignment, constexpr MemoryScope scope);
[__op("coop_mat_store")] internal void __storeTo<T : ELEMENT, SHAPE, let R : USE, P>(P place, uint element, uint stride, CoopMatMatrixLayout order, MATRIX value);
[__op("coop_mat_store")] internal void __storeShared<T : ELEMENT, SHAPE, let R : USE, P>(__ref groupshared P place, uint element, uint stride, CoopMatMatrixLayout order, MATRIX value);
[__op("coop_mat_store")] internal void __storeCoherent<T : ELEMENT, SHAPE, let R : USE>(T* place, uint element, uint stride, CoopMatMatrixLayout order, MATRIX value, constexpr int alignment, constexpr MemoryScope scope);

#define SHARED(U) Ptr<U, Access::ReadWrite, AddressSpace::GroupShared> data, uint stride
#define GIVEN(FROM) (FROM, element, stride, matrixLayout)
#define AT uint element, uint stride
#define LISTS , L : LAYOUT = DefaultDataLayout
#define FROM __loadFrom<T, S, M, N, R>

extension OF(ELEMENT) MATRIX
{
    [__NoSideEffect] IN_BYTES static This Load<ORDER>(ByteAddressBuffer buffer, AT) { return FROM GIVEN(buffer); }
    [__NoSideEffect] IN_BYTES static This Load<ORDER>(RWByteAddressBuffer buffer, AT) { return FROM GIVEN(buffer); }
    [__NoSideEffect] IN_LISTS static This Load<ORDER LISTS>(StructuredBuffer<T, L> buffer, AT) { return FROM GIVEN(buffer); }
    [__NoSideEffect] IN_LISTS static This Load<ORDER LISTS>(RWStructuredBuffer<T, L> buffer, AT) { return FROM GIVEN(buffer); }
    [__NoSideEffect] IN_LISTS static This Load<ORDER>(T* buffer, AT) { return FROM GIVEN(buffer); }
    [__NoSideEffect] COHERENT static This LoadCoherent<ORDER>(T* buffer, AT, constexpr MemoryScope memoryScope) { return __loadCoherent<T, S, M, N, R>(buffer, element, stride, matrixLayout, 16, memoryScope); }
    [ForceInline] NEEDS static This Load<ORDER, let V : int>(const groupshared T[V] data, AT) { return __loadShared<T, S, M, N, R> GIVEN(data); }
    [ForceInline] IN_LISTS static This Load<ORDER>(SHARED(T)) { return FROM(data, 0, stride, matrixLayout); }
    [ForceInline] NEEDS static This Load<ORDER, U, let V : int>(const groupshared U[V] data, AT) { return __loadShared<T, S, M, N, R> GIVEN(data); }
    [ForceInline] IN_LISTS static This Load<ORDER, U>(SHARED(U)) { return FROM(data, 0, stride, matrixLayout); }
    [ForceInline] IN_VECTORS static This Load<ORDER, U, let V : int, let L : int>(const groupshared vector<U, L>[V] data, AT) { return __loadShared<T, S, M, N, R> GIVEN(data); }

    IN_BYTES void Store<ORDER>(RWByteAddressBuffer buffer, AT) { __storeTo(buffer, element, stride, matrixLayout, this); }
    IN_LISTS void Store<ORDER LISTS>(RWStructuredBuffer<T, L> buffer, AT) { __storeTo(buffer, element, stride, matrixLayout, this); }
    IN_LISTS void Store<ORDER>(T* buffer, AT) { __storeTo(buffer, element, stride, matrixLayout, this); }
    COHERENT void StoreCoherent<ORDER>(T* buffer, AT, constexpr MemoryScope memoryScope) { __storeCoherent(buffer, element, stride, matrixLayout, this, 16, memoryScope); }
    [ForceInline] NEEDS void Store<ORDER, let V : int>(__ref groupshared T[V] data, AT) { __storeShared(data, element, stride, matrixLayout, this); }
    [ForceInline] IN_LISTS void Store<ORDER>(SHARED(T)) { __storeTo(data, 0, stride, matrixLayout, this); }
    [ForceInline] NEEDS void Store<ORDER, U, let V : int>(__ref groupshared U[V] data, AT) { __storeShared(data, element, stride, matrixLayout, this); }
    [ForceInline] IN_LISTS void Store<ORDER, U>(SHARED(U)) { __storeTo(data, 0, stride, matrixLayout, this); }
    [ForceInline] IN_VECTORS void Store<ORDER, U, let V : int, let L : int>(__ref groupshared vector<U, L>[V] data, AT) { __storeShared(data, element, stride, matrixLayout, this); }
}

#define ANY <T : ELEMENT, SHAPE, let R : USE, ORDER
#define LOADED MATRIX.Load<matrixLayout>
[ForceInline] IN_BYTES MATRIX coopMatLoad ANY>(ByteAddressBuffer buffer, AT) { return LOADED(buffer, element, stride); }
[ForceInline] IN_BYTES MATRIX coopMatLoad ANY>(RWByteAddressBuffer buffer, AT) { return LOADED(buffer, element, stride); }
[ForceInline] IN_LISTS MATRIX coopMatLoad ANY LISTS>(StructuredBuffer<T, L> buffer, AT) { return LOADED(buffer, element, stride); }
[ForceInline] IN_LISTS MATRIX coopMatLoad ANY LISTS>(RWStructuredBuffer<T, L> buffer, AT) { return LOADED(buffer, element, stride); }
[ForceInline] IN_LISTS MATRIX coopMatLoad ANY>(T* buffer, AT) { return LOADED(buffer, element, stride); }
[ForceInline] COHERENT MATRIX coopMatLoadCoherent ANY>(T* buffer, AT, constexpr MemoryScope memoryScope) { return MATRIX.LoadCoherent<matrixLayout>(buffer, element, stride, memoryScope); }
[ForceInline] IN_LISTS MATRIX coopMatLoad ANY, let U : int>(const groupshared T[U] data, AT) { return LOADED(data, element, stride); }
}

// The compiler of HLSL has no such product, and no target multiplies the smallest floats.

[__op("mul")] internal T __timesNumber<T>(T x, T y);
[__op("cast")] internal U __asNumber<U, T>(T x);
COUNTED linalg::MATRIX operator* <T : ELEMENT, SHAPE, let R : linalg::USE>(linalg::MATRIX lhs, const T rhs)
{
    linalg::MATRIX result;
    if (T is BFloat16 || T is FloatE4M3 || T is FloatE5M2)
    {
        for (int i = 0; i < lhs.getCount(); ++i)
            result[i] = __asNumber<T>(__asNumber<float>(lhs[i]) * __asNumber<float>(rhs));
        return result;
    }
    __target_switch
    {
    case hlsl:
        for (int i = 0; i < lhs.getCount(); ++i)
            result[i] = __timesNumber(lhs[i], rhs);
        return result;
    default: return __timesNumber(lhs, linalg::MATRIX(rhs));
    }
}
COUNTED linalg::MATRIX operator* <T : ELEMENT, SHAPE, let R : linalg::USE>(const T lhs, linalg::MATRIX rhs) { return rhs * lhs; }
