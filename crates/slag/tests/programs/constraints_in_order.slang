// Constraints that need what an earlier one promises, in the order in which they are written.

interface IStore<T> where T : __BuiltinFloatingPointType where T.Differential == T
{
    T read(int i);
}
struct Store<T> : IStore<T> where T : __BuiltinFloatingPointType where T.Differential == T
{
    T first;
    T read(int i) { return first + T(i); }
}

T load<T, Address, let Start : int>(Address a, int i)
    where T : __BuiltinFloatingPointType
    where T.Differential == T
    where Address : IStore<T>
{
    return a.read(i + Start);
}

// The constraint is written where the macro is used, and the names around it where the macro is defined.
#define SUM(NAME, CONSTRAINT) \
    vector<T, N> NAME<T : CONSTRAINT, let N : int>(vector<T, N> a, vector<T, N> b) { return a + b; }
SUM(sumOfNumbers, __BuiltinArithmeticType)

void main()
{
    Store<float> s = { 0.5 };
    printf("%g\n", load<float, Store<float>, 3>(s, 1));
    printf("%d\n", sumOfNumbers(int3(1, 2, 3), int3(4, 5, 6)).z);
}
