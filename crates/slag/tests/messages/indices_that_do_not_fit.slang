interface IShape {}
struct Circle : IShape {}
struct Grid
{
    __subscript(int x) -> float { get { return x; } }
    __subscript(int x, int y) -> float { get { return x + y; } }
}
// The index is refused where it is declared. A use follows what is written there.
struct Changed { __subscript(inout int x) -> float { get { return x; } } }
struct Made { __subscript(out IShape x) -> float { get { return 1; } } }

float read(Grid g, Changed c, Made m)
{
    Circle s;
    float a = g[1, 2, 3] + g["x"];
    return a + c[1] + m[s];
}
