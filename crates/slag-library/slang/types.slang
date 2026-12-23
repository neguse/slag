// What generic code asks about its types, conversions that it states openly, and what containers need from their values.

#define ALL cpp_cuda_glsl_hlsl_metal_spirv_wgsl_llvm

// The answers are known as soon as the types are, so the side of an `if` that they leave out needs no meaning.

[__magic("is bool")] bool __isBool<T>();
[__magic("is int")] bool __isInt<T>();
[__magic("is floating")] bool __isFloatingPoint<T>();
[__magic("is floating")] bool __isCoopFloat<T>();
[__magic("is half")] bool __isHalf<T>();
[__magic("is float")] bool __isFloat<T>();
[__magic("is double")] bool __isDouble<T>();
[__magic("is unsigned")] bool __isUnsignedInt<T>();
[__magic("is signed")] bool __isSignedInt<T>();
[__magic("is vector")] bool __isVector<T>();
[__magic("same_type")] bool __type_equals<T, U>();
[__magic("same_type")] bool __type_equals<T, U>(T t, U u);

// The distance between two values of a type that stand next to each other, and the alignment that this distance promises.
[__magic("stride")] int __naturalStrideOf<T>();
[__magic("stride promise")] int __naturalAlignmentOf<T>();

/// A value of which only the type matters.
[__magic("undefined")] T __declVal<T>();
/// The value whose parts are all zero.
[__magic("zero")] T __default<T>();

// Conversions between types of which only a constraint is known.

[__op("cast")] T floatCast<T : IFloatingPointCoopElement, U : IFloatingPointCoopElement>(U val);
[__op("cast")] T __int_cast<T : __BuiltinArithmeticType, U : __BuiltinArithmeticType>(U val);
[__op("cast")] vector<T, N> __int_cast<T : __BuiltinArithmeticType, U : __BuiltinArithmeticType, let N : int>(vector<U, N> val);
[__op("cast")] T __arithmetic_cast<T : __BuiltinArithmeticType, U : __BuiltinArithmeticType>(U val);
[__op("cast")] vector<T, N> __arithmetic_cast<T : __BuiltinArithmeticType, U : __BuiltinArithmeticType, let N : int>(vector<U, N> val);

/// The number by which the host finds a text of the program.
[__op("string_hash")] int getStringHash(String string);

// What the keys of containers have. Values with the same hash need not be equal.

interface __IHashable
{
    bool isIdenticalTo(This other);
    uint getHashCode();
}

uint __hashBits(uint64_t value)
{
    // Tables use the low bits, so each bit of the value has to change some of them.
    uint64_t bits = value;
    bits ^= bits >> 33;
    bits *= 0xff51afd7ed558ccdULL;
    bits ^= bits >> 33;
    bits *= 0xc4ceb9fe1a85ec53ULL;
    bits ^= bits >> 33;
    return uint(bits);
}
uint __combineHash(uint first, uint second)
{
    return __hashBits((uint64_t(first) << 32) | uint64_t(second));
}

/// Something that gives its values one after the other.
interface IEnumerable<T>
{
    associatedtype Cursor;
    Cursor makeCursor();
    Optional<T> readAndMoveNext(inout Cursor cursor);
}

extension<T, let N : int> Array<T, N> : IEnumerable<T>
{
    typealias Cursor = int;
    int makeCursor() { return 0; }
    Optional<T> readAndMoveNext(inout int cursor)
    {
        if (cursor >= N)
            return none;
        return this[cursor++];
    }
}

// Places that hold a value of the type `T`. Only parameters and results of functions can be references.

[__magic("reference")] struct Ref<T, Access access = Access.ReadWrite, AddressSpace addrSpace = AddressSpace.Device> {}
[__magic("reference_param")] struct OutParam<T> {}
[__magic("reference_param")] struct BorrowInOutParam<T> {}
[__magic("reference_param")] struct RefParam<T> {}
[__magic("reference_param")] struct RefReadOnlyParam<T> {}
[__magic("reference_param")] struct RefWriteOnlyParam<T> {}
[__magic("reference_param")] struct BorrowInParam<T> {}
