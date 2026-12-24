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

void main()
{
    Store<float> s = { 0.5 };
    printf("%g\n", load<float, Store<float>, 3>(s, 1));
}
