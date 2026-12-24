interface IPair { associatedtype First; }
struct List<T>
{
    T first;
    // This `T` is another one than that of the list.
    bool holds<T>(T value) { return false; }
}

// Whoever writes `list.x()` says what the list is, but not what `U` is.
extension<T, U> List<T> { int x() { return 1; } }
extension<T, U : IPair> List<T> where T == U.First { int y() { return 2; } }

int f<T : IPair>(T pair) where T.First == IPair { return 3; }

// A `using` only opens namespaces.
using List;

interface ITask
{
    [numthreads(1, 1, 1)];
}
