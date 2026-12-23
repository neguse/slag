interface INumber { associatedtype Half; int count(); }
interface IPair { associatedtype A; associatedtype B; __constraint A == B; }
struct Whole : INumber { typedef float Half; int count() { return 1; } }
struct Both : IPair { typedef int A; typedef float B; }
int first<T, U>(T a, U b) where T.Half == U where T : INumber { return a.count(); }
int second<T, U>(T a, U b) where T : INumber where U : INumber where T.Half == U.Half { return 1; }
T sum<T>(T a, T b) { return a + b; }
void main()
{
    Whole w;
    first(w, 1);
    second(w, 2.0);
    static_assert(sizeof(int) == 8, "integers have 4 bytes");
    int n = 3;
    static_assert(n == 3, "never");
    let v = bit_cast<uint8_t>(1.0f);
}
