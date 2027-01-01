// A pointer and an enum may have nothing in common with the other side of an operator but whether they are 0.
enum Kind { First, Second, Third }
enum Small : uint8_t { None, One, Two }
[Flags] enum Mark { Left, Right }

void show(int2 v) { printf("%d %d\n", v.x, v.y); }
int chosen(bool one) { return 1; }
int chosen(bool2 several) { return 2; }

void main()
{
    int* p = (int*)uint64_t(4);
    int* q = (int*)uint64_t(2);
    int* none = nullptr;
    float* other = (float*)uint64_t(2);
    int two = 2;
    int2 some = int2(two, 0);

    // The bits of both sides have nothing in common here, and both are true.
    printf("%d %d %d %d\n", int(p & q), int(p & two), int(p ^ two), int(none | two));
    show(int2(p & some));
    show(int2(none | some));
    show(int2(p == some));
    show(int2(none != some));
    show(int2(p && some));
    show(int2(some || none));
    // Addresses are only compared with those of the same type.
    printf("%d %d %d %d\n", int(p == q), int(p == other), int(none == other), int(p != other));

    Kind second = Kind.Second, first = Kind.First;
    Small small = Small.Two;
    printf("%d %d %d %d\n", int(second == small), int(second & small), int(first | small), int(p & second));
    // The same type stores these two, so their numbers are compared.
    printf("%d %d\n", int(Kind.Third == Mark.Right), int(Kind.Third & Mark.Right));
    show(int2(second && some));
    show(int2(some || first));
    show(int2(and(second, some)));
    show(int2(or(float2(some), first)));
    printf("%d\n", chosen(second));

    int list[3] = { 5, 6, 7 };
    float3 parts = { 1, 2, 3 };
    printf("%d %f\n", list[small], parts[Small.One]);
}
