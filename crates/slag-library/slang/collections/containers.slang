// The containers of the module `slang.collections`, and the memory that they are made of.
//
// Programs for a host are no target of slag, so nothing here has a body.
// A program can still name a container next to its shaders, and that code has to compile.
implementing collections;

// A class needs no such words, because none works elsewhere.
#define ONLY_THERE [require(cpu_host_cpp)]

/// An array on the heap whose length is chosen when it is made. A value of this type refers to the array, as with every class.
public class RuntimeArrayObject<T>
{
    /// Makes an array of zeros.
    public __init(int count);
    public int getCount();
    public __subscript(int index) -> T { ref; }

    /// Keeps the array where it is until `unpin`, and gives the place of its first element.
    public Ptr<T> pin();
    public void unpin();
    /// Moves an element out of the array and leaves zeros there.
    public T take(int index);
}

/// Whether nobody else refers to the object of a variable, so that its owner may change the object in place.
ONLY_THERE public bool __isUniquelyReferenced<T>(__ref T reference);

/// A list that grows. A copy has elements of its own.
ONLY_THERE public struct ArrayList<T> : IRWArray<T>, IEnumerable<T>
{
    internal Optional<RuntimeArrayObject<T>> _buffer;
    internal int _count;

    public __init();
    public property int count { get; }
    public int getCount();
    /// The number of elements for which there is room.
    public property int capacity { get; }
    public __subscript(int index) -> T { get; [mutating] ref; }

    [mutating] public void append(T value);
    [mutating] public void insert(int index, T value);
    [mutating] public T removeLast();
    [mutating] public T removeAt(int index);
    [mutating] public void clear();
    /// Makes room, so that the next elements need no new memory.
    [mutating] public void reserve(int minimumCapacity);
    /// Calls `body` with the place of the first element and the number of elements. The list is empty meanwhile.
    [mutating] public TResult lendElementPointer<TResult, TFunc : IFunc<TResult, Ptr<T>, int>>(TFunc body);

    public typealias Cursor = int;
    public Cursor makeCursor();
    public Optional<T> readAndMoveNext(inout Cursor cursor);
}

/// A table that finds the value of a key. Its entries keep the order in which they were added.
ONLY_THERE public struct Dictionary<K : IHashable, V> : IEnumerable<KeyValuePair<K, V>>
{
    private ArrayList<KeyValuePair<K, V>> _entries;
    private ArrayList<int> _slots;

    public __init();
    public property int count { get; }
    public bool containsKey(K key);
    /// The value of a key, or `none`. Writing `none` removes the entry.
    public __subscript(K key) -> Optional<V> { get; set; }

    /// Adds an entry unless there is one with this key, and returns whether it did.
    [mutating] public bool addIfNotExists(K key, V value);
    /// Removes the entry with this key, and returns whether there was one.
    [mutating] public bool remove(K key);
    [mutating] public void clear();

    public struct Cursor
    {
        internal int _index = 0;
    }
    public Cursor makeCursor();
    public Optional<KeyValuePair<K, V>> readAndMoveNext(inout Cursor cursor);
}

ONLY_THERE public extension String : IHashable
{
    public bool isIdenticalTo(String other);
    public HashCode getHashCode();
}

/// Two references are identical when they mean the same object.
ONLY_THERE public extension<T : __ClassType> T : IHashable
{
    public bool isIdenticalTo(T other);
    public HashCode getHashCode();
}

ONLY_THERE public extension<T : IHashable> ArrayList<T> : IHashable
{
    /// The first place of an element that is identical to `value`, or `none`.
    public Optional<int> indexOf(T value);
    public Optional<int> lastIndexOf(T value);
    public bool isIdenticalTo(ArrayList<T> other);
    public HashCode getHashCode();
}

ONLY_THERE public extension<K : IHashable, V : IHashable> Dictionary<K, V> : IHashable
{
    public bool isIdenticalTo(Dictionary<K, V> other);
    public HashCode getHashCode();
}
