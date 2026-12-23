// The result of a function has a name when it cannot be copied, and a result that has to be used can be dropped on purpose.

[__NonCopyableType]
struct Unique
{
    float x;
    int id;
    __init() { x = 1; id = 2; __return_val.x = 3; }
    __init(int k) { __return_val.x = k; __return_val.id = k; }
}

Unique inner(float y) { __return_val = Unique(); __return_val.x += y; }
Unique outer(float x) { return inner(x + 1); }

Unique replaced(bool other)
{
    __return_val.x = 5;
    if (other) { return outer(1); }
    __return_val.id = 6;
}

void change(inout Unique u) { u.x = u.x * 2; }
Unique changed()
{
    __return_val = Unique();
    change(__return_val);
    int before = __return_val.id;
    __return_val.id = before + 1;
}

Unique returned(bool early)
{
    __return_val = Unique(7);
    if (early) return __return_val;
    __return_val.id = 1;
}

Unique counted(int n)
{
    __return_val = Unique(0);
    for (int i = 0; i < n; i++)
    {
        __return_val.id += i;
        if (i == 3) return __return_val;
    }
    __return_val.x = 9;
}

[NoDiscard] int step(inout int count) { return ++count; }

void show(Unique u) { printf("%g %d\n", u.x, u.id); }

void main()
{
    show(outer(2));
    show(replaced(true));
    show(replaced(false));
    show(changed());
    show(returned(true));
    show(returned(false));
    show(counted(2));
    show(counted(10));
    int count = 0;
    (void)step(count);
    (void)step(count);
    printf("%d\n", count);
}
