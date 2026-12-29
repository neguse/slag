// What an operator or a function gets of a variable that its other operand changes.

static int total;

int step()
{
    total = total * 2 + 1;
    return total;
}

int moved(inout int x)
{
    x += 10;
    return x;
}

int joined(inout int x, int by)
{
    x = x * 100 + by;
    return x;
}

int joined(inout uint x, int by)
{
    x = x * 100 + uint(by);
    return int(x);
}

void set(inout int2 v, int by)
{
    v = v * 100 + by;
}

struct Counter
{
    int kept;
    static int reads;

    property int value
    {
        get
        {
            reads += 1;
            return kept;
        }
        set { kept = newValue; }
    }
}

[numthreads(1, 1, 1)]
void main()
{
    // The function changes the variable first, and then the operator adds to what it holds.
    total = 1;
    total += step();
    printf("%d\n", total);
    int x = 1;
    x += moved(x);
    printf("%d\n", x);
    x = 1;
    x *= x += 4;
    printf("%d\n", x);

    // So it is for the parts of a variable that have an address.
    int list[2] = { 1, 2 };
    list[1] -= moved(list[1]);
    int2 v = int2(3, 4);
    v.y += moved(v.y);
    int2x2 m = int2x2(1, 2, 3, 4);
    m._m10 += moved(m[1][0]);
    printf("%d %d %d\n", list[1], v.y, m[1][0]);

    // Several components are copied before the other operand is computed.
    v = int2(3, 4);
    v.yx += moved(v.x);
    printf("%d %d\n", v.x, v.y);

    // The index is computed before the other operand.
    int i = 0;
    list = { 1, 2 };
    list[i++] += i;
    printf("%d %d %d\n", list[0], list[1], i);

    // A function sees a place with an address after all of its arguments are computed.
    x = 1;
    int before = joined(x, moved(x));
    list = { 1, 2 };
    int part = joined(list[1], moved(list[1]));
    uint other = 1;
    int converted = joined(other, int(other += 4));
    printf("%d %d %d %u\n", before, part, converted, other);
    v = int2(3, 4);
    set(v.yx, moved(v.x));
    printf("%d %d\n", v.x, v.y);

    // The result of a change is the new value, and the property is read only once.
    Counter c = { 5 };
    Counter.reads = 0;
    int read = (c.value += 3) * 2;
    printf("%d %d\n", read, Counter.reads);
    Counter.reads = 0;
    joined(c.value, 1);
    printf("%d %d\n", c.kept, Counter.reads);
}
