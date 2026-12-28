// A cast that changes nothing, or that leaves only the base of a struct, is still the place of its value.
struct Base
{
    int a;
    int b;
}
struct Derived : Base
{
    int c;
}

void bump(inout int x) { x += 1; }
void set(inout Base b) { b.b = 20; }
void fill(out int x[2]) { x[0] = 8; x[1] = 9; }

void main()
{
    Derived d = {};
    d.c = 3;
    Base base = { 1, 2 };
    (Base)d = base;
    printf("%d %d %d\n", d.a, d.b, d.c);
    ((Base)d).a = 10;
    set((Base)d);
    printf("%d %d %d\n", d.a, d.b, d.c);

    int x = 1;
    (int)x = 5;
    int(x) += 2;
    ((int)x)++;
    bump((int)x);
    printf("%d\n", x);

    int y[2] = { 0, 0 };
    int z[2] = { 6, 7 };
    (int[2])y = z;
    printf("%d %d\n", y[0], y[1]);
    fill((int[2])y);
    printf("%d %d\n", y[0], y[1]);
}
