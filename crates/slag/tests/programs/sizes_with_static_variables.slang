// The size of a struct counts its static variables where the source names the struct, and not where a generic parameter stands for it.
struct Point { int x; static const int Dimensions = 5; int y; }
struct Aligned { int8_t a; static const double Factor = 2; int8_t b; }
struct Nested { Point p; bool b; }
struct Derived : Point { int z; }
struct Own { int x; static let Size = sizeof(Own); }
struct Typed<T> { int x; static T kept; }
struct Numbered<let n : int> { int x; static const int N = n; }
struct Bits { int a : 4; static const int8_t C = 1; int b : 4; }
struct List { int x; static int values[] = { 1, 2, 3 }; }
// The type of a static variable can depend on the size of its struct. Then no size counts the static variables of that struct.
static int lengths[Circle.Size];
struct Circle { int x; static const int Size = sizeof(Circle); static int values[Size]; }
struct Around { Circle c; static const int Dimensions = 1; int y; }
struct First { int x; static int values[sizeof(Second)]; }
struct Second { int x; static int values[sizeof(First)]; int y; }
struct Each<T> { int x; static int values[sizeof(Each<int>)]; }
struct Plain { int x; }
extension Plain { static const int Dimensions = 1; }
// Its parameters have defaults, so the name alone is a type.
struct Generic<T = int, let n : int = 2> { T values[n]; static const int N = n; }

int size<T>() { return sizeof(T); }
int number<let N : int>() { return N; }
static int many[sizeof(Point)];

void main()
{
    printf("%d %d %d\n", sizeof(Point), alignof(Point), size<Point>());
    printf("%d %d %d\n", sizeof(Aligned), alignof(Aligned), size<Aligned>());
    printf("%d %d %d\n", sizeof(Nested), sizeof(Derived), sizeof(Point[2]));
    printf("%d %d %d\n", sizeof(Tuple<Point, int>), sizeof(Own), Own.Size);
    printf("%d %d %d\n", sizeof(Typed<int>), sizeof(Numbered<3>), sizeof(Bits));
    printf("%d %d %d\n", sizeof(List), sizeof(Plain), Plain.Dimensions);
    printf("%d %d %d\n", sizeof(Circle), Circle.Size, countof(lengths));
    printf("%d %d %d\n", sizeof(Around), sizeof(First), sizeof(Second));
    printf("%d %d %d\n", countof(First.values), countof(Second.values), sizeof(Each<float>));
    printf("%d %d %d\n", number<sizeof(Point)>(), countof(many), sizeof(Point()));
    printf("%d %d %d\n", sizeof(Point, ScalarDataLayout), sizeof(Point, Std430DataLayout), sizeof(Point, CDataLayout));
    printf("%d %d %d\n", sizeof(Generic), alignof(Generic), sizeof(Generic<half, 3>));
}
