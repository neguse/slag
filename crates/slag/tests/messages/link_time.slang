// What one module can know about something that another one supplies.
interface IShape { static const int parts; int id(); }
interface IMade { __init(int x); }
struct Box : IShape, IMade
{
    static const int parts = 3;
    int w;
    __init(int x) { w = x; }
    int id() { return w; }
}
struct Other { int w; }
extern struct Shape : IShape = Box;
struct Made : IMade = Box;
struct Wrong : IShape = Other;
struct Derived : Box = Box;
extern static const int count;
static const int copy = count;

int members(Shape s) { return s.id() + s.w; }
Shape conversion(Box b) { return b; }
Box conversionBack(Shape s) { return s; }
void values()
{
    Shape a = {};
    Shape b = {1};
    Shape c = Shape(1);
    Made d = Made(1);
    Made e = {1};
    Made f = Made(1, 2);
}
void lengths()
{
    int a[count] = {1, 2};
    int b[count] = {};
    int c[Shape.parts] = {1};
    vector<int, count> d = {1, 2};
    int e[2];
    e[count] = 1;
}
int labels(int x)
{
    switch (x)
    {
        case count: return 1;
        case copy: return 2;
        default: return 3;
    }
}
struct Generic<let N : int> { enum Inside { First = N }; }
int ownLabels<let N : int>(int x)
{
    switch (x)
    {
        case N: return 1;
        default: return 2;
    }
}
enum Numbers { First = count }
extern static int notConst;
extern const int notStatic = 1;
export static int alsoNotConst = 1;
const int uniformValue = 1;
static const int noValue;
void checked() { static_assert(count > 0, "this waits for the program"); }
