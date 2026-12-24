// What only programs for CUDA can use. CUDA is no target of slag, so nothing here has a body.
// Modules and programs name these next to their code for other targets, and that code has to compile.

#define ONLY_THERE [require(cuda)]
#define ELEMENT(WORD, ...) __subscript(__VA_ARGS__) -> T { ONLY_THERE get; ONLY_THERE [nonmutating] set; ONLY_THERE WORD ref; }

// A tensor in the memory of a device, which code outside of the program made. Each axis has a length and a stride.
struct TensorView<T>
{
    ONLY_THERE Ptr<T> data_ptr();
    ONLY_THERE Ptr<T> data_ptr_at(uint index);
    ONLY_THERE Ptr<T> data_ptr_at<let N : int>(vector<uint, N> index);
    ONLY_THERE uint dims();
    ONLY_THERE uint size(uint i);
    ONLY_THERE uint stride(uint i);

    ONLY_THERE T load(uint x);
    ONLY_THERE T load(uint x, uint y);
    ONLY_THERE T load(uint x, uint y, uint z);
    ONLY_THERE T load(uint x, uint y, uint z, uint w);
    ONLY_THERE T load(uint i0, uint i1, uint i2, uint i3, uint i4);
    ONLY_THERE T load<let N : int>(vector<uint, N> index);

    ONLY_THERE void store(uint x, T val);
    ONLY_THERE void store(uint x, uint y, T val);
    ONLY_THERE void store(uint x, uint y, uint z, T val);
    ONLY_THERE void store(uint x, uint y, uint z, uint w, T val);
    ONLY_THERE void store(uint i0, uint i1, uint i2, uint i3, uint i4, T val);
    ONLY_THERE void store<let N : int>(vector<uint, N> index, T val);

    ONLY_THERE void InterlockedAdd(uint index, T val, out T oldVal);
    ONLY_THERE void InterlockedAdd<let N : int>(vector<uint, N> index, T val, out T oldVal);

    // Upstream says only of some that they change nothing in the view itself.
    ELEMENT(, uint index)
    ELEMENT(, uint i1, uint i2)
    ELEMENT([nonmutating], uint2 i)
    ELEMENT([nonmutating], uint i1, uint i2, uint i3)
    ELEMENT([nonmutating], uint3 i)
    ELEMENT(, uint i1, uint i2, uint i3, uint i4)
    ELEMENT(, uint4 i)
    ELEMENT([nonmutating], uint i1, uint i2, uint i3, uint i4, uint i5)
}

// Upstream gives some of these a type parameter that nothing can infer. A call has to name it.
#define ATOMICS(T) extension TensorView<T> \
{ \
    typealias __Element = T; \
    ONLY_THERE void InterlockedMin(uint index, T val, out T oldVal); \
    ONLY_THERE void InterlockedMin<let N : int>(vector<uint, N> index, T val, out T oldVal); \
    ONLY_THERE void InterlockedMax<U>(uint index, T val, out T oldVal); \
    ONLY_THERE void InterlockedMax<let N : int>(vector<uint, N> index, T val, out T oldVal); \
    ONLY_THERE void InterlockedAnd<U>(uint index, T val, out T oldVal); \
    ONLY_THERE void InterlockedAnd<let N : int>(vector<uint, N> index, T val, out T oldVal); \
    ONLY_THERE void InterlockedOr<U>(uint index, T val, out T oldVal); \
    ONLY_THERE void InterlockedOr<let N : int>(vector<uint, N> index, T val, out T oldVal); \
    ONLY_THERE void InterlockedXor<U>(uint index, T val, out T oldVal); \
    ONLY_THERE void InterlockedXor<let N : int>(vector<uint, N> index, T val, out T oldVal); \
    ONLY_THERE void InterlockedExchange(uint index, T val, out T oldVal); \
    ONLY_THERE void InterlockedExchange<let N : int>(vector<uint, N> index, T val, out T oldVal); \
    ONLY_THERE void InterlockedCompareExchange(uint index, T compare, T val); \
    ONLY_THERE void InterlockedCompareExchange<let N : int>(vector<uint, N> index, T compare, T val); \
}
ATOMICS(int)
ATOMICS(uint)
ATOMICS(int64_t)
ATOMICS(uint64_t)
extension TensorView<float>
{
    ONLY_THERE float InterlockedExchange(uint index, float val, out float oldVal);
    ONLY_THERE float InterlockedExchange<let N : int>(vector<uint, N> index, float val, out float oldVal);
    ONLY_THERE void InterlockedCompareExchange(uint index, float compare, float val);
    ONLY_THERE void InterlockedCompareExchange<let N : int>(vector<uint, N> index, float compare, float val);
}

// The place of a thread in its block, the place of the block in the grid, and the threads of a block along each axis.
ONLY_THERE [__readNone] [NonUniformReturn] uint3 cudaThreadIdx();
ONLY_THERE [__readNone] [NonUniformReturn] uint3 cudaBlockIdx();
ONLY_THERE [__readNone] [NonUniformReturn] uint3 cudaBlockDim();
