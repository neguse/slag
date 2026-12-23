// Sizes of types. `sizeof` and `alignof` themselves are part of the language.

// The distance of two elements in an array without rules of its own.
int __naturalStrideOf<T>() { return (sizeof(T) + alignof(T) - 1) / alignof(T) * alignof(T); }

// The largest power of two that every multiple of the stride is a multiple of.
int __naturalAlignmentOf<T>()
{
    int stride = __naturalStrideOf<T>();
    return stride & -stride;
}

int32_t __elemToByteOffset<T>(int32_t elemOffset) { return elemOffset * __naturalStrideOf<T>(); }
int32_t __byteToElemOffset<T>(int32_t byteOffset) { return byteOffset / __naturalStrideOf<T>(); }

// What a C compiler says.
[require(cpp_cuda_llvm)] int __sizeOf<T>() { return sizeof(T, CDataLayout); }
[require(cpp_cuda_llvm)] int __sizeOf<T>(T v) { return sizeof(T, CDataLayout); }
[require(cpp_cuda_llvm)] int __alignOf<T>() { return alignof(T, CDataLayout); }
[require(cpp_cuda_llvm)] int __alignOf<T>(T v) { return alignof(T, CDataLayout); }
// A copy of an argument would be somewhere else, so both have to be places that can be written to.
[require(cpp_cuda)] int __offsetOf<T, F>(__ref T t, __ref F field)
{
    return int(__addressOf(__getAddress(field)) - __addressOf(__getAddress(t)));
}
