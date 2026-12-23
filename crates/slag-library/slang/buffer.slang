// Memory: how it is laid out, pointers, buffers, and atomic operations.

#define ALL cpp_cuda_glsl_hlsl_metal_spirv_wgsl_llvm
#define NOT_METAL cpp_cuda_glsl_hlsl_spirv_wgsl_llvm

[sealed] [__magic("layout")] interface IBufferDataLayout {}

[__magic("rules target")] struct DefaultDataLayout : IBufferDataLayout {}
[__magic("rules target")] struct DefaultPushConstantDataLayout : IBufferDataLayout {}
[require(spirv)] [require(glsl)] [__magic("rules std140")] struct Std140DataLayout : IBufferDataLayout {}
[require(spirv)] [require(glsl)] [require(llvm)] [__magic("rules std430")] struct Std430DataLayout : IBufferDataLayout {}
[__magic("rules scalar")] struct ScalarDataLayout : IBufferDataLayout {}
[require(spirv)] [require(llvm)] [require(cpp)] [require(cuda)] [__magic("rules c")] struct CDataLayout : IBufferDataLayout {}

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

typealias LayoutPtr<T, L : IBufferDataLayout> = Ptr<T, Access.ReadWrite, AddressSpace.Device, L>;
typealias ImmutablePtr<T, let addrSpace : AddressSpace = AddressSpace.Device, L : IBufferDataLayout = DefaultDataLayout> = Ptr<T, Access.Immutable, addrSpace, L>;

[__op("ptr_cast")] Ptr<T, A, S, L> __pointerCast<T, let A : Access, let S : AddressSpace, L : IBufferDataLayout, U, let B : Access, let R : AddressSpace, K : IBufferDataLayout>(Ptr<U, B, R, K> value);
[__op("int_to_ptr")] Ptr<T, A, S, L> __pointerFrom<T, let A : Access, let S : AddressSpace, L : IBufferDataLayout>(uint64_t value);
[__op("ptr_to_int")] uint64_t __addressOf<P>(P value);
[__op("ptr_offset")] P __pointerOffset<P, I>(P value, I count);

extension<T, let A : Access, let S : AddressSpace, L : IBufferDataLayout> Ptr<T, A, S, L>
{
    __init(uint64_t val) { this = __pointerFrom<T, A, S, L>(val); }
    __init(int64_t val) { this = __pointerFrom<T, A, S, L>(__cast<uint64_t>(val)); }
    __init<U, let B : Access>(Ptr<U, B, S, L> ptr) { this = __pointerCast<T, A, S, L>(ptr); }
}

extension bool
{
    __implicit_conversion(400)
    __init<T, let A : Access, let S : AddressSpace, L : IBufferDataLayout>(Ptr<T, A, S, L> ptr) { return __addressOf(ptr) != 0; }
}
extension uint64_t
{
    __init<T, let A : Access, let S : AddressSpace, L : IBufferDataLayout>(Ptr<T, A, S, L> ptr) { return __addressOf(ptr); }
}
extension uintptr_t
{
    __init<T, let A : Access, let S : AddressSpace, L : IBufferDataLayout>(Ptr<T, A, S, L> ptr) { return __cast<uintptr_t>(__addressOf(ptr)); }
}
extension intptr_t
{
    __init<T, let A : Access, let S : AddressSpace, L : IBufferDataLayout>(Ptr<T, A, S, L> ptr) { return __cast<intptr_t>(__addressOf(ptr)); }
}
extension int64_t
{
    __init<T, let A : Access, let S : AddressSpace, L : IBufferDataLayout>(Ptr<T, A, S, L> ptr) { return __cast<int64_t>(__addressOf(ptr)); }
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

// The compiler reads the numbers in front of the type: the alignment, and the scope if there is one.
[__op("load")] T loadAligned<let alignment : int, T, let A : Access, let S : AddressSpace, L : IBufferDataLayout>(POINTER ptr);
[__op("store")] void storeAligned<let alignment : int, T, let S : AddressSpace, L : IBufferDataLayout>(Ptr<T, Access.ReadWrite, S, L> ptr, T value);
[require(SPV_KHR_vulkan_memory_model)] [__op("load")] T loadCoherent<let alignment : int, let scope : MemoryScope, T, let A : Access, let S : AddressSpace, L : IBufferDataLayout>(POINTER ptr);
[require(SPV_KHR_vulkan_memory_model)] [__op("store")] void storeCoherent<let alignment : int, let scope : MemoryScope, T, let S : AddressSpace, L : IBufferDataLayout>(Ptr<T, Access.ReadWrite, S, L> ptr, T value);

[__op("ptr_offset")] POINTER operator+ <T, let A : Access, let S : AddressSpace, L : IBufferDataLayout, TInt : __BuiltinIntegerType>(POINTER p, TInt offset);
POINTER operator- <T, let A : Access, let S : AddressSpace, L : IBufferDataLayout, TInt : __BuiltinIntegerType>(POINTER p, TInt offset)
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

struct ConstBufferPointer<T, let alignment : int = 16>
{
    T* _ptr;

    __init(T* val) { _ptr = val; }
    __init(uint64_t val) { _ptr = (T*)val; }
    T get() { return loadAligned<alignment>(_ptr); }
    __subscript(int index) -> T { get { return _ptr[index]; } }
    T* getPtr() { return _ptr; }
    static ConstBufferPointer<T, alignment> fromUInt(uint64_t val) { return ConstBufferPointer<T, alignment>(val); }
    uint64_t toUInt() { return (uint64_t)_ptr; }
    bool isValid() { return _ptr != nullptr; }
}

namespace vk
{
    struct BufferPointer<T, let Alignment : int = 0>
    {
        T* _ptr;

        __init(T* ptr) { _ptr = ptr; }
        __init(uint64_t val) { _ptr = (T*)val; }
        [__place] T* Get() { return _ptr; }
        T* getPtr() { return _ptr; }
    }
    BufferPointer<U, alignment> static_pointer_cast<U, let alignment : int = 0, T, let a : int>(BufferPointer<T, a> src)
    {
        return BufferPointer<U, alignment>((U*)src.getPtr());
    }
    BufferPointer<U, alignment> reinterpret_pointer_cast<U, let alignment : int = 0, T, let a : int>(BufferPointer<T, a> src)
    {
        return BufferPointer<U, alignment>((U*)src.getPtr());
    }
}
extension uint64_t
{
    __init<T, let alignment : int>(vk::BufferPointer<T, alignment> ptr) { return __addressOf(ptr._ptr); }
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
// `KIND` is the capability of the kind of buffer.
#define LOADS(KIND) \
    [require(ALL, KIND)] T Load<TIndex : __BuiltinIntegerType>(TIndex location) { return this[location]; } \
    [require(hlsl, KIND)] T Load<TIndex : __BuiltinIntegerType>(TIndex location, out uint status); \
    int getCount() { return __bufferLength(this); }

[__magic("structured ro")]
struct StructuredBuffer<T, L : IBufferDataLayout = DefaultDataLayout> : IArray<T>
{
    [require(NOT_METAL, structuredbuffer)] DIMENSIONS_AND_COUNT
    LOADS(structuredbuffer)
    __subscript<TIndex : __BuiltinIntegerType>(TIndex index) -> T { [require(ALL, structuredbuffer)] [__op("buf_ptr")] get; }
}

[__magic("structured rw")]
[require(ALL, structuredbuffer_rw)]
struct RWStructuredBuffer<T, L : IBufferDataLayout = DefaultDataLayout> : IRWArray<T>
{
    [require(NOT_METAL, structuredbuffer_rw)] DIMENSIONS_AND_COUNT
    LOADS(structuredbuffer_rw)
    __subscript<TIndex : __BuiltinIntegerType>(TIndex index) -> T { [require(ALL, structuredbuffer_rw)] [__op("buf_ptr")] [nonmutating] ref; }
    [require(hlsl)] [__op("buf_count.1")] uint IncrementCounter();
    [require(hlsl)] [__op("buf_count.-1")] uint DecrementCounter();
}

[__magic("structured ordered")]
[require(ALL, structuredbuffer_rw)]
struct RasterizerOrderedStructuredBuffer<T, L : IBufferDataLayout = DefaultDataLayout> : IRWArray<T>
{
    [require(NOT_METAL, structuredbuffer_rw)] DIMENSIONS_AND_COUNT
    LOADS(structuredbuffer_rw)
    __subscript<TIndex : __BuiltinIntegerType>(TIndex index) -> T { [require(ALL, structuredbuffer_rw)] [__op("buf_ptr")] [nonmutating] ref; }
    [require(hlsl)] [__op("buf_count.1")] uint IncrementCounter();
    [require(hlsl)] [__op("buf_count.-1")] uint DecrementCounter();
}

[__magic("structured append")]
[require(ALL, appendstructuredbuffer)]
struct AppendStructuredBuffer<T, L : IBufferDataLayout = DefaultDataLayout>
{
    [require(NOT_METAL, appendstructuredbuffer)] DIMENSIONS_AND_COUNT
    [__op("buf_append")] void Append(T value);
}

[__magic("structured consume")]
[require(cpp_cuda_glsl_hlsl_spirv_llvm, consumestructuredbuffer)]
struct ConsumeStructuredBuffer<T, L : IBufferDataLayout = DefaultDataLayout>
{
    DIMENSIONS_AND_COUNT
    [__op("buf_consume")] T Consume();
}

// Raw buffers.

#define RAW_LOAD(NAME, TYPE, KIND) \
    [require(ALL, KIND)] [__op("byte_load")] TYPE NAME(uint location); \
    [require(hlsl, KIND)] TYPE NAME(uint location, out uint status); \
    [require(ALL, KIND)] [__op("byte_load")] TYPE NAME##Aligned(uint location); \
    [require(ALL, KIND)] TYPE NAME##Aligned(uint location, uint alignment) { return NAME(location); }

#define RAW_LOADS(KIND) \
    [require(ALL, KIND)] [__op("byte_load")] uint Load(int location); \
    [require(hlsl, KIND)] uint Load(int location, out uint status); \
    RAW_LOAD(Load2, uint2, KIND) \
    RAW_LOAD(Load3, uint3, KIND) \
    RAW_LOAD(Load4, uint4, KIND) \
    [require(ALL, KIND)] [__op("byte_load")] T Load<T>(uint location); \
    [require(ALL, KIND)] [__op("byte_load")] T LoadAligned<T>(uint location); \
    [require(ALL, KIND)] T LoadAligned<T>(uint location, constexpr uint alignment) { return Load<T>(location); }

// What atomic operations need on a word, and on two words together.
#define WORDS cuda_glsl_hlsl_metal_spirv, atomic_glsl_hlsl_cuda_metal
#define TWO_WORDS cuda_glsl_hlsl_spirv, atomic_glsl_hlsl_cuda9_int64

#define RAW_STORE(NAME, TYPE) \
    [require(ALL)] [__op("byte_store")] void NAME(uint address, TYPE value); \
    [require(ALL)] void NAME(uint address, TYPE value, uint alignment) { NAME(address, value); } \
    [require(ALL)] [__op("byte_store")] void NAME##Aligned(uint address, TYPE value);

// An atomic operation on a word, or on two words together where the name ends in 64.
#define RAW_ATOMIC(NAME, OP) \
    [require(WORDS)] void NAME(uint dest, uint value, out uint original_value) { original_value = OP(__at<uint>(dest), value); } \
    [require(WORDS)] void NAME(uint dest, uint value) { OP(__at<uint>(dest), value); } \
    [require(TWO_WORDS)] void NAME##64(uint byteAddress, int64_t value) { OP(__at<int64_t>(byteAddress), value); } \
    [require(TWO_WORDS)] void NAME##64<T : __BuiltinInt64Type>(uint byteAddress, T value, out T outOriginalValue) { outOriginalValue = OP(__at<T>(byteAddress), value); } \
    [require(TWO_WORDS)] uint64_t NAME##U64(uint byteAddress, uint64_t value) { return OP(__at<uint64_t>(byteAddress), value); }

#define RAW_STORES \
    [__op("byte_ptr")] T __at<T>(uint address); \
    [require(ALL)] [__op("byte_store")] void Store(uint address, uint value); \
    RAW_STORE(Store2, uint2) \
    RAW_STORE(Store3, uint3) \
    RAW_STORE(Store4, uint4) \
    [require(ALL)] [__op("byte_store")] void Store<T>(uint address, T value); \
    [require(ALL)] void Store<T>(uint address, T value, constexpr uint alignment) { Store<T>(address, value); } \
    [require(ALL)] [__op("byte_store")] void StoreAligned<T>(uint address, T value); \
    RAW_ATOMIC(InterlockedAdd, __atomicAdd) \
    RAW_ATOMIC(InterlockedAnd, __atomicAnd) \
    RAW_ATOMIC(InterlockedOr, __atomicOr) \
    RAW_ATOMIC(InterlockedXor, __atomicXor) \
    RAW_ATOMIC(InterlockedMin, __atomicMin) \
    RAW_ATOMIC(InterlockedMax, __atomicMax) \
    RAW_ATOMIC(InterlockedExchange, __atomicExchange) \
    [require(cuda_glsl_hlsl_metal_spirv, atomic_glsl_hlsl_nvapi_cuda_metal_float1)] void InterlockedAddF32(uint byteAddress, float valueToAdd, out float originalValue) { originalValue = __atomicAdd(__at<float>(byteAddress), valueToAdd); } \
    [require(cuda_glsl_hlsl_metal_spirv, atomic_glsl_hlsl_nvapi_cuda_metal_float1)] void InterlockedAddF32(uint byteAddress, float valueToAdd) { __atomicAdd(__at<float>(byteAddress), valueToAdd); } \
    [require(cuda, cuda_sm_6_0)] [require(spirv, spvAtomicFloat64AddEXT)] void InterlockedAddF64(uint byteAddress, double valueToAdd, out double originalValue) { originalValue = __atomicAdd(__at<double>(byteAddress), valueToAdd); } \
    [require(TWO_WORDS)] void InterlockedAddI64(uint byteAddress, int64_t valueToAdd, out int64_t originalValue) { originalValue = __atomicAdd(__at<int64_t>(byteAddress), valueToAdd); } \
    [require(TWO_WORDS)] void InterlockedAddI64(uint byteAddress, int64_t valueToAdd) { __atomicAdd(__at<int64_t>(byteAddress), valueToAdd); } \
    [require(WORDS)] void InterlockedCompareExchange(uint dest, uint compare_value, uint value, out uint original_value) { original_value = __atomicCompareExchange(__at<uint>(dest), compare_value, value); } \
    [require(WORDS)] void InterlockedCompareStore(uint dest, uint compare_value, uint value) { __atomicCompareExchange(__at<uint>(dest), compare_value, value); } \
    [require(TWO_WORDS)] void InterlockedCompareExchange64<T : __BuiltinInt64Type>(uint byteAddress, T compareValue, T value, out T outOriginalValue) { outOriginalValue = __atomicCompareExchange(__at<T>(byteAddress), compareValue, value); } \
    [require(TWO_WORDS)] uint64_t InterlockedCompareExchangeU64(uint byteAddress, uint64_t compareValue, uint64_t value) { return __atomicCompareExchange(__at<uint64_t>(byteAddress), compareValue, value); } \
    [require(TWO_WORDS)] void InterlockedCompareExchangeFloatBitwise(uint byteAddress, float compareValue, float value, out float outOriginalValue) { outOriginalValue = asfloat(__atomicCompareExchange(__at<uint>(byteAddress), asuint(compareValue), asuint(value))); } \
    [require(TWO_WORDS)] void InterlockedCompareStoreFloatBitwise(uint byteAddress, float compareValue, float value) { __atomicCompareExchange(__at<uint>(byteAddress), asuint(compareValue), asuint(value)); }

[__magic("bytes ro")] [require(ALL, byteaddressbuffer)]
struct ByteAddressBuffer
{
    [require(NOT_METAL, structuredbuffer)] void GetDimensions(out uint dim) { dim = __bufferLength(this); }
    RAW_LOADS(byteaddressbuffer)
}

[__magic("bytes rw")] [require(byteaddressbuffer_rw)]
struct RWByteAddressBuffer
{
    [require(NOT_METAL)] void GetDimensions(out uint dim) { dim = __bufferLength(this); }
    RAW_LOADS(byteaddressbuffer_rw)
    RAW_STORES
}

[__magic("bytes ordered")] [require(byteaddressbuffer_rw)]
struct RasterizerOrderedByteAddressBuffer
{
    [require(NOT_METAL)] void GetDimensions(out uint dim) { dim = __bufferLength(this); }
    RAW_LOADS(byteaddressbuffer_rw)
    RAW_STORES
}

// Atomic operations.

[sealed] interface IAtomicable {}
[sealed] interface IArithmeticAtomicable : IAtomicable, IArithmetic {}
[sealed] interface IBitAtomicable : IArithmeticAtomicable, IInteger {}

#define ATOMIC(NAME, FUNCTION, OP, BOUND) \
    [__op(OP)] T FUNCTION<T>(__ref T dest, T value); \
    [require(WORDS)] [__op(OP)] void NAME<T : BOUND>(__ref T dest, T value); \
    [require(WORDS)] [__op(OP)] void NAME<T : BOUND>(__ref T dest, T value, out T original_value); \
    [require(WORDS)] void NAME(__ref uint dest, int value) { FUNCTION(dest, __cast<uint>(value)); }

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
[require(WORDS)] [__op("atomic.compare_exchange")] void InterlockedCompareExchange<T : IAtomicable>(__ref T dest, T compare_value, T value, out T original_value);
[require(WORDS)] [__op("atomic.compare_exchange")] void InterlockedCompareStore<T : IAtomicable>(__ref T dest, T compare_value, T value);
void InterlockedCompareExchangeFloatBitwise(__ref float dest, float compare_value, float value, out float original_value);
void InterlockedCompareExchangeFloatBitwise(__ref float dest, float compare_value, float value);
void InterlockedCompareStoreFloatBitwise<T : IAtomicable>(__ref T dest, T compare_value, T value);

// A number that can only be changed as a whole.
// The methods with an order have no definition yet, so using one is an error instead of a weaker order.
#define ATOMIC_METHOD(NAME, OP) \
    [__op(OP)] [__ref] T NAME(T value); \
    [__ref] T NAME(T value, MemoryOrder order);
#define ATOMIC_REDUCE(NAME, METHOD) \
    [require(atomic_reduce)] [__ref] void NAME(T value) { this.METHOD(value); } \
    [require(atomic_reduce)] [__ref] void NAME(T value, MemoryOrder order);

[__magic("atomic")] [require(cuda_glsl_hlsl_metal_spirv_wgsl)]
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
    [require(atomic_reduce)] [__ref] void reduceInc() { this.increment(); }
    [require(atomic_reduce)] [__ref] void reduceInc(MemoryOrder order);
    [require(atomic_reduce)] [__ref] void reduceDec() { this.decrement(); }
    [require(atomic_reduce)] [__ref] void reduceDec(MemoryOrder order);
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
