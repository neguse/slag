// Where the numbers of a network are in memory.
implementing neural;

#define REAL(T) where T : __BuiltinFloatingPointType where T.Differential == T
// Structured buffers and pointers give whole matrices only here.
#define LOADS [require(cuda_metal_spirv, cooperative_matrix)]
#define TILE linalg.CoopMat<T, MemoryScope.Subgroup, Side, Side, Use>
#define ANY_TILE let Side : int, let Use : linalg.CoopMatMatrixUse, let Order : linalg.CoopMatMatrixLayout

public enum LayoutType : uint32_t
{
    Linear = 0,
    Optimal = 1,
}
internal interface IStorageLayout
{
    internal static const LayoutType Layout;
}
// Row by row.
public struct LinearLayout : IStorageLayout
{
    internal static const LayoutType Layout = LayoutType.Linear;
}
// In the order in which the target can load whole matrices, filled up to multiples of 16 rows and columns.
public struct OptimalLayout : IStorageLayout
{
    internal static const LayoutType Layout = LayoutType.Optimal;
}

[sealed]
public interface IPointerLikeAddress<T> : IDifferentiablePtrType REAL(T)
{
    public __subscript(uint index) -> T { get; set; }
    [ForwardDifferentiable] public This getOffset(int elements);
    public void atomicAdd(uint index, T value);
    public void atomicAdd(uint index, vector<T, 2> value);
    LOADS internal TILE loadTile<ANY_TILE>(uint first, uint stride);
}

// D3D has no sums of floating-point numbers in one step.
// The exchange compares bits, so the loop has to do the same.
// With `!=` it would never end for NaN, and end too early for another zero.
#define BITS(X) asuint(__realCast<float>(X))
#define ADD(PLACE) \
    __target_switch \
    { \
    case hlsl: \
        T before; \
        T found = PLACE; \
        do \
        { \
            before = found; \
            found = __atomic_compare_exchange(PLACE, before, before + value); \
        } while (BITS(found) != BITS(before)); \
    default: \
        __atomic_reduce_add(PLACE, value); \
    }
#define ADD_BOTH \
    [ForceInline] \
    public void atomicAdd(uint index, vector<T, 2> value) \
    { \
        atomicAdd(index, value[0]); \
        atomicAdd(index + 1, value[1]); \
    }
#define OFFSETS \
    internal static DifferentialPtrPair<This> fwd_getOffset(DifferentialPtrPair<This> self, int elements) \
    { \
        return DifferentialPtrPair<This>(self.p.getOffset(elements), self.d.getOffset(elements)); \
    }

public struct BindlessAddress<T> : IPointerLikeAddress<T> REAL(T)
{
    public typealias Differential = BindlessAddress<T>;
    internal RWStructuredBuffer<T>.Handle handle;
    internal uint baseIndex;

    public __init(RWStructuredBuffer<T>.Handle handle)
    {
        this.handle = handle;
        this.baseIndex = 0;
    }
    public __subscript(uint index) -> T
    {
        [nonmutating] get { return handle[baseIndex + index]; }
        [mutating] set { handle[baseIndex + index] = newValue; }
    }
    [ForceInline]
    public void atomicAdd(uint index, T value) { ADD(handle[baseIndex + index]) }
    ADD_BOTH
    [ForwardDerivative(fwd_getOffset)]
    public This getOffset(int elements)
    {
        This address = This(handle);
        address.baseIndex = baseIndex + elements;
        return address;
    }
    OFFSETS
    [ForceInline] LOADS
    internal TILE loadTile<ANY_TILE>(uint first, uint stride) { return TILE.Load<Order>(*handle, baseIndex + first, stride); }
}

public struct PointerAddress<T> : IPointerLikeAddress<T> REAL(T)
{
    public typealias Differential = PointerAddress<T>;
    internal T* ptr;

    public __init(T* ptr) { this.ptr = ptr; }
    public __subscript(uint index) -> T
    {
        [nonmutating] get { return ptr[index]; }
        [mutating] set { ptr[index] = newValue; }
    }
    [ForceInline]
    public void atomicAdd(uint index, T value) { ADD(ptr[index]) }
    ADD_BOTH
    [ForwardDerivative(fwd_getOffset)]
    public This getOffset(int elements) { return This(ptr + elements); }
    OFFSETS
    [ForceInline] LOADS
    internal TILE loadTile<ANY_TILE>(uint first, uint stride) { return TILE.Load<Order>(ptr, first, stride); }
}
