// Upstream counts the static variables of a struct, too, so whoever steps through memory with such a size has to know it.
struct Point { int x; static const int Dimensions = 2; int y; }
struct Aligned { int8_t a; static const double Factor = 0.5; }
struct Nested { Point from; Point to; }
struct Plain { int x; }
extension Plain { static const int Dimensions = 1; }

int size<T>() { return sizeof(T); }

int all()
{
    int direct = sizeof(Point) + alignof(Aligned) + sizeof(Nested);
    // The alignment is that of a field anyway, and nothing else counts them.
    return direct + alignof(Point) + size<Point>() + sizeof(Plain) + sizeof(Point, Std430DataLayout);
}
