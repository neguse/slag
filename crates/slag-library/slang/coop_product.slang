// Products of cooperative vectors with matrices in memory, and sums that are added to memory.
// Where a target has no instruction, loops calculate what the core library of Slang (Apache License 2.0 with LLVM exception) calculates with its own.

#define NUMBER __BuiltinArithmeticType
#define KIND constexpr CoopVecComponentType

enum CoopVecMatrixLayout
{
    RowMajor = 0,
    ColumnMajor = 1,
    InferencingOptimal = 2,
    TrainingOptimal = 3
};
enum CoopVecComponentType
{
    FloatE4M3,
    FloatE5M2,
    Float16,
    Float32,
    Float64,
    SignedInt8,
    SignedInt16,
    SignedInt32,
    SignedInt64,
    // Four numbers in each element of a vector. The first of them has the lowest bits.
    SignedInt8Packed,
    UnsignedInt8,
    UnsignedInt16,
    UnsignedInt32,
    UnsignedInt64,
    UnsignedInt8Packed
};

#define IS(KIND, NAME) (KIND == CoopVecComponentType::NAME)
#define IS_PACKED(KIND) (IS(KIND, SignedInt8Packed) || IS(KIND, UnsignedInt8Packed))

// Whether there is an instruction for such a matrix. The answer is a constant, so only one side of a branch on it becomes part of the program.
[__magic("coop_products read_only")] internal bool __hasProducts();
[__magic("coop_products writable")] internal bool __hasWritableProducts();
[__magic("coop_products any_width")] internal bool __hasProductsOfAnyWidth();
[__magic("coop_products training")] internal bool __hasTraining();
[__magic("coop_products ordered")] internal bool __hasOrderedTraining();

[__op("coop_mul")] internal CoopVec<T, M> __coopMul<T : NUMBER, let M : int, let PackedK : int, U : NUMBER, A>(
    CoopVec<U, PackedK> input, KIND inputKind, A matrix, int32_t matrixOffset, KIND matrixKind,
    constexpr int k, constexpr CoopVecMatrixLayout order, constexpr bool transposed, constexpr uint stride);
[__op("coop_mul")] internal CoopVec<T, M> __coopMul<T : NUMBER, let M : int, let PackedK : int, U : NUMBER, A, B>(
    CoopVec<U, PackedK> input, KIND inputKind, A matrix, int32_t matrixOffset, KIND matrixKind,
    constexpr int k, constexpr CoopVecMatrixLayout order, constexpr bool transposed, constexpr uint stride,
    B bias, int32_t biasOffset, KIND biasKind);
[__op("coop_outer_product")] internal void __coopOuterProduct<T : NUMBER, let M : int, let N : int, A>(
    A matrix, int32_t matrixOffset, CoopVec<T, M> a, CoopVec<T, N> b,
    KIND matrixKind, constexpr CoopVecMatrixLayout order, constexpr uint stride);
[__op("coop_outer_product")] internal void __coopOuterProductShared<T : NUMBER, let M : int, let N : int, A>(
    __ref groupshared A matrix, int32_t matrixOffset, CoopVec<T, M> a, CoopVec<T, N> b,
    KIND matrixKind, constexpr CoopVecMatrixLayout order, constexpr uint stride);
[__op("coop_reduce_sum")] internal void __coopReduceSum<T : NUMBER, let N : int, A>(A place, int32_t offset, CoopVec<T, N> v);
[__op("coop_reduce_sum")] internal void __coopReduceSumShared<T : NUMBER, let N : int, A>(__ref groupshared A place, int32_t offset, CoopVec<T, N> v);

// Loops for targets without the instructions.

internal int __bytesOf(KIND kind)
{
    switch (kind)
    {
    case CoopVecComponentType::Float16:
    case CoopVecComponentType::SignedInt16:
    case CoopVecComponentType::UnsignedInt16:
        return 2;
    case CoopVecComponentType::Float32:
    case CoopVecComponentType::SignedInt32:
    case CoopVecComponentType::UnsignedInt32:
        return 4;
    case CoopVecComponentType::Float64:
    case CoopVecComponentType::SignedInt64:
    case CoopVecComponentType::UnsignedInt64:
        return 8;
    default:
        return 1;
    }
}

// Many targets have no integers of 8 bits, but all have the word around one.
internal uint __byteAt<P : IPhysicalBuffer>(P place, int at)
{
    return (place.LoadByteOffset<uint>(at & ~3) >> (8 * (at & 3))) & 0xff;
}
internal T __numberAt<T : NUMBER, P : IPhysicalBuffer>(P place, int at, KIND kind)
{
#define CASE(NAME, TYPE) case CoopVecComponentType::NAME: return __cast<T>(place.LoadByteOffset<TYPE>(at));
    switch (kind)
    {
    case CoopVecComponentType::FloatE4M3: return __cast<T>(float(place.LoadByteOffset<FloatE4M3>(at)));
    case CoopVecComponentType::FloatE5M2: return __cast<T>(float(place.LoadByteOffset<FloatE5M2>(at)));
    CASE(Float16, half)
    CASE(Float32, float)
    CASE(Float64, double)
    CASE(SignedInt16, int16_t)
    CASE(SignedInt32, int)
    CASE(SignedInt64, int64_t)
    CASE(UnsignedInt16, uint16_t)
    CASE(UnsignedInt32, uint)
    CASE(UnsignedInt64, uint64_t)
    case CoopVecComponentType::SignedInt8: return __cast<T>(int(__byteAt(place, at) << 24) >> 24);
    default: return __cast<T>(__byteAt(place, at));
    }
#undef CASE
}

// How far the lines of a matrix are apart, each with so many numbers.
// A stride means nothing where the device arranges the matrix, so there is no space between the lines.
internal int __strideOf(constexpr CoopVecMatrixLayout order, constexpr uint stride, constexpr int numbers, KIND kind)
{
    if (order == CoopVecMatrixLayout::RowMajor || order == CoopVecMatrixLayout::ColumnMajor)
        return int(stride);
    return numbers * __bytesOf(kind);
}

internal T __inputAt<T : NUMBER, U : NUMBER, let PackedK : int>(CoopVec<U, PackedK> input, KIND kind, int j)
{
    if (!IS_PACKED(kind))
        return __cast<T>(input[j]);
    uint part = (uint(__cast<int>(input[j / 4])) >> (8 * (j % 4))) & 0xff;
    if (IS(kind, SignedInt8Packed))
        return __cast<T>(int(part << 24) >> 24);
    return __cast<T>(part);
}

internal CoopVec<T, M> __productByLoops<T : NUMBER, let M : int, let PackedK : int, U : NUMBER, P : IPhysicalBuffer>(
    CoopVec<U, PackedK> input, KIND inputKind, P matrix, int32_t matrixOffset, KIND matrixKind,
    constexpr int k, constexpr CoopVecMatrixLayout order, constexpr bool transposed, constexpr uint stride)
{
    CoopVec<T, M> result = CoopVec<T, M>(0);
    for (int j = 0; j < k; ++j)
    {
        T x = __inputAt<T>(input, inputKind, j);
        for (int i = 0; i < M; ++i)
        {
            int at = matrixOffset;
            if (transposed != (order == CoopVecMatrixLayout::ColumnMajor))
                at += j * __strideOf(order, stride, M, matrixKind) + i * __bytesOf(matrixKind);
            else
                at += i * __strideOf(order, stride, k, matrixKind) + j * __bytesOf(matrixKind);
            result[i] = result[i] + __numberAt<T>(matrix, at, matrixKind) * x;
        }
    }
    return result;
}
internal CoopVec<T, M> __withBias<T : NUMBER, let M : int, P : IPhysicalBuffer>(CoopVec<T, M> product, P bias, int32_t biasOffset, KIND kind)
{
    CoopVec<T, M> result = product;
    for (int i = 0; i < M; ++i)
        result[i] = result[i] + __numberAt<T>(bias, biasOffset + i * __bytesOf(kind), kind);
    return result;
}

// Other threads may add to the same number, or to its neighbours in the same word.
// So the word is only replaced while it still is what the sum was calculated from.
#define REPLACE(WORD, EXCHANGE, AT, SUM) \
    WORD old = place.Load<WORD>(AT); \
    for (;;) \
    { \
        WORD found; \
        place.EXCHANGE(AT, old, SUM, found); \
        if (found == old) \
            break; \
        old = found; \
    }
internal uint __bitsOfSum<T : NUMBER>(uint bits, T more)
{
    switch (sizeof(T))
    {
    case 1: return bit_cast<uint8_t>(bit_cast<T>(uint8_t(bits)) + more);
    case 2: return bit_cast<uint16_t>(bit_cast<T>(uint16_t(bits)) + more);
    default: return bit_cast<uint>(bit_cast<T>(bits) + more);
    }
}
internal void __addAt<T : NUMBER>(RWByteAddressBuffer place, int at, T more, constexpr int bytes)
{
    if (bytes == 8)
    {
        REPLACE(uint64_t, InterlockedCompareExchangeU64, at, bit_cast<uint64_t>(bit_cast<T>(old) + more))
    }
    else if (bytes == 4)
    {
        REPLACE(uint, InterlockedCompareExchange, at, __bitsOfSum<T>(old, more))
    }
    else
    {
        int word = at & ~3, shift = 8 * (at & 3);
        uint mask = (1u << (8 * bytes)) - 1;
        REPLACE(uint, InterlockedCompareExchange, word, (old & ~(mask << shift)) | ((__bitsOfSum<T>((old >> shift) & mask, more) & mask) << shift))
    }
}
internal void __addNumberAt<T : NUMBER>(RWByteAddressBuffer place, int at, KIND kind, T more)
{
#define CASE(NAME, TYPE, BYTES) case CoopVecComponentType::NAME: __addAt<TYPE>(place, at, __cast<TYPE>(more), BYTES); break;
    switch (kind)
    {
    CASE(Float16, half, 2)
    CASE(Float32, float, 4)
    CASE(Float64, double, 8)
    CASE(SignedInt16, int, 2)
    CASE(SignedInt32, int, 4)
    CASE(SignedInt64, int64_t, 8)
    CASE(UnsignedInt16, uint, 2)
    CASE(UnsignedInt32, uint, 4)
    CASE(UnsignedInt64, uint64_t, 8)
    CASE(UnsignedInt8, uint, 1)
    default: __addAt<int>(place, at, __cast<int>(more), 1); break;
    }
#undef CASE
}
internal void __outerProductByLoops<T : NUMBER, let M : int, let N : int>(
    RWByteAddressBuffer matrix, int32_t matrixOffset, CoopVec<T, M> a, CoopVec<T, N> b,
    KIND kind, constexpr CoopVecMatrixLayout order, constexpr uint stride)
{
    static_assert(!IS(kind, FloatE4M3) && !IS(kind, FloatE5M2), "the target cannot add to numbers of the types 'FloatE4M3' and 'FloatE5M2'");
    for (int i = 0; i < M; ++i)
        for (int j = 0; j < N; ++j)
        {
            int at = matrixOffset;
            if (order == CoopVecMatrixLayout::ColumnMajor)
                at += j * __strideOf(order, stride, M, kind) + i * __bytesOf(kind);
            else
                at += i * __strideOf(order, stride, N, kind) + j * __bytesOf(kind);
            __addNumberAt<T>(matrix, at, kind, a[i] * b[j]);
        }
}

// The products.

#define COMMA ,
#define WITH_RAW [ForceInline] [require(cooperative_vector)] [require(optix_coopvec)]
#define WITH_LISTS [ForceInline] [require(spirv, cooperative_vector)] [require(optix_coopvec)]
#define WITH_POINTERS [require(spirv, cooperative_vector)]
#define TRAINING [require(spirv, cooperative_vector_training)]

#define FORM , constexpr CoopVecMatrixLayout memoryLayout, constexpr bool transpose, constexpr uint matrixStride
#define GIVEN_FORM , memoryLayout, transpose, matrixStride
#define INPUT(LENGTH) CoopVec<U, LENGTH> input, KIND inputInterpretation
#define GIVEN_INPUT input, inputInterpretation

#define CHECK_INPUT \
    static_assert(IS_PACKED(inputInterpretation) || k == PackedK, "for non-packed inputInterpretation values k must be equal to the input vector length"); \
    static_assert(!IS_PACKED(inputInterpretation) || k <= 4 * PackedK, "for packed inputInterpretation values k must be less than or equal to the input vector length times the packing factor");
#define CHECK_MATRIX static_assert(!IS_PACKED(matrixInterpretation), "can't use packed component type in matrixInterpretation");
#define CHECK_BIAS static_assert(!IS_PACKED(biasInterpretation), "can't use packed component type in biasInterpretation");
#define CHECK_UNPACKED static_assert(!IS_PACKED(inputInterpretation), "for packed inputInterpretation values please use coopVecMatMulPacked and specify k manually");

// `MATRIX` is the matrix as a parameter and `GIVEN_MATRIX` as an argument, and the same for the bias. `MORE_A` and `MORE_B` are further parameters for types.
#define PRODUCTS(MARKS, MORE_A, MORE_B, MATRIX, GIVEN_MATRIX, BIAS, GIVEN_BIAS, PRODUCT, PRODUCT_AND_BIAS) \
    MARKS CoopVec<T, M> coopVecMatMulPacked<T : NUMBER, let M : int, let PackedK : int, U : NUMBER MORE_A>(INPUT(PackedK), constexpr int k, MATRIX, KIND matrixInterpretation FORM) \
    { \
        CHECK_INPUT CHECK_MATRIX \
        PRODUCT \
    } \
    MARKS CoopVec<T, M> coopVecMatMul<T : NUMBER, let M : int, let K : int, U : NUMBER MORE_A>(INPUT(K), MATRIX, KIND matrixInterpretation FORM) \
    { \
        CHECK_UNPACKED \
        return coopVecMatMulPacked<T, M, K, U>(GIVEN_INPUT, K, GIVEN_MATRIX, matrixInterpretation GIVEN_FORM); \
    } \
    MARKS CoopVec<T, M> coopVecMatMulAddPacked<T : NUMBER, let M : int, let PackedK : int, U : NUMBER MORE_A MORE_B>(INPUT(PackedK), constexpr int k, MATRIX, KIND matrixInterpretation, BIAS, KIND biasInterpretation FORM) \
    { \
        CHECK_INPUT CHECK_MATRIX CHECK_BIAS \
        PRODUCT_AND_BIAS \
    } \
    MARKS CoopVec<T, M> coopVecMatMulAdd<T : NUMBER, let M : int, let K : int, U : NUMBER MORE_A MORE_B>(INPUT(K), MATRIX, KIND matrixInterpretation, BIAS, KIND biasInterpretation FORM) \
    { \
        CHECK_UNPACKED \
        return coopVecMatMulAddPacked<T, M, K, U>(GIVEN_INPUT, K, GIVEN_MATRIX, matrixInterpretation, GIVEN_BIAS, biasInterpretation GIVEN_FORM); \
    }

#define MULTIPLIED(MATRIX) __coopMul<T, M>(GIVEN_INPUT, MATRIX, matrixInterpretation, k GIVEN_FORM)
#define MULTIPLIED_AND_ADDED(MATRIX, BIAS) __coopMul<T, M>(GIVEN_INPUT, MATRIX, matrixInterpretation, k GIVEN_FORM, BIAS, biasInterpretation)
#define BY_LOOPS __productByLoops<T, M>(GIVEN_INPUT, matrix, matrixOffset, matrixInterpretation, k GIVEN_FORM)

#define FITS ((k >= 4 && k <= 128) || __hasProductsOfAnyWidth())
#define PRODUCTS_IN_RAW(BUFFER, HAS) \
    PRODUCTS(WITH_RAW, , , BUFFER matrix COMMA int32_t matrixOffset, matrix COMMA matrixOffset, BUFFER bias COMMA int32_t biasOffset, bias COMMA biasOffset, \
        if (HAS() && FITS) return MULTIPLIED(matrix COMMA matrixOffset); else return BY_LOOPS;, \
        if (HAS() && FITS) return MULTIPLIED_AND_ADDED(matrix COMMA matrixOffset, bias COMMA biasOffset); \
        else return __withBias<T COMMA M>(BY_LOOPS COMMA bias COMMA biasOffset COMMA biasInterpretation);)
#define PRODUCTS_IN_LISTS(BUFFER) \
    PRODUCTS(WITH_LISTS, COMMA A, COMMA B, BUFFER<A> matrix COMMA int32_t matrixOffset, matrix COMMA matrixOffset, BUFFER<B> bias COMMA int32_t biasOffset, bias COMMA biasOffset, \
        return MULTIPLIED(matrix COMMA matrixOffset);, \
        return MULTIPLIED_AND_ADDED(matrix COMMA matrixOffset, bias COMMA biasOffset);)

PRODUCTS_IN_RAW(RWByteAddressBuffer, __hasWritableProducts)
PRODUCTS_IN_RAW(ByteAddressBuffer, __hasProducts)
PRODUCTS_IN_LISTS(RWStructuredBuffer)
PRODUCTS_IN_LISTS(StructuredBuffer)
PRODUCTS(WITH_POINTERS, , , void* matrixPtr, matrixPtr, void* biasPtr, biasPtr,
    return MULTIPLIED((T*)matrixPtr COMMA 0);,
    return MULTIPLIED_AND_ADDED((T*)matrixPtr COMMA 0, (T*)biasPtr COMMA 0);)

extension<T : NUMBER, let N : int> CoopVec<T, N>
{
#define MEMBER(MARK, NAME, LENGTH, PARAMETERS) [mutating] MARK [require(cooperative_vector)] [require(optix_coopvec)] void NAME<U : NUMBER, let LENGTH : int>(PARAMETERS FORM)
#define MEMBERS(BUFFER) \
    MEMBER(, matMulAccumPacked, PackedK, INPUT(PackedK) COMMA constexpr int k COMMA BUFFER matrix COMMA int32_t matrixOffset COMMA KIND matrixInterpretation) \
    { \
        this = this + coopVecMatMulPacked<T, N, PackedK, U>(GIVEN_INPUT, k, matrix, matrixOffset, matrixInterpretation GIVEN_FORM); \
    } \
    MEMBER([ForceInline], matMulAccum, K, INPUT(K) COMMA BUFFER matrix COMMA int32_t matrixOffset COMMA KIND matrixInterpretation) \
    { \
        this = this + coopVecMatMul<T, N, K, U>(GIVEN_INPUT, matrix, matrixOffset, matrixInterpretation GIVEN_FORM); \
    } \
    MEMBER(, matMulAddAccumPacked, PackedK, INPUT(PackedK) COMMA constexpr int k COMMA BUFFER matrix COMMA int32_t matrixOffset COMMA KIND matrixInterpretation COMMA BUFFER bias COMMA int32_t biasOffset COMMA KIND biasInterpretation) \
    { \
        this = this + coopVecMatMulAddPacked<T, N, PackedK, U>(GIVEN_INPUT, k, matrix, matrixOffset, matrixInterpretation, bias, biasOffset, biasInterpretation GIVEN_FORM); \
    } \
    MEMBER([ForceInline], matMulAddAccum, K, INPUT(K) COMMA BUFFER matrix COMMA int32_t matrixOffset COMMA KIND matrixInterpretation COMMA BUFFER bias COMMA int32_t biasOffset COMMA KIND biasInterpretation) \
    { \
        this = this + coopVecMatMulAdd<T, N, K, U>(GIVEN_INPUT, matrix, matrixOffset, matrixInterpretation, bias, biasOffset, biasInterpretation GIVEN_FORM); \
    }

    MEMBERS(RWByteAddressBuffer)
    MEMBERS(ByteAddressBuffer)
}

// Sums in memory.

#define FACTORS CoopVec<T, M> a, CoopVec<T, N> b
#define SUMS_FORM , constexpr uint matrixStride, constexpr CoopVecMatrixLayout memoryLayout, KIND matrixInterpretation
#define GIVEN_SUMS_FORM a, b, matrixInterpretation, memoryLayout, matrixStride

[ForceInline] [require(cooperative_vector)] [require(optix_coopvec)]
void coopVecOuterProductAccumulate<T : NUMBER, let M : int, let N : int>(FACTORS, RWByteAddressBuffer matrix, int32_t matrixOffset SUMS_FORM)
{
    CHECK_MATRIX
    if (__hasOrderedTraining() || (__hasTraining() && memoryLayout == CoopVecMatrixLayout::TrainingOptimal))
        __coopOuterProduct(matrix, matrixOffset, GIVEN_SUMS_FORM);
    else
        __outerProductByLoops(matrix, matrixOffset, GIVEN_SUMS_FORM);
}
TRAINING void coopVecOuterProductAccumulate<T : NUMBER, let M : int, let N : int, A>(FACTORS, RWStructuredBuffer<A> matrix, int32_t matrixOffset SUMS_FORM)
{
    CHECK_MATRIX
    __coopOuterProduct(matrix, matrixOffset, GIVEN_SUMS_FORM);
}
TRAINING void coopVecOuterProductAccumulate<T : NUMBER, let M : int, let N : int, U : NUMBER, let IgnoredBufferSize : int>(FACTORS, __ref groupshared U[IgnoredBufferSize] matrix, int32_t matrixOffset SUMS_FORM)
{
    CHECK_MATRIX
    __coopOuterProductShared(matrix, matrixOffset, GIVEN_SUMS_FORM);
}
TRAINING void coopVecOuterProductAccumulate<T : NUMBER, let M : int, let N : int>(FACTORS, void* matrixPtr SUMS_FORM)
{
    CHECK_MATRIX
    __coopOuterProduct((T*)matrixPtr, 0, GIVEN_SUMS_FORM);
}

[ForceInline] [require(cooperative_vector)] [require(optix_coopvec)]
void coopVecReduceSumAccumulate<T : NUMBER, let N : int>(CoopVec<T, N> v, RWByteAddressBuffer buffer, int32_t offset)
{
    if (__hasTraining())
        __coopReduceSum(buffer, offset, v);
    else
        for (int i = 0; i < N; ++i)
            __addAt<T>(buffer, offset + i * int(sizeof(T)), v[i], sizeof(T));
}
TRAINING void coopVecReduceSumAccumulate<T : NUMBER, let N : int, A>(CoopVec<T, N> v, RWStructuredBuffer<A> buffer, int32_t offset)
{
    __coopReduceSum(buffer, offset, v);
}
TRAINING void coopVecReduceSumAccumulate<T : NUMBER, let N : int, U, let IgnoredBufferSize : int>(CoopVec<T, N> v, __ref groupshared U[IgnoredBufferSize] buffer, int32_t offset)
{
    __coopReduceSumShared(buffer, offset, v);
}
TRAINING void coopVecReduceSumAccumulate<T : NUMBER, let N : int>(CoopVec<T, N> v, void* buffer)
{
    __coopReduceSum((T*)buffer, 0, v);
}
