struct Pair { int first; int second; }
static int counter;

void split(int all, out int low, out int high)
{
    low = all & 255;
    high = all >> 8;
}
void swap(__ref int a, __ref int b)
{
    int old = a;
    a = b;
    b = old;
}
void add(__borrow Pair from, inout Pair to)
{
    to.first += from.first;
    to.second += from.second;
}

[shader("compute")]
[numthreads(1, 1, 1)]
void main()
{
    int x = 300;
    Pair p = { 1, 2 };
    int list[2] = { 0, 0 };
    split(x, x, x);
    split(x, p.first, p.first);
    split(x, list[1], list[1]);
    split(x, counter, counter);
    add(p, p);

    // Nothing depends on the target here.
    split(x, x, p.first);
    split(x, p.first, p.second);
    split(x, list[0], list[1]);
    swap(x, x);
    x += x;
}
