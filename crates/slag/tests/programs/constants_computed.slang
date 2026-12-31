// A type can have a variable where its interface asks for a constant, and the program computes it when it starts.
interface IShape
{
    static const int corners;
    static const bool isRound;
    int twice() { return corners * 2; }
}
static int seed = 5;
int make() { return seed + 2; }
bool test() { return seed > 4; }
struct Square : IShape
{
    static const int corners = make();
    static const bool isRound = test();
}
struct Cell : IShape
{
    static const int corners = 6;
    static const bool isRound = false;
}
extension int : IShape
{
    static const int corners = make() * 3;
    static const bool isRound = false;
}
enum Size { Small, Large }
interface ISized { static const Size size; }
Size pick() { return seed > 4 ? Size.Large : Size.Small; }
struct Box : ISized { static const Size size = pick(); }

int number<let N : int>() { return N; }
struct Has<S : IShape>
{
    static const int most = S.corners * 2 + 1;
    int left(int n = S.corners) { return most - n; }
}
int plain<S : IShape>() { return S.corners; }
int mixed<S : IShape>()
{
    int list[3] = { S.corners, 1, 2 };
    int3 all = int3(S.corners, list[0], 1);
    return all.x + all.y * 10 + (S.isRound ? 100 : 200);
}
int counted<S : IShape>()
{
    int n = 0;
    for (int i = 0; i < S.corners; i++) n += i;
    if (S.isRound && S.corners > 3) n = -n;
    return n;
}
int chosen<S : IShape>()
{
    switch (S.corners)
    {
        case 6: return 1;
        case 7: return 2;
        default: return 3;
    }
}
void add(inout int n, int x) { n = n * 100 + x; }
int joined<each S : IShape>()
{
    int n = 0;
    expand add(n, (each S).corners);
    return n;
}
void show<S : IShape>(S s)
{
    Has<S> has;
    printf("%d %d %d %d\n", plain<S>(), number<S.corners>(), S.corners * 2 + 1, s.twice());
    printf("%d %d %d\n", mixed<S>(), counted<S>(), chosen<S>());
    printf("%d %d %d\n", Has<S>.most, has.left(), has.left(1));
}
void main()
{
    Square square;
    Cell cell;
    show(square);
    show(cell);
    show(3);
    int three = joined<Square, Cell, int>();
    printf("%d %d\n", three, int(Box.size));
}
