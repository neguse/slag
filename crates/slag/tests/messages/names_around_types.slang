// What the declarations inside of a function can use of the variables around them.
interface IShape
{
    associatedtype Item;
    Item make(int i);
}
struct Box<T> { T value; }

IShape shape();

int inside(int count)
{
    let source = shape();
    int length = count + 1;
    const int size = 4;

    // The value of a constant is known everywhere.
    struct Right
    {
        int sized = size;
        int many[size];
    };

    struct Wrong
    {
        int start = length;
        int again() { return count; }
        source.Item item;
        void take(Box<source.Item> box) { }
    };

    // Each run could have another type here.
    static let made = source.make(1);
    static source.Item written;
    typealias Item = source.Item;
    static Item other;
    let read = (source.Item item) => 1;

    // Nothing is wrong with these.
    static int first = length;
    source.Item item = source.make(2);
    let last = source.make(3);

    // This one is looked for before the function starts.
    static let later = (int x) => x + length;
    Right right;
    return first + right.sized;
}
