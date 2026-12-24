// How many elements a value has is known wherever its type is.

float last<A : IArray<float>>(A all)
{
    static_assert(all.getCount() >= 2, "there is nothing after the first one");
    return all[all.getCount() - 1];
}
struct Two
{
    float a, b;
    __init<A : IArray<float>>(A all)
    {
        static_assert(all.getCount() >= 2, "two are needed");
        a = all[0];
        b = all[1];
    }
}

void main()
{
    float some[3] = { 1, 2, 3 };
    printf("%f %f\n", last(some), last(float2(4, 5)));
    let two = Two(some);
    printf("%f %f\n", two.a, two.b);
    float2x3 m = float2x3(1, 2, 3, 4, 5, 6);
    static_assert(m.getCount() == 2, "a matrix has its rows");
    printf("%f\n", last(m[1]));
}
