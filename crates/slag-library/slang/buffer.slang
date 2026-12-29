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
// For a `cbuffer` in a GLSL file: `std140` where the target has it, whatever the host asks for, and what the target does by itself elsewhere.
[__magic("rules glsl")] struct __GlslDataLayout : IBufferDataLayout {}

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

// Parameters.

[__magic("cbuffer")]
struct ConstantBuffer<T, L : IBufferDataLayout = DefaultDataLayout> {}

[__magic("tbuffer")]
struct TextureBuffer<T> {}

[__magic("block")]
struct ParameterBlock<T> {}

// Memory that a `buffer` block of GLSL declares. The program changes it like a variable.
[__magic("storage")]
struct GLSLShaderStorageBuffer<T, L : IBufferDataLayout = DefaultDataLayout> {}
// How many elements the host gave the array at the end of a block, which has no length of its own.
[__magic("open_length")] int __openLength<B>(B block)
{
    return __bufferLength(block);
}

// Structured buffers.
//
// The instruction of an accessor may give the address of an element instead of its value.
// So only the parts of an element that a program uses are read.

[__op("buf_len")] uint __bufferLength<B>(B buffer);
[__op("buf_load_status")] T __loadWithStatus<T, B>(B buffer, uint index, out uint status);
[__op("buf_stride")] uint __bufferStride<B>(B buffer);

#define DIMENSIONS_AND_COUNT \
    void GetDimensions(out uint numStructs, out uint stride) \
    { \
        numStructs = __bufferLength(this); \
        stride = __bufferStride(this); \
    }
// `KIND` is the capability of the kind of buffer.
#define LOAD(KIND) \
    [require(ALL, KIND)] T Load<TIndex : __BuiltinIntegerType>(TIndex location) { return this[location]; } \
    [require(hlsl, KIND)] T Load<TIndex : __BuiltinIntegerType>(TIndex location, out uint status) { return __loadWithStatus<T>(this, __intCast<uint>(location), status); }
#define LOADS(KIND) \
    LOAD(KIND) \
    int getCount() { return __bufferLength(this); }

[__magic("structured ro")]
struct StructuredBuffer<T, L : IBufferDataLayout = DefaultDataLayout> : IArray<T>
{
    [require(NOT_METAL, structuredbuffer)] DIMENSIONS_AND_COUNT
    LOADS(structuredbuffer)
    __subscript<TIndex : __BuiltinIntegerType>(TIndex index) -> T { [require(ALL, structuredbuffer)] [__op("buf_ptr")] get; }
}

// The same without a length, which some targets have to store beside the buffer. On a CPU `bare` leaves only an address.
[__magic("structured ro bare")]
struct __UnsizedStructuredBuffer<T, L : IBufferDataLayout = DefaultDataLayout>
{
    __implicit_conversion(1) [__magic("same_value")] __init(StructuredBuffer<T, L> buffer);
    LOAD(structuredbuffer)
    __subscript<TIndex : __BuiltinIntegerType>(TIndex index) -> T { [require(ALL, structuredbuffer)] [__op("buf_ptr")] get; }
}
typealias __SizedStructuredBuffer<T, L : IBufferDataLayout = DefaultDataLayout> = StructuredBuffer<T, L>;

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

[__magic("structured rw bare")] [require(ALL, structuredbuffer_rw)]
struct __UnsizedRWStructuredBuffer<T, L : IBufferDataLayout = DefaultDataLayout>
{
    __implicit_conversion(1) [__magic("same_value")] __init(RWStructuredBuffer<T, L> buffer);
    LOAD(structuredbuffer_rw)
    __subscript<TIndex : __BuiltinIntegerType>(TIndex index) -> T { [require(ALL, structuredbuffer_rw)] [__op("buf_ptr")] [nonmutating] ref; }
    [require(hlsl)] [__op("buf_count.1")] uint IncrementCounter();
    [require(hlsl)] [__op("buf_count.-1")] uint DecrementCounter();
}
typealias __SizedRWStructuredBuffer<T, L : IBufferDataLayout = DefaultDataLayout> = RWStructuredBuffer<T, L>;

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

// The memory of a buffer, or of one element, as a pointer. slag has no code for these, but upstream's modules name them.
[require(cpp_cuda_spirv, structuredbuffer)] LayoutPtr<T[], L> __getStructuredBufferPtr<T, L : IBufferDataLayout>(StructuredBuffer<T, L> buffer);
[require(cpp_cuda_spirv, structuredbuffer)] LayoutPtr<T[], L> __getStructuredBufferPtr<T, L : IBufferDataLayout>(RWStructuredBuffer<T, L> buffer);
[require(spirv, structuredbuffer)] LayoutPtr<T, L> __getStructuredBufferElementPtr<T, L : IBufferDataLayout>(StructuredBuffer<T, L> buffer, uint element);
[require(spirv, structuredbuffer)] LayoutPtr<T, L> __getStructuredBufferElementPtr<T, L : IBufferDataLayout>(RWStructuredBuffer<T, L> buffer, uint element);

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
    [require(hlsl, KIND)] [__op("buf_load_status")] TYPE NAME(uint location, out uint status); \
    [require(ALL, KIND)] [__op("byte_load")] TYPE NAME##Aligned(uint location); \
    [require(ALL, KIND)] TYPE NAME##Aligned(uint location, uint alignment) { return NAME(location); }

#define RAW_LOADS(KIND) \
    [require(ALL, KIND)] [__op("byte_load")] uint Load(int location); \
    [require(hlsl, KIND)] [__op("buf_load_status")] uint Load(int location, out uint status); \
    RAW_LOAD(Load2, uint2, KIND) \
    RAW_LOAD(Load3, uint3, KIND) \
    RAW_LOAD(Load4, uint4, KIND) \
    [require(ALL, KIND)] [__op("byte_load")] T Load<T>(uint location); \
    [require(ALL, KIND)] [__op("byte_load")] T LoadAligned<T>(uint location); \
    [require(ALL, KIND)] [__magic("aligned")] T LoadAligned<T>(uint location, constexpr uint alignment) { return Load<T>(location); }

// What atomic operations need on a word, and on two words together.
#define WORDS cuda_glsl_hlsl_metal_spirv, atomic_glsl_hlsl_cuda_metal
#define TWO_WORDS cuda_glsl_hlsl_spirv, atomic_glsl_hlsl_cuda9_int64

#define RAW_STORE(NAME, TYPE) \
    [require(ALL)] [__op("byte_store")] void NAME(uint address, TYPE value); \
    [require(ALL)] void NAME(uint address, TYPE value, uint alignment) { NAME(address, value); } \
    [require(ALL)] [__op("byte_store")] void NAME##Aligned(uint address, TYPE value);

// An atomic operation on a word.
#define RAW_ATOMIC(NAME, OP) \
    [require(WORDS)] void NAME(uint dest, uint value, out uint original_value) { original_value = OP(__at<uint>(dest), value); } \
    [require(WORDS)] void NAME(uint dest, uint value) { OP(__at<uint>(dest), value); }
// The same on two words together.
#define WIDE_ATOMIC(NAME, OP) \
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
    [require(ALL)] [__magic("aligned")] void Store<T>(uint address, T value, constexpr uint alignment) { Store<T>(address, value); } \
    [require(ALL)] [__op("byte_store")] void StoreAligned<T>(uint address, T value); \
    RAW_ATOMIC(InterlockedAdd, __atomic_add) \
    RAW_ATOMIC(InterlockedAnd, __atomic_and) \
    RAW_ATOMIC(InterlockedOr, __atomic_or) \
    RAW_ATOMIC(InterlockedXor, __atomic_xor) \
    RAW_ATOMIC(InterlockedMin, __atomic_min) \
    RAW_ATOMIC(InterlockedMax, __atomic_max) \
    RAW_ATOMIC(InterlockedExchange, __atomic_exchange) \
    [require(WORDS)] void InterlockedCompareExchange(uint dest, uint compare_value, uint value, out uint original_value) { original_value = __atomic_compare_exchange(__at<uint>(dest), compare_value, value); } \
    [require(WORDS)] void InterlockedCompareStore(uint dest, uint compare_value, uint value) { __atomic_compare_exchange(__at<uint>(dest), compare_value, value); }
// Ordered buffers have none of these.
#define WIDE_ATOMICS \
    WIDE_ATOMIC(InterlockedAdd, __atomic_add) \
    WIDE_ATOMIC(InterlockedAnd, __atomic_and) \
    WIDE_ATOMIC(InterlockedOr, __atomic_or) \
    WIDE_ATOMIC(InterlockedXor, __atomic_xor) \
    WIDE_ATOMIC(InterlockedMin, __atomic_min) \
    WIDE_ATOMIC(InterlockedMax, __atomic_max) \
    WIDE_ATOMIC(InterlockedExchange, __atomic_exchange) \
    [require(cuda_glsl_hlsl_metal_spirv, atomic_glsl_hlsl_nvapi_cuda_metal_float1)] void InterlockedAddF32(uint byteAddress, float valueToAdd, out float originalValue) { originalValue = __atomic_add(__at<float>(byteAddress), valueToAdd); } \
    [require(cuda_glsl_hlsl_metal_spirv, atomic_glsl_hlsl_nvapi_cuda_metal_float1)] void InterlockedAddF32(uint byteAddress, float valueToAdd) { __atomic_add(__at<float>(byteAddress), valueToAdd); } \
    [require(cuda, cuda_sm_6_0)] [require(spirv, spvAtomicFloat64AddEXT)] void InterlockedAddF64(uint byteAddress, double valueToAdd, out double originalValue) { originalValue = __atomic_add(__at<double>(byteAddress), valueToAdd); } \
    [require(TWO_WORDS)] void InterlockedAddI64(uint byteAddress, int64_t valueToAdd, out int64_t originalValue) { originalValue = __atomic_add(__at<int64_t>(byteAddress), valueToAdd); } \
    [require(TWO_WORDS)] void InterlockedAddI64(uint byteAddress, int64_t valueToAdd) { __atomic_add(__at<int64_t>(byteAddress), valueToAdd); } \
    [require(TWO_WORDS)] void InterlockedCompareExchange64<T : __BuiltinInt64Type>(uint byteAddress, T compareValue, T value, out T outOriginalValue) { outOriginalValue = __atomic_compare_exchange(__at<T>(byteAddress), compareValue, value); } \
    [require(TWO_WORDS)] void InterlockedCompareExchangeU64(uint byteAddress, uint64_t compareValue, uint64_t value, out uint64_t outOriginalValue) { outOriginalValue = __atomic_compare_exchange(__at<uint64_t>(byteAddress), compareValue, value); } \
    [require(TWO_WORDS)] void InterlockedCompareStore64<T : __BuiltinInt64Type>(uint byteAddress, T compareValue, T value) { __atomic_compare_exchange(__at<T>(byteAddress), compareValue, value); } \
    [require(TWO_WORDS)] void InterlockedExchangeFloat(uint byteAddress, float value, out float outOriginalValue) { outOriginalValue = __atomic_exchange(__at<float>(byteAddress), value); } \
    [require(cuda_hlsl_spirv)] uint _NvInterlockedAddFp16x2(uint byteAddress, uint fp16x2Value) { return bit_cast<uint>(__atomic_add(__at<half2>(byteAddress), bit_cast<half2>(fp16x2Value))); } \
    [require(cuda_hlsl_spirv, sm_5_0)] void InterlockedAddF16(uint byteAddress, half value, out half originalValue) { originalValue = __atomic_add(__at<half>(byteAddress), value); } \
    [require(cuda_hlsl_spirv, sm_5_0)] void InterlockedAddF16Emulated(uint byteAddress, half value, out half originalValue) \
    { \
        if ((byteAddress & 2) == 0) \
            originalValue = __atomic_add(__at<half2>(byteAddress), half2(value, 0)).x; \
        else \
            originalValue = __atomic_add(__at<half2>(byteAddress & ~3u), half2(0, value)).y; \
    } \
    [require(TWO_WORDS)] void InterlockedCompareExchangeFloatBitwise(uint byteAddress, float compareValue, float value, out float outOriginalValue) { outOriginalValue = asfloat(__atomic_compare_exchange(__at<uint>(byteAddress), asuint(compareValue), asuint(value))); } \
    [require(TWO_WORDS)] void InterlockedCompareStoreFloatBitwise(uint byteAddress, float compareValue, float value) { __atomic_compare_exchange(__at<uint>(byteAddress), asuint(compareValue), asuint(value)); }

[__magic("bytes ro")] [require(ALL, byteaddressbuffer)]
struct ByteAddressBuffer
{
    [require(NOT_METAL, structuredbuffer)] void GetDimensions(out uint dim) { dim = __bufferLength(this); }
    RAW_LOADS(byteaddressbuffer)
}

[__magic("bytes ro bare")] [require(ALL, byteaddressbuffer)]
struct __UnsizedByteAddressBuffer
{
    __implicit_conversion(1) [__magic("same_value")] __init(ByteAddressBuffer buffer);
    RAW_LOADS(byteaddressbuffer)
}
typealias __SizedByteAddressBuffer = ByteAddressBuffer;

[__magic("bytes rw")] [require(byteaddressbuffer_rw)]
struct RWByteAddressBuffer
{
    [require(NOT_METAL)] void GetDimensions(out uint dim) { dim = __bufferLength(this); }
    RAW_LOADS(byteaddressbuffer_rw)
    RAW_STORES
    WIDE_ATOMICS
}

[__magic("bytes rw bare")] [require(byteaddressbuffer_rw)]
struct __UnsizedRWByteAddressBuffer
{
    __implicit_conversion(1) [__magic("same_value")] __init(RWByteAddressBuffer buffer);
    RAW_LOADS(byteaddressbuffer_rw)
    RAW_STORES
    WIDE_ATOMICS
}
typealias __SizedRWByteAddressBuffer = RWByteAddressBuffer;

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

// Every atomic operation. All others are made of these.
#define ORDER MemoryOrder order = MemoryOrder.Relaxed
#define ATOMIC(NAME, OP) [__op(OP)] T NAME<T>(__ref T val, T value, ORDER);

ATOMIC(__atomic_exchange, "atomic.exchange")
ATOMIC(__atomic_add, "atomic.add")
ATOMIC(__atomic_sub, "atomic.sub")
ATOMIC(__atomic_max, "atomic.max")
ATOMIC(__atomic_min, "atomic.min")
ATOMIC(__atomic_and, "atomic.and")
ATOMIC(__atomic_or, "atomic.or")
ATOMIC(__atomic_xor, "atomic.xor")
[__op("atomic.compare_exchange")] T __atomic_compare_exchange<T>(__ref T val, T compareValue, T newValue, MemoryOrder successOrder = MemoryOrder.Relaxed, MemoryOrder failOrder = MemoryOrder.Relaxed);
T __atomic_increment<T>(__ref T val, ORDER) { return __atomic_add(val, __cast<T>(1), order); }
T __atomic_decrement<T>(__ref T val, ORDER) { return __atomic_sub(val, __cast<T>(1), order); }

#define REDUCE(NAME, OP) [require(atomic_reduce)] [__op(OP)] void NAME<T>(__ref T val, T value, ORDER);

REDUCE(__atomic_reduce_add, "atomic.add")
REDUCE(__atomic_reduce_sub, "atomic.sub")
REDUCE(__atomic_reduce_min, "atomic.min")
REDUCE(__atomic_reduce_max, "atomic.max")
REDUCE(__atomic_reduce_and, "atomic.and")
REDUCE(__atomic_reduce_or, "atomic.or")
REDUCE(__atomic_reduce_xor, "atomic.xor")
[require(atomic_reduce)] void __atomic_reduce_inc<T>(__ref T val, ORDER) { __atomic_increment(val, order); }
[require(atomic_reduce)] void __atomic_reduce_dec<T>(__ref T val, ORDER) { __atomic_decrement(val, order); }

#define INTERLOCKED(NAME, OP, BOUND) \
    [require(WORDS)] [__op(OP)] void NAME<T : BOUND>(__ref T dest, T value); \
    [require(WORDS)] [__op(OP)] void NAME<T : BOUND>(__ref T dest, T value, out T original_value); \
    [require(WORDS)] [__op(OP)] void NAME(__ref uint dest, int value);

INTERLOCKED(InterlockedAdd, "atomic.add", IArithmeticAtomicable)
INTERLOCKED(InterlockedAnd, "atomic.and", IArithmeticAtomicable)
INTERLOCKED(InterlockedOr, "atomic.or", IArithmeticAtomicable)
INTERLOCKED(InterlockedXor, "atomic.xor", IArithmeticAtomicable)
INTERLOCKED(InterlockedMax, "atomic.max", IArithmeticAtomicable)
INTERLOCKED(InterlockedMin, "atomic.min", IArithmeticAtomicable)
INTERLOCKED(InterlockedExchange, "atomic.exchange", IAtomicable)

[require(WORDS)] [__op("atomic.compare_exchange")] void InterlockedCompareExchange<T : IAtomicable>(__ref T dest, T compare_value, T value, out T original_value);
[require(WORDS)] [__op("atomic.compare_exchange")] void InterlockedCompareStore<T : IAtomicable>(__ref T dest, T compare_value, T value);
[__op("atomic.compare_exchange")] void InterlockedCompareExchangeFloatBitwise(__ref float dest, float compare_value, float value, out float original_value);
[__op("atomic.compare_exchange")] void InterlockedCompareExchangeFloatBitwise(__ref float dest, float compare_value, float value);
[__op("atomic.compare_exchange")] void InterlockedCompareStoreFloatBitwise<T : IAtomicable>(__ref T dest, T compare_value, T value);

// Sums of small floats, of which a target may have only the one of two at once.
// HLSL has them only in an extension of NVIDIA.
[require(spirv)] void InterlockedAddF16Emulated(half* dest, half value, out half originalValue)
{
    half2* both = (half2*)(__cast<uint64_t>(dest) & ~3ULL);
    if ((__cast<uint64_t>(dest) & 3) == 0)
        originalValue = __atomic_add(*both, half2(value, 0)).x;
    else
        originalValue = __atomic_add(*both, half2(0, value)).y;
}
[require(spirv)] void InterlockedAddF16x2(half2* dest, half2 value, out half2 originalValue) { originalValue = __atomic_add(*dest, value); }

// A number that can only be changed as a whole.
#define ATOMIC_METHOD(NAME, OP) [__op(OP)] [__ref] T NAME(T value, ORDER);
#define ATOMIC_REDUCE(NAME, OP) [require(atomic_reduce)] [__op(OP)] [__ref] void NAME(T value, ORDER);

[__magic("atomic")] [require(cuda_glsl_hlsl_metal_spirv_wgsl)]
struct Atomic<T : IAtomicable>
{
    [__op("atomic.load")] [constref] T load(ORDER);
    [__op("atomic.store")] [__ref] void store(T newValue, ORDER);
    [__op("atomic.exchange")] [__ref] T exchange(T newValue, ORDER);
    [__op("atomic.compare_exchange")] [__ref] T compareExchange(T compareValue, T newValue, MemoryOrder successOrder = MemoryOrder.Relaxed, MemoryOrder failOrder = MemoryOrder.Relaxed);
}

extension<T : IArithmeticAtomicable> Atomic<T>
{
    ATOMIC_METHOD(add, "atomic.add")
    ATOMIC_METHOD(sub, "atomic.sub")
    ATOMIC_METHOD(max, "atomic.max")
    ATOMIC_METHOD(min, "atomic.min")
    ATOMIC_REDUCE(reduceAdd, "atomic.add")
    ATOMIC_REDUCE(reduceSub, "atomic.sub")
    ATOMIC_REDUCE(reduceMax, "atomic.max")
    ATOMIC_REDUCE(reduceMin, "atomic.min")
}

extension<T : IBitAtomicable> Atomic<T>
{
    ATOMIC_METHOD(and, "atomic.and")
    ATOMIC_METHOD(or, "atomic.or")
    ATOMIC_METHOD(xor, "atomic.xor")
    ATOMIC_REDUCE(reduceAnd, "atomic.and")
    ATOMIC_REDUCE(reduceOr, "atomic.or")
    ATOMIC_REDUCE(reduceXor, "atomic.xor")
    [__ref] T increment(ORDER) { return this.add(__cast<T>(1), order); }
    [__ref] T decrement(ORDER) { return this.sub(__cast<T>(1), order); }
    [require(atomic_reduce)] [__ref] void reduceInc(ORDER) { this.increment(order); }
    [require(atomic_reduce)] [__ref] void reduceDec(ORDER) { this.decrement(order); }
}

// The checker calls this for `v = value`, where the left side stays an atomic variable while the right side is a number.
T __assignAtomic<T : IAtomicable>(__ref Atomic<T> v, T value) { v.store(value); return value; }
T operator+= <T : IArithmeticAtomicable>(__ref Atomic<T> v, T value) { return v.add(value) + value; }
T operator-= <T : IArithmeticAtomicable>(__ref Atomic<T> v, T value) { return v.sub(value) - value; }
T operator&= <T : IBitAtomicable>(__ref Atomic<T> v, T value) { return v.and(value) & value; }
T operator|= <T : IBitAtomicable>(__ref Atomic<T> v, T value) { return v.or(value) | value; }
T operator^= <T : IBitAtomicable>(__ref Atomic<T> v, T value) { return v.xor(value) ^ value; }
__prefix T operator++ <T : IBitAtomicable>(__ref Atomic<T> v) { return v.increment() + __cast<T>(1); }
__postfix T operator++ <T : IBitAtomicable>(__ref Atomic<T> v) { return v.increment(); }
__prefix T operator-- <T : IBitAtomicable>(__ref Atomic<T> v) { return v.decrement() - __cast<T>(1); }
__postfix T operator-- <T : IBitAtomicable>(__ref Atomic<T> v) { return v.decrement(); }

// Without a length, the elements are all that an index can ask for.
extension<T, L : IBufferDataLayout> __UnsizedStructuredBuffer<T, L>
{
    __subscript(int index) -> T { get { return this.Load(index); } }
}
extension<T, L : IBufferDataLayout> __UnsizedRWStructuredBuffer<T, L>
{
    __subscript(int index) -> T { get { return this.Load(index); } }
}
