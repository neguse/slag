// What is wrong about classes and their objects.
interface ICount { int get(); }
class Counter : ICount
{
    int value = 3;
    int get() { return value; }
    [mutating] void add() { value++; }
}
class Made { int value; __init(int v) { value = v; } }
class Derived : Counter { int more; }
class Second : ICount, Counter { int get() { return 1; } }
class Number : int {}
struct Plain { int value; }
struct Heir : Counter { int more; }
class Ends
{
    __deinit { }
    __deinit { }
}
struct NoEnd { __deinit { } }
class Shown { static public __deinit { } }
class Empty { Counter counter; Optional<Counter> spare; Optional<Counter> spares[2]; }
struct Holder { Counter counter; int count; }

static Counter global;
static Optional<Counter> pair[2];
static const Counter constant = new Counter();
Counter* pointer;

void change(Counter given)
{
    given.value = 1;
    given = new Counter();
}
void main()
{
    Counter a = Counter();
    Counter b = {};
    Counter c = (Counter)1;
    Counter d = new Counter(4);
    Made e = new Made();
    Plain f = new Plain();
    Holder g = {};
    Holder h[2] = {};
    Counter i = nullptr;
    Counter j = none;
    Counter k[2] = {};
    bool l = new Counter() == new Counter();
}
