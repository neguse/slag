// A subscript may say that it only looks at its index. The index is still any value, and nobody has to write a variable for it.
struct Key { int parts[4]; }

interface ITable
{
    __subscript(__constref int index) -> int { get; set; }
    __subscript(__constref Key key) -> int { get; }
    property int last { get; set(__constref int value); }
}
struct Table : ITable
{
    int items[4];
    __subscript(__constref int index) -> int
    {
        get { return items[index]; }
        set { items[index] = newValue; }
    }
    __subscript(__constref Key key) -> int { get { return items[key.parts[1]]; } }
    property int last
    {
        get { return items[3]; }
        set(__constref int value) { items[3] = value; }
    }
}
// One word for the other is the same promise.
struct Copied : ITable
{
    int items[4];
    __subscript(int index) -> int
    {
        get { return items[index]; }
        set { items[index] = newValue * 2; }
    }
    __subscript(Key key) -> int { get { return items[key.parts[2]]; } }
    property int last
    {
        get { return items[3]; }
        set(int value) { items[3] = value * 2; }
    }
}

int next(inout int i) { i += 1; return i; }

int use<T : ITable>(inout T t)
{
    int i = 0;
    t[i] = 4;
    t[i + 1] = 5;
    // The index is taken once, before anything is read or written.
    t[next(i)] += 7;
    t[i] = i = 2;
    t.last = i;
    t.last += 9;
    Key key = {};
    key.parts[1] = 1;
    return t[0] + t[i - 1] * 10 + t[2] * 100 + t.last * 1000 + t[key] * 100000;
}

void main()
{
    Table t = {};
    printf("%d\n", use(t));
    Copied c = {};
    printf("%d\n", use(c));
    t[1] = 8;
    Key key = { { 0, 1, 2, 3 } };
    printf("%d %d %d\n", t[key], t[1 + 0], t.last);
}
