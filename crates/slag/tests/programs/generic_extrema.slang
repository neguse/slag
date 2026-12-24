// Code that knows only that its values have an order gets the smallest and the greatest value of numbers as numbers have them:
// a value that is no number loses, and a vector is compared component by component.

struct Weight : IComparable
{
    int grams;
    bool equals(This other) { return grams == other.grams; }
    bool lessThan(This other) { return grams < other.grams; }
    bool lessThanOrEquals(This other) { return grams <= other.grams; }
}

T smallest<T : IComparable>(T a, T b) { return min(a, b); }
T greatest<T : IComparable>(T a, T b) { return max(a, b); }
T smallest_number<T : IArithmetic>(T a, T b) { return min(a, b); }

float no_number(float zero) { return zero / zero; }

void main()
{
    float none = no_number(0.0);
    printf("%g %g %g %g\n", smallest(3.0, none), smallest(none, 3.0), greatest(3.0, none), greatest(none, 3.0));
    printf("%g %g\n", smallest_number(3.0, none), smallest_number(none, 3.0));

    float3 a = float3(1, 5, 3);
    float3 b = float3(4, 2, 6);
    float3 low = smallest(a, b);
    float3 high = greatest(a, b);
    printf("%g %g %g\n", low.x, low.y, low.z);
    printf("%g %g %g\n", high.x, high.y, high.z);

    int2 c = greatest(int2(-1, 7), int2(4, -9));
    printf("%d %d\n", c.x, c.y);
    printf("%d %u\n", smallest(-3, 2), greatest(4000000000u, 7u));
    printf("%d\n", int(smallest(true, false)));

    Weight light = { 20 };
    Weight heavy = { 3000 };
    printf("%d %d\n", smallest(heavy, light).grams, greatest(heavy, light).grams);
}
