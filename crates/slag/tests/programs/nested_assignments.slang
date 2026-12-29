// Each accessor adds a digit, so the number tells the order in which they were called.
static int order = 0;
int note(int digit, int value)
{
    order = order * 10 + digit;
    return value;
}

struct Cell
{
    int a;
    int2 b;
    int2 c;
    property int one
    {
        get { return note(1, a); }
        set { a = note(2, newValue); }
    }
    property int2 two
    {
        get { return int2(note(3, b.x), b.y); }
        set { b = int2(note(4, newValue.x), newValue.y); }
    }
    __subscript(int i) -> int2
    {
        get { return int2(note(5, c.x), c.y + i); }
        set { c = int2(note(6, newValue.x), newValue.y + i); }
    }
}

void show(int n, Cell c)
{
    printf("%d: %d, %d, %d %d, %d %d\n", n, order, c.a, c.b.x, c.b.y, c.c.x, c.c.y);
    order = 0;
}

void main()
{
    Cell start = { 1, int2(2, 3), int2(4, 5) };
    int x = 0;

    Cell c = start;
    c.two.y = c.one = note(9, 8);
    show(1, c);
    c = start;
    c.one = c.two.y = note(9, 8);
    show(2, c);
    c = start;
    c[1].x = c.two.y = c.one = note(9, 8);
    show(3, c);
    c = start;
    x = c.one = note(9, 8);
    show(4, c);
    c = start;
    c.two.x = x = note(9, 7);
    show(5, c);
    c = start;
    c.two = c[0] = int2(note(9, 8), 1);
    show(6, c);
    c = start;
    c.two.y += c.one = note(9, 8);
    show(7, c);
    c = start;
    c.two.y = c.one += note(9, 8);
    show(8, c);
    c = start;
    c.two.y = (c.one = note(9, 8)) + 1;
    show(9, c);
}
