// A `static` variable of a function starts with the value that its declaration has when the function reaches it for the first time.

static int state = 1;

int constant()
{
    static const int first = state;
    return first;
}
int variable()
{
    static int n = state * 10;
    n++;
    return n;
}

// The function that reads the variable can stand anywhere.
int later();
int called()
{
    static const int first = later();
    return first;
}
int later() { return state + 100; }

// A member of a type can read it, too.
struct Reads
{
    int own;
    __init() { own = state; }
    property int twice { get { return state * 2; } }
    __subscript(int i) -> int { get { return state + i; } }
    int method(int more = state) { return own + more; }
}
int members()
{
    static Reads made;
    static int twice = Reads().twice;
    static int element = Reads()[3];
    static int method = Reads().method();
    return made.own + twice * 10 + element * 1000 + method * 100000;
}

interface IValue { int value(); }
struct Fixed : IValue { int value() { return 7; } }
struct Changing : IValue { int value() { return state; } }
int through<T : IValue>(T t)
{
    static const int first = t.value();
    return first;
}
int lambda()
{
    let read = () => state + 1;
    static int first = read();
    return first;
}

// One constant can need another, and the last one is a variable.
int chain()
{
    static const int a = state;
    static const int b = a + 1;
    static int c = b + 1;
    c += 10;
    return c;
}

int add(int n) { return state + n; }
int element(int i)
{
    static const int all[3] = { add(1), add(2), add(3) };
    return all[i];
}

// What a value does besides happens only if the function comes there, and only once.
int change(int to)
{
    state = to;
    return to;
}
int perhaps(bool comes)
{
    if (comes)
    {
        static int own = change(50);
        return own;
    }
    return state;
}

// This one is the same at any time.
int square(int n) { return n * n; }
int always()
{
    static const int four = square(2);
    return four;
}

void main()
{
    state = 5;
    printf("%d %d %d %d\n", constant(), variable(), called(), members());
    printf("%d %d %d %d\n", through(Fixed()), through(Changing()), lambda(), chain());
    printf("%d %d %d\n", element(0), element(2), always());
    state = 9;
    printf("%d %d %d %d\n", constant(), variable(), called(), members());
    printf("%d %d %d %d\n", through(Fixed()), through(Changing()), lambda(), chain());
    printf("%d %d %d\n", element(0), element(2), always());
    printf("%d %d\n", perhaps(false), state);
    printf("%d %d\n", perhaps(true), state);
    state = 6;
    printf("%d %d\n", perhaps(true), state);
}
