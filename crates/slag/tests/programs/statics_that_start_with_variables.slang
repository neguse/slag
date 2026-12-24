// A `static` variable of a function gets its value when the function reaches the declaration for the first time.

interface IShape
{
    associatedtype Item;
    Item make(int i);
    int read(Item item);
}

struct Box : IShape
{
    struct Item
    {
        int value;
    };

    Item make(int i)
    {
        Item item;
        item.value = i * 2;
        return item;
    }
    int read(Item item) { return item.value; }
}

// The name of a variable hides this one.
static int start = 1000;

int count(int start)
{
    static int n = start * 10;
    n++;
    return n;
}

int once(int value)
{
    static const int first = value;
    return first;
}

// Each type has a variable of its own.
int typed<T : IShape, let N : int>(T shape, int i)
{
    static let item = shape.make(i + N);
    return shape.read(item);
}

int known()
{
    const int start = 3;
    static int n = start;
    static const int next = start + 1;
    struct Inside
    {
        int field = start;
        int method() { return start * 100; }
    };
    Inside inside = {};
    return n + next * 10 + inside.field * 1000 + inside.method();
}

void main()
{
    printf("%d %d\n", count(1), count(5));
    printf("%d %d\n", once(7), once(8));
    Box box;
    printf("%d %d\n", typed<Box, 0>(box, 21), typed<Box, 0>(box, 22));
    printf("%d\n", typed<Box, 1>(box, 30));
    int k = 4;
    for (int i = 1; i < 4; i++)
    {
        static int m = i + k;
        m += 10;
        printf("%d\n", m);
    }
    printf("%d %d\n", known(), start);
}
