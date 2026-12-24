// Tensors in memory: how the numbers of a cooperative matrix are found among those of an array with several dimensions.
// Names, parameters and requirements are those of upstream.

#define LISTS , L : IBufferDataLayout = DefaultDataLayout
#define ELEMENT ICoopElement
#define MATRIX CoopMat<T, S, M, N, R>
#define OF <T : ELEMENT, let S : MemoryScope, let M : int, let N : int, let R : CoopMatMatrixUse>
#define ADDRESSING [require(tensor_addressing)]
#define TENSORS [require(cooperative_matrix_tensor_addressing)]
#define BLOCKS [require(cooperative_matrix_block_load)]

namespace linalg
{
enum CoopMatClampMode
{
    Undefined,
    Constant,
    ClampToEdge,
    Repeat,
    RepeatMirrored,
}

/// Where a tensor of `Dim` dimensions lies in memory, and which part of it is meant.
[__magic("tensor_layout")]
ADDRESSING struct TensorLayout<let Dim : uint32_t, let ClampMode : CoopMatClampMode = CoopMatClampMode.Undefined>
{
    [__op("tensor_new")] __init();
}
/// In which order the dimensions of the part are those of a matrix.
[__magic("tensor_view")]
struct TensorView<let Dim : uint32_t, let HasDimensions : bool, let p0 : uint32_t = 0xff, let p1 : uint32_t = 0xff, let p2 : uint32_t = 0xff, let p3 : uint32_t = 0xff, let p4 : uint32_t = 0xff>
{
    [__op("tensor_new")] __init();
}

#define N1(X) uint32_t X##0
#define N2(X) N1(X), uint32_t X##1
#define N3(X) N2(X), uint32_t X##2
#define N4(X) N3(X), uint32_t X##3
#define SLICE1 uint32_t offset0, uint32_t span0
#define SLICE2 SLICE1, uint32_t offset1, uint32_t span1
#define SLICE3 SLICE2, uint32_t offset2, uint32_t span2
#define SLICE4 SLICE3, uint32_t offset3, uint32_t span3
#define ORDER1 let Dim0 : uint32_t
#define ORDER2 ORDER1, let Dim1 : uint32_t
#define ORDER3 ORDER2, let Dim2 : uint32_t
#define ORDER4 ORDER3, let Dim3 : uint32_t
#define DIMENSIONS(NUMBERS, SLICES, ORDERS, D, ...) \
    extension<let ClampMode : CoopMatClampMode> TensorLayout<D, ClampMode> \
    { \
        [__op("tensor_set.dimension")] ADDRESSING This Dimension(NUMBERS(dim)); \
        [__op("tensor_set.stride")] ADDRESSING This Stride(NUMBERS(stride)); \
        [__op("tensor_set.slice")] ADDRESSING This Slice(SLICES); \
        [__op("tensor_set.clamp_value")] ADDRESSING This ClampValue(int value); \
        [__op("tensor_set.block_size")] ADDRESSING This BlockSize(NUMBERS(blockSize)); \
    } \
    ADDRESSING extension<let HasDimensions : bool, ORDERS> TensorView<D, HasDimensions, __VA_ARGS__> \
    { \
        [__op("tensor_set.dimension")] ADDRESSING This Dimension(NUMBERS(dim)); \
        [__op("tensor_set.stride")] ADDRESSING This Stride(NUMBERS(stride)); \
        [__op("tensor_set.clip")] ADDRESSING This Clip(uint clipRowOffset, uint clipRowSpan, uint clipColOffset, uint clipColSpan); \
    }
DIMENSIONS(N1, SLICE1, ORDER1, 1, Dim0, 0xff, 0xff, 0xff, 0xff)
DIMENSIONS(N2, SLICE2, ORDER2, 2, Dim0, Dim1, 0xff, 0xff, 0xff)
DIMENSIONS(N3, SLICE3, ORDER3, 3, Dim0, Dim1, Dim2, 0xff, 0xff)
DIMENSIONS(N4, SLICE4, ORDER4, 4, Dim0, Dim1, Dim2, Dim3, 0xff)

// Memory. A tensor starts at an element of a buffer, or at an address.

#define PARAMETERS T : ELEMENT, let S : MemoryScope, let M : int, let N : int, let R : CoopMatMatrixUse
#define DECODER(U) functype(U*, uint32_t[Dim], uint32_t[Dim]) -> T
[__op("tensor_load")] internal MATRIX __loadTensor<PARAMETERS, P, each A>(P place, uint element, MATRIX value, expand each A shape);
[__op("tensor_store")] internal void __storeTensor<PARAMETERS, P, each A>(P place, uint element, MATRIX value, expand each A shape);
[__op("tensor_decode")] internal MATRIX __decodeTensor<PARAMETERS, let Dim : uint32_t, U, P, each A>(DECODER(U) f, P place, uint element, MATRIX value, expand each A shape);

// The interpreter calls the function for the numbers of each thread.
// With the kind 0 the result says which element the block is, and with 1 `outside` is the number to use.
[__op("tensor_place")] internal uint __placeInTensor<T, let Dim : uint32_t, each A>(out uint kind, out uint32_t[Dim] block, out uint32_t[Dim] inner, out T outside, expand each A shape, uint row, uint column, uint columns);
internal MATRIX __decodeEach<PARAMETERS, let Dim : uint32_t, U, each A>(DECODER(U) f, T* place, MATRIX value, expand each A shape)
{
    for (int i = 0; i < value.getCount(); ++i)
    {
        let at = __placeIn(value, i);
        if (at.x >= M)
            break;
        uint kind;
        uint32_t[Dim] block;
        uint32_t[Dim] inner;
        T outside;
        let found = __placeInTensor<T, Dim>(kind, block, inner, outside, expand each shape, at.x, at.y, N);
        if (kind == 0)
            value[i] = f((U*)place + int64_t(found), block, inner);
        else if (kind == 1)
            value[i] = outside;
    }
    return value;
}
[__op("buf_ptr")] internal T __elementOf<T, B>(B buffer, uint element);
[__op("byte_ptr")] internal T __numberIn<T, B>(B buffer, uint address);
#define IN_BYTES __addressOf(__numberIn<T>(buffer, element * sizeof(T)))
#define IN_LIST __addressOf(__elementOf<T>(buffer, element))
internal T* __addressOf<T>(__ref T number) { return __getAddress(number); }

#define LAYOUT_GENERICS let Dim : uint32_t, let ClampMode : CoopMatClampMode
#define VIEW_GENERICS LAYOUT_GENERICS, let DimView : uint32_t, let HasDimensions : bool
#define ORDER_GENERICS , let p0 : uint32_t = 5, let p1 : uint32_t = 5, let p2 : uint32_t = 5, let p3 : uint32_t = 5, let p4 : uint32_t = 5
#define LAYOUT , TensorLayout<Dim, ClampMode> tensorLayout
#define VIEW LAYOUT, TensorView<DimView, HasDimensions, p0, p1, p2, p3, p4> tensorView
#define DECODE , DECODER(U) decodeFunc

#define DECODED(PLACE, ELEMENT_AT, ADDRESS, VALUE, ...) \
    { \
        __target_switch \
        { \
        case cpp: return __decodeEach(decodeFunc, ADDRESS, VALUE, __VA_ARGS__); \
        default: return __decodeTensor(decodeFunc, PLACE, ELEMENT_AT, VALUE, __VA_ARGS__); \
        } \
    }
#define LOADS(BUFFER, END, ADDRESS) \
    TENSORS static This Load<LAYOUT_GENERICS END>(BUFFER buffer, uint element LAYOUT) { return __loadTensor(buffer, element, This(), tensorLayout); } \
    TENSORS static This Load<VIEW_GENERICS ORDER_GENERICS END>(BUFFER buffer, uint element VIEW) { return __loadTensor(buffer, element, This(), tensorLayout, tensorView); } \
    BLOCKS static This Load<U, LAYOUT_GENERICS END>(BUFFER buffer, uint element LAYOUT DECODE) DECODED(buffer, element, ADDRESS, This(), tensorLayout) \
    BLOCKS static This Load<U, VIEW_GENERICS ORDER_GENERICS END>(BUFFER buffer, uint element VIEW DECODE) DECODED(buffer, element, ADDRESS, This(), tensorLayout, tensorView)
#define STORES(BUFFER, END) \
    TENSORS void Store<LAYOUT_GENERICS END>(BUFFER buffer, uint element LAYOUT) { __storeTensor(buffer, element, this, tensorLayout); } \
    TENSORS void Store<VIEW_GENERICS ORDER_GENERICS END>(BUFFER buffer, uint element VIEW) { __storeTensor(buffer, element, this, tensorLayout, tensorView); }

[require(cooperative_matrix)]
extension OF MATRIX
{
    TENSORS static This Load<LAYOUT_GENERICS, P>(P* pointerIn, This clippedValue LAYOUT) { return __loadTensor(pointerIn, 0, clippedValue, tensorLayout); }
    TENSORS static This Load<VIEW_GENERICS, P ORDER_GENERICS>(P* pointerIn, This clippedValue VIEW) { return __loadTensor(pointerIn, 0, clippedValue, tensorLayout, tensorView); }
    BLOCKS static This Load<U, LAYOUT_GENERICS, P>(P* pointerIn, This clippedValue LAYOUT DECODE) DECODED(pointerIn, 0, (T*)pointerIn, clippedValue, tensorLayout)
    BLOCKS static This Load<U, VIEW_GENERICS, P ORDER_GENERICS>(P* pointerIn, This clippedValue VIEW DECODE) DECODED(pointerIn, 0, (T*)pointerIn, clippedValue, tensorLayout, tensorView)
    LOADS(ByteAddressBuffer, , IN_BYTES)
    LOADS(RWByteAddressBuffer, , IN_BYTES)
#define LIST StructuredBuffer<T, L>
#define RWLIST RWStructuredBuffer<T, L>
    LOADS(LIST, LISTS, IN_LIST)
    LOADS(RWLIST, LISTS, IN_LIST)

    TENSORS void Store<LAYOUT_GENERICS, P>(P* dest LAYOUT) { __storeTensor(dest, 0, this, tensorLayout); }
    TENSORS void Store<VIEW_GENERICS ORDER_GENERICS, P>(P* dest VIEW) { __storeTensor(dest, 0, this, tensorLayout, tensorView); }
    STORES(RWByteAddressBuffer, )
    STORES(RWLIST, LISTS)
}
}
