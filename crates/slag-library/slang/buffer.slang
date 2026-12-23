// Memory: how it is laid out, pointers, buffers, and atomic operations.

interface IBufferDataLayout {}

[__magic("rules target")] struct DefaultDataLayout : IBufferDataLayout {}
[__magic("rules target")] struct DefaultPushConstantDataLayout : IBufferDataLayout {}
[__magic("rules std140")] struct Std140DataLayout : IBufferDataLayout {}
[__magic("rules std430")] struct Std430DataLayout : IBufferDataLayout {}
[__magic("rules scalar")] struct ScalarDataLayout : IBufferDataLayout {}
[__magic("rules c")] struct CDataLayout : IBufferDataLayout {}

// Pointers.

enum Access : uint64_t
{
    ReadWrite = 0,
    Read = 1,
    Immutable = 2,
}

enum AddressSpace : uint64_t
{
    GroupShared = 3,
    VaryingInput = 6,
    Device = 0x100000001ULL,
}

enum MemoryOrder
{
    Relaxed = 0,
    Acquire = 1,
    Release = 2,
    AcquireRelease = 3,
    SeqCst = 4,
}

enum MemoryScope : int32_t
{
    CrossDevice = 0,
    Device = 1,
    Workgroup = 2,
    Subgroup = 3,
    Invocation = 4,
    QueueFamily = 5,
}

[__magic("ptr")]
struct Ptr<T, let access : Access = Access.ReadWrite, let addrSpace : AddressSpace = AddressSpace.Device, L : IBufferDataLayout = DefaultDataLayout>
{
}

typealias ImmutablePtr<T, let addrSpace : AddressSpace = AddressSpace.Device, L : IBufferDataLayout = DefaultDataLayout> = Ptr<T, Access.Immutable, addrSpace, L>;

[__op("ptr_cast")] Ptr<T, A, S, L> __pointerCast<T, let A : Access, let S : AddressSpace, L : IBufferDataLayout, U, let B : Access, let R : AddressSpace, K : IBufferDataLayout>(Ptr<U, B, R, K> value);
[__op("int_to_ptr")] Ptr<T, A, S, L> __pointerFrom<T, let A : Access, let S : AddressSpace, L : IBufferDataLayout>(uint64_t value);
[__op("ptr_to_int")] uint64_t __addressOf<P>(P value);
[__op("ptr_offset")] P __pointerOffset<P, I>(P value, I count);

extension<T, let A : Access, let S : AddressSpace, L : IBufferDataLayout> Ptr<T, A, S, L>
{
    __init(uint64_t val) { this = __pointerFrom<T, A, S, L>(val); }
    __init(int64_t val) { this = __pointerFrom<T, A, S, L>(__cast<uint64_t>(val)); }
    __init<U, let B : Access, let R : AddressSpace, K : IBufferDataLayout>(Ptr<U, B, R, K> ptr) { this = __pointerCast<T, A, S, L>(ptr); }
}

#define POINTER Ptr<T, A, S, L>
#define COMPARE(OP) \
    bool operator OP <T, let A : Access, let S : AddressSpace, L : IBufferDataLayout>(POINTER p1, POINTER p2) \
    { \
        return __addressOf(p1) OP __addressOf(p2); \
    }

COMPARE(==)
COMPARE(!=)
COMPARE(<)
COMPARE(<=)
COMPARE(>)
COMPARE(>=)

POINTER operator+ <T, TInt : __BuiltinIntegerType, let A : Access, let S : AddressSpace, L : IBufferDataLayout>(POINTER p, TInt offset)
{
    return __pointerOffset(p, offset);
}
POINTER operator- <T, TInt : __BuiltinIntegerType, let A : Access, let S : AddressSpace, L : IBufferDataLayout>(POINTER p, TInt offset)
{
    return __pointerOffset(p, -__cast<int64_t>(offset));
}
__prefix POINTER operator++ <T, let A : Access, let S : AddressSpace, L : IBufferDataLayout>(inout POINTER p)
{
    p = __pointerOffset(p, 1);
    return p;
}
__prefix POINTER operator-- <T, let A : Access, let S : AddressSpace, L : IBufferDataLayout>(inout POINTER p)
{
    p = __pointerOffset(p, -1);
    return p;
}
__postfix POINTER operator++ <T, let A : Access, let S : AddressSpace, L : IBufferDataLayout>(inout POINTER p)
{
    POINTER before = p;
    p = __pointerOffset(p, 1);
    return before;
}
__postfix POINTER operator-- <T, let A : Access, let S : AddressSpace, L : IBufferDataLayout>(inout POINTER p)
{
    POINTER before = p;
    p = __pointerOffset(p, -1);
    return before;
}

// Parameters.

[__magic("cbuffer")]
struct ConstantBuffer<T, L : IBufferDataLayout = DefaultDataLayout> {}

[__magic("tbuffer")]
struct TextureBuffer<T> {}

[__magic("block")]
struct ParameterBlock<T> {}

// Structured buffers.
//
// The instruction of an accessor may give the address of an element instead of its value.
// So only the parts of an element that a program uses are read.

[__op("buf_len")] uint __bufferLength<B>(B buffer);
[__op("buf_stride")] uint __bufferStride<B>(B buffer);

#define DIMENSIONS_AND_COUNT \
    void GetDimensions(out uint numStructs, out uint stride) \
    { \
        numStructs = __bufferLength(this); \
        stride = __bufferStride(this); \
    }
#define LOADS \
    T Load<TIndex : __BuiltinIntegerType>(TIndex location) { return this[location]; } \
    T Load<TIndex : __BuiltinIntegerType>(TIndex location, out uint status); \
    int getCount() { return __bufferLength(this); }

[__magic("structured ro")]
struct StructuredBuffer<T, L : IBufferDataLayout = DefaultDataLayout> : IArray<T>
{
    DIMENSIONS_AND_COUNT
    LOADS
    __subscript<TIndex : __BuiltinIntegerType>(TIndex index) -> T { [__op("buf_ptr")] get; }
}

[__magic("structured rw")]
struct RWStructuredBuffer<T, L : IBufferDataLayout = DefaultDataLayout> : IRWArray<T>
{
    DIMENSIONS_AND_COUNT
    LOADS
    __subscript<TIndex : __BuiltinIntegerType>(TIndex index) -> T { [__op("buf_ptr")] ref; }
    [__op("buf_count.1")] uint IncrementCounter();
    [__op("buf_count.-1")] uint DecrementCounter();
}

[__magic("structured ordered")]
struct RasterizerOrderedStructuredBuffer<T, L : IBufferDataLayout = DefaultDataLayout> : IRWArray<T>
{
    DIMENSIONS_AND_COUNT
    LOADS
    __subscript<TIndex : __BuiltinIntegerType>(TIndex index) -> T { [__op("buf_ptr")] ref; }
    [__op("buf_count.1")] uint IncrementCounter();
    [__op("buf_count.-1")] uint DecrementCounter();
}

[__magic("structured append")]
struct AppendStructuredBuffer<T, L : IBufferDataLayout = DefaultDataLayout>
{
    DIMENSIONS_AND_COUNT
    [__op("buf_append")] void Append(T value);
}

[__magic("structured consume")]
struct ConsumeStructuredBuffer<T, L : IBufferDataLayout = DefaultDataLayout>
{
    DIMENSIONS_AND_COUNT
    [__op("buf_consume")] T Consume();
}

// Raw buffers.

#define RAW_LOAD(NAME, TYPE) \
    [__op("byte_load")] TYPE NAME(uint location); \
    TYPE NAME(uint location, out uint status); \
    [__op("byte_load")] TYPE NAME##Aligned(uint location); \
    TYPE NAME##Aligned(uint location, uint alignment) { return NAME(location); }

#define RAW_LOADS \
    void GetDimensions(out uint dim) { dim = __bufferLength(this); } \
    [__op("byte_load")] uint Load(int location); \
    uint Load(int location, out uint status); \
    RAW_LOAD(Load2, uint2) \
    RAW_LOAD(Load3, uint3) \
    RAW_LOAD(Load4, uint4) \
    [__op("byte_load")] T Load<T>(uint location); \
    [__op("byte_load")] T LoadAligned<T>(uint location); \
    T LoadAligned<T>(uint location, uint alignment) { return Load<T>(location); }

#define RAW_STORE(NAME, TYPE) \
    [__op("byte_store")] void NAME(uint address, TYPE value); \
    void NAME(uint address, TYPE value, uint alignment) { NAME(address, value); } \
    [__op("byte_store")] void NAME##Aligned(uint address, TYPE value);

// An atomic operation on a word, or on two words together where the name ends in 64.
#define RAW_ATOMIC(NAME, OP) \
    void NAME(uint dest, uint value, out uint original_value) { original_value = OP(__at<uint>(dest), value); } \
    void NAME(uint dest, uint value) { OP(__at<uint>(dest), value); } \
    void NAME##64(uint byteAddress, int64_t value) { OP(__at<int64_t>(byteAddress), value); } \
    void NAME##64<T : __BuiltinInt64Type>(uint byteAddress, T value, out T outOriginalValue) { outOriginalValue = OP(__at<T>(byteAddress), value); } \
    uint64_t NAME##U64(uint byteAddress, uint64_t value) { return OP(__at<uint64_t>(byteAddress), value); }

#define RAW_STORES \
    [__op("byte_ptr")] T __at<T>(uint address); \
    [__op("byte_store")] void Store(uint address, uint value); \
    RAW_STORE(Store2, uint2) \
    RAW_STORE(Store3, uint3) \
    RAW_STORE(Store4, uint4) \
    [__op("byte_store")] void Store<T>(uint address, T value); \
    void Store<T>(uint address, T value, uint alignment) { Store<T>(address, value); } \
    [__op("byte_store")] void StoreAligned<T>(uint address, T value); \
    RAW_ATOMIC(InterlockedAdd, __atomicAdd) \
    RAW_ATOMIC(InterlockedAnd, __atomicAnd) \
    RAW_ATOMIC(InterlockedOr, __atomicOr) \
    RAW_ATOMIC(InterlockedXor, __atomicXor) \
    RAW_ATOMIC(InterlockedMin, __atomicMin) \
    RAW_ATOMIC(InterlockedMax, __atomicMax) \
    RAW_ATOMIC(InterlockedExchange, __atomicExchange) \
    void InterlockedAddF32(uint byteAddress, float valueToAdd, out float originalValue) { originalValue = __atomicAdd(__at<float>(byteAddress), valueToAdd); } \
    void InterlockedAddF32(uint byteAddress, float valueToAdd) { __atomicAdd(__at<float>(byteAddress), valueToAdd); } \
    void InterlockedAddF64(uint byteAddress, double valueToAdd, out double originalValue) { originalValue = __atomicAdd(__at<double>(byteAddress), valueToAdd); } \
    void InterlockedAddI64(uint byteAddress, int64_t valueToAdd, out int64_t originalValue) { originalValue = __atomicAdd(__at<int64_t>(byteAddress), valueToAdd); } \
    void InterlockedAddI64(uint byteAddress, int64_t valueToAdd) { __atomicAdd(__at<int64_t>(byteAddress), valueToAdd); } \
    void InterlockedCompareExchange(uint dest, uint compare_value, uint value, out uint original_value) { original_value = __atomicCompareExchange(__at<uint>(dest), compare_value, value); } \
    void InterlockedCompareStore(uint dest, uint compare_value, uint value) { __atomicCompareExchange(__at<uint>(dest), compare_value, value); } \
    void InterlockedCompareExchange64<T : __BuiltinInt64Type>(uint byteAddress, T compareValue, T value, out T outOriginalValue) { outOriginalValue = __atomicCompareExchange(__at<T>(byteAddress), compareValue, value); } \
    uint64_t InterlockedCompareExchangeU64(uint byteAddress, uint64_t compareValue, uint64_t value) { return __atomicCompareExchange(__at<uint64_t>(byteAddress), compareValue, value); } \
    void InterlockedCompareExchangeFloatBitwise(uint byteAddress, float compareValue, float value, out float outOriginalValue) { outOriginalValue = asfloat(__atomicCompareExchange(__at<uint>(byteAddress), asuint(compareValue), asuint(value))); } \
    void InterlockedCompareStoreFloatBitwise(uint byteAddress, float compareValue, float value) { __atomicCompareExchange(__at<uint>(byteAddress), asuint(compareValue), asuint(value)); }

[__magic("bytes ro")]
struct ByteAddressBuffer
{
    RAW_LOADS
}

[__magic("bytes rw")]
struct RWByteAddressBuffer
{
    RAW_LOADS
    RAW_STORES
}

[__magic("bytes ordered")]
struct RasterizerOrderedByteAddressBuffer
{
    RAW_LOADS
    RAW_STORES
}

// Atomic operations.

interface IAtomicable {}
interface IArithmeticAtomicable : IAtomicable, IArithmetic {}
interface IBitAtomicable : IArithmeticAtomicable, IInteger {}

#define ATOMIC(NAME, FUNCTION, OP, BOUND) \
    [__op(OP)] T FUNCTION<T>(__ref T dest, T value); \
    [__op(OP)] void NAME<T : BOUND>(__ref T dest, T value); \
    [__op(OP)] void NAME<T : BOUND>(__ref T dest, T value, out T original_value); \
    void NAME(__ref uint dest, int value) { FUNCTION(dest, __cast<uint>(value)); }

ATOMIC(InterlockedAdd, __atomicAdd, "atomic.add", IArithmeticAtomicable)
ATOMIC(InterlockedAnd, __atomicAnd, "atomic.and", IArithmeticAtomicable)
ATOMIC(InterlockedOr, __atomicOr, "atomic.or", IArithmeticAtomicable)
ATOMIC(InterlockedXor, __atomicXor, "atomic.xor", IArithmeticAtomicable)
ATOMIC(InterlockedMax, __atomicMax, "atomic.max", IArithmeticAtomicable)
ATOMIC(InterlockedMin, __atomicMin, "atomic.min", IArithmeticAtomicable)
ATOMIC(InterlockedExchange, __atomicExchange, "atomic.exchange", IAtomicable)

[__op("atomic.sub")] T __atomicSub<T>(__ref T dest, T value);
[__op("atomic.load")] T __atomicLoad<T>(__ref T dest);
[__op("atomic.store")] void __atomicStore<T>(__ref T dest, T value);
[__op("atomic.compare_exchange")] T __atomicCompareExchange<T>(__ref T dest, T compare_value, T value);
[__op("atomic.compare_exchange")] void InterlockedCompareExchange<T : IAtomicable>(__ref T dest, T compare_value, T value, out T original_value);
[__op("atomic.compare_exchange")] void InterlockedCompareStore<T : IAtomicable>(__ref T dest, T compare_value, T value);
void InterlockedCompareExchangeFloatBitwise(__ref float dest, float compare_value, float value, out float original_value);
void InterlockedCompareExchangeFloatBitwise(__ref float dest, float compare_value, float value);
void InterlockedCompareStoreFloatBitwise<T : IAtomicable>(__ref T dest, T compare_value, T value);

// A number that can only be changed as a whole.
// The methods with an order have no definition yet, so using one is an error instead of a weaker order.
#define ATOMIC_METHOD(NAME, OP) \
    [__op(OP)] [__ref] T NAME(T value); \
    [__ref] T NAME(T value, MemoryOrder order);
#define ATOMIC_REDUCE(NAME, METHOD) \
    [__ref] void NAME(T value) { this.METHOD(value); } \
    [__ref] void NAME(T value, MemoryOrder order);

[__magic("atomic")]
struct Atomic<T : IAtomicable>
{
    [__op("atomic.load")] [constref] T load();
    [constref] T load(MemoryOrder order);
    [__op("atomic.store")] [__ref] void store(T newValue);
    [__ref] void store(T newValue, MemoryOrder order);
    ATOMIC_METHOD(exchange, "atomic.exchange")
    [__op("atomic.compare_exchange")] [__ref] T compareExchange(T compareValue, T newValue);
    [__ref] T compareExchange(T compareValue, T newValue, MemoryOrder successOrder, MemoryOrder failOrder = MemoryOrder.Relaxed);
}

extension<T : IArithmeticAtomicable> Atomic<T>
{
    ATOMIC_METHOD(add, "atomic.add")
    ATOMIC_METHOD(sub, "atomic.sub")
    ATOMIC_METHOD(max, "atomic.max")
    ATOMIC_METHOD(min, "atomic.min")
    ATOMIC_REDUCE(reduceAdd, add)
    ATOMIC_REDUCE(reduceSub, sub)
    ATOMIC_REDUCE(reduceMax, max)
    ATOMIC_REDUCE(reduceMin, min)
}

extension<T : IBitAtomicable> Atomic<T>
{
    ATOMIC_METHOD(and, "atomic.and")
    ATOMIC_METHOD(or, "atomic.or")
    ATOMIC_METHOD(xor, "atomic.xor")
    ATOMIC_REDUCE(reduceAnd, and)
    ATOMIC_REDUCE(reduceOr, or)
    ATOMIC_REDUCE(reduceXor, xor)
    [__ref] T increment() { return this.add(__cast<T>(1)); }
    [__ref] T increment(MemoryOrder order);
    [__ref] T decrement() { return this.sub(__cast<T>(1)); }
    [__ref] T decrement(MemoryOrder order);
    [__ref] void reduceInc() { this.increment(); }
    [__ref] void reduceInc(MemoryOrder order);
    [__ref] void reduceDec() { this.decrement(); }
    [__ref] void reduceDec(MemoryOrder order);
}

T operator+= <T : IArithmeticAtomicable>(__ref Atomic<T> v, T value) { return v.add(value) + value; }
T operator-= <T : IArithmeticAtomicable>(__ref Atomic<T> v, T value) { return v.sub(value) - value; }
T operator&= <T : IBitAtomicable>(__ref Atomic<T> v, T value) { return v.and(value) & value; }
T operator|= <T : IBitAtomicable>(__ref Atomic<T> v, T value) { return v.or(value) | value; }
T operator^= <T : IBitAtomicable>(__ref Atomic<T> v, T value) { return v.xor(value) ^ value; }
__prefix T operator++ <T : IBitAtomicable>(__ref Atomic<T> v) { return v.increment() + __cast<T>(1); }
__postfix T operator++ <T : IBitAtomicable>(__ref Atomic<T> v) { return v.increment(); }
__prefix T operator-- <T : IBitAtomicable>(__ref Atomic<T> v) { return v.decrement() - __cast<T>(1); }
__postfix T operator-- <T : IBitAtomicable>(__ref Atomic<T> v) { return v.decrement(); }
