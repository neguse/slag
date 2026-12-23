// Structs that hold the address of something in the memory of the device.

namespace vk
{
    /// The address of a `T`, which can be null.
    struct BufferPointer<T, let Alignment : int = 0>
    {
        T* _ptr;
        __init(T* ptr) { _ptr = ptr; }
        __init(uint64_t val) { _ptr = (T*)val; }
        Ref<T> Get() { return *_ptr; }
        T* getPtr() { return _ptr; }
    }
    BufferPointer<U, alignment> static_pointer_cast<U, let alignment : int = 0, T, let a : int>(BufferPointer<T, a> src) { return BufferPointer<U, alignment>((U*)src.getPtr()); }
    BufferPointer<U, alignment> reinterpret_pointer_cast<U, let alignment : int = 0, T, let a : int>(BufferPointer<T, a> src) { return BufferPointer<U, alignment>((U*)src.getPtr()); }
}
extension uint64_t
{
    __init<T, let alignment : int>(vk::BufferPointer<T, alignment> ptr) { return __addressOf(ptr._ptr); }
}

/// The address of values that nobody changes.
struct ConstBufferPointer<T, let alignment : int = 16>
{
    T* _ptr;
    T get() { return loadAligned<alignment>(_ptr); }
    __subscript(int index) -> T { get { return _ptr[index]; } }
    T* getPtr() { return _ptr; }
    static ConstBufferPointer<T> fromUInt(uint64_t val) { return ConstBufferPointer<T>(val); }
    uint64_t toUInt() { return (uint64_t)_ptr; }
    bool isValid() { return _ptr != nullptr; }
    __init(T* val) { _ptr = val; }
    __init(uint64_t val) { _ptr = (T*)val; }
}
