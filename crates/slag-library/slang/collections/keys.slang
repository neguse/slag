// The module `slang.collections`: containers for programs on a host, and what the keys of a dictionary need.
//
// Names and declarations are those of upstream, and so are the bodies in this file (Apache License 2.0 with LLVM exception).
// Shaders can use everything in this file. The containers need memory that only a host gives them.

[ExperimentalModule]
module collections;

/// What a key needs. Two values are identical when `isIdenticalTo` says so, and identical values have the same hash.
///
/// A struct that lists it gets both methods from its fields. That a number is identical is more than that it is equal: `0.0` and `-0.0` are not identical, and a `NaN` is identical to itself.
public typealias IHashable = __IHashable;

/// What `getHashCode` returns. It can differ between targets and between versions of the module.
public typealias HashCode = uint;

/// One hash from two. Their order counts.
public HashCode combineHash(HashCode first, HashCode second) { return __combineHash(first, second); }

/// A key together with its value. A loop over a dictionary gives one for each entry.
public struct KeyValuePair<K, V>
{
    public K key;
    public V value;
}

public extension<T : __BuiltinIntegerType> T : IHashable
{
    public bool isIdenticalTo(T other) { return this == other; }
    public HashCode getHashCode() { return __hashBits(this.toUInt64()); }
}

public extension bool : IHashable
{
    public bool isIdenticalTo(bool other) { return this == other; }
    public HashCode getHashCode() { return __hashBits(this ? 1 : 0); }
}

public extension<T : __EnumType> T : IHashable
{
    public bool isIdenticalTo(T other) { return uint64_t(this) == uint64_t(other); }
    public HashCode getHashCode() { return __hashBits(uint64_t(this)); }
}

// The bits tell apart what `==` takes for equal, and they find a `NaN` again.
#define BY_BITS(TYPE, BITS) \
    public extension TYPE : IHashable \
    { \
        public bool isIdenticalTo(TYPE other) { return bit_cast<BITS>(this) == bit_cast<BITS>(other); } \
        public HashCode getHashCode() { return __hashBits(bit_cast<BITS>(this)); } \
    }
BY_BITS(half, uint16_t)
BY_BITS(float, uint)
BY_BITS(double, uint64_t)

// The number of elements goes into the hash, so that a list and its beginning differ.
#define BY_ELEMENTS(COUNT) \
    { \
        public bool isIdenticalTo(This other) \
        { \
            for (int i = 0; i < COUNT; i++) \
            { \
                if (!this[i].isIdenticalTo(other[i])) \
                    return false; \
            } \
            return true; \
        } \
        public HashCode getHashCode() \
        { \
            HashCode hash = HashCode(COUNT); \
            for (int i = 0; i < COUNT; i++) \
                hash = combineHash(hash, this[i].getHashCode()); \
            return hash; \
        } \
    }
public extension<T : IHashable, let N : int> vector<T, N> : IHashable BY_ELEMENTS(N)
public extension<T : IHashable, let R : int, let C : int, let L : MatrixLayoutMode> matrix<T, R, C, L> : IHashable BY_ELEMENTS(R)
public extension<T : IHashable, let N : int> Array<T, N> : IHashable BY_ELEMENTS(N)

internal void _accumulateIdentical<T : IHashable>(inout bool result, T first, T second)
{
    if (result)
        result = first.isIdenticalTo(second);
}
internal void _accumulateHash<T : IHashable>(inout HashCode hash, T value)
{
    hash = combineHash(hash, value.getHashCode());
}

public extension<each T : IHashable> Tuple<T> : IHashable
{
    public bool isIdenticalTo(Tuple<T> other)
    {
        bool result = true;
        expand _accumulateIdentical(result, each this, each other);
        return result;
    }
    public HashCode getHashCode()
    {
        HashCode hash = 0;
        expand _accumulateHash(hash, each this);
        return hash;
    }
}

public extension<T : IHashable> Optional<T> : IHashable
{
    public bool isIdenticalTo(Optional<T> other)
    {
        if (let value = this)
        {
            if (let otherValue = other)
                return value.isIdenticalTo(otherValue);
            return false;
        }
        return !other.hasValue;
    }
    public HashCode getHashCode()
    {
        if (let value = this)
            return combineHash(1, value.getHashCode());
        return 0;
    }
}

/// Pointers are identical when they have the same address. What they point to does not count.
public extension<T, let access : Access, let addrSpace : AddressSpace, L : IBufferDataLayout> Ptr<T, access, addrSpace, L> : IHashable
{
    public bool isIdenticalTo(Ptr<T, access, addrSpace, L> other) { return this == other; }
    public HashCode getHashCode() { return __hashBits(uint64_t(this)); }
}
