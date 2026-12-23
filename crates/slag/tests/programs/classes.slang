// Objects of classes, to which several variables can refer.
class Counter
{
    int value = 3;
    int step;
    int next() { value += step; return value; }
    static int made = 0;
    static Counter make(int v) { Counter c = new Counter(); c.value = v; made++; return c; }
}
class Init
{
    int a;
    float b = 2;
    Counter c;
    __init(int x) { a = x; c = new Counter(); c.value = x * 10; }
    __init(int x, Counter o) { a = x; c = o; }
    property int twice { get { return a * 2; } set { a = newValue / 2; } }
    __subscript(int i) -> int { get { return a + i; } set { a = newValue - i; } }
}
void change(Counter c) { c.value = 100; }
int read(Counter c) { return c.value; }
void main()
{
    Counter a = new Counter();
    Counter b = a;
    b.value = 9; b.step = 2;
    printf("%d %d %d\n", a.value, a.next(), b.next());
    change(a);
    printf("%d %d\n", b.value, read(b));
    Counter m = Counter.make(5);
    printf("%d %d\n", m.value, Counter.made);
    Init i = new Init(4);
    i.twice = 20; i[2] += 5;
    printf("%d %d %d %f\n", i.a, i.c.value, i.twice, i.b);
    Init j = new Init(1, i.c);
    j.c.value++;
    printf("%d\n", i.c.value);
    Optional<Counter> o = none;
    printf("%d\n", o.hasValue ? 1 : 0);
    o = a;
    if (let z = o) { z.value = 77; }
    printf("%d %d %d\n", o.hasValue ? 1 : 0, a.value, o == none ? 1 : 0);
    Counter arr[2] = { a, m };
    arr[1] = arr[0];
    arr[1].value = 8;
    printf("%d %d\n", a.value, m.value);
    printf("%d\n", (new Counter()).value);
}
