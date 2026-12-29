// Nobody can give these structs a value, but some part of each says how it starts.
struct Plain { int a = 5; int b; }
public struct Derived : Plain {}
public struct Twice : Derived {}
public struct Value { int h = 6; }
public struct Both : Plain { int h = 6; }
public struct Part { Plain h; }
struct Holds { Derived v; int w = 4; }

void show(Plain p) { printf("%d %d\n", p.a, p.b); }

void main()
{
    Derived list = {};
    show(list);
    show(Derived());
    Derived zero = (Derived)0;
    show(zero);
    Twice twice = {};
    show(twice);
    Value value = {};
    printf("%d\n", value.h);
    Both both = {};
    printf("%d %d\n", both.a, both.h);
    Holds holds = {};
    printf("%d %d\n", holds.v.a, holds.w);
    // What a list leaves out does not have to be made.
    Part parts[2] = {};
    show(parts[1].h);
}
