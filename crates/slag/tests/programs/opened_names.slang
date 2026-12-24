// A namespace also gives the names that it opens itself, but only to those who open it.

namespace inner
{
    int one() { return 1; }
}
namespace middle
{
    using inner;
    int two() { return one() + 1; }
}
namespace outer
{
    using middle;
    int three() { return one() + two(); }
}

using outer;

void main()
{
    printf("%d %d %d\n", one(), two(), three());
    printf("%d\n", middle.one());
}
