// Results that somebody has to use, and the name of a result before the function ends.

[NoDiscard] int count() { return 1; }
[NoDiscard] T same<T>(T x) { return x; }
[NoDiscard] void nothing() { }

interface ISource { [NoDiscard] int next(); }
struct One : ISource { int next() { return 1; } }

struct Sum
{
    int value;
    [NoDiscard] __init(int start) { value = start; }
    [NoDiscard] property int twice { get { return value * 2; } }
}
[NoDiscard] Sum operator+(Sum a, Sum b) { return Sum(a.value + b.value); }

void read<T : ISource>(T source) { source.next(); }

void main(bool some)
{
    count();
    ((count()));
    same<int>(count());
    if (some) count(); else same(1.0);
    for (int i = 0; i < 2; count(), i++) { }
    some && (same(true));
    some ? count() : same(2);
    defer count();
    Sum(1) + Sum(2);
    // Here somebody uses the results.
    (void)count();
    Sum(3);
    count() + 1;
    count() == 1 && some;
    if (same(true)) nothing();
}

[__NonCopyableType] struct Unique { int id; }
struct Holder { Unique inside; }

Unique make(bool early)
{
    __return_val.id = 1;
    if (early) return;
    defer __return_val.id = 2;
}
Holder hold() { __return_val.inside.id = 3; }
int number() { return __return_val; }

// An attribute of the language with another name.
attribute_syntax [MustUse] : NoDiscardAttribute;
[MustUse] int renamed() { return 1; }
void drop() { renamed(); }
