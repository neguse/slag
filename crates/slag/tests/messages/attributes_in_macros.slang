#define MARK(name) [name]
#define TIMES(name, count) [name(count)]
#define PART(object, member) object->member

struct Point { float x; }
RWStructuredBuffer<Point> points;

MARK(shadr("compute"))
TIMES(numthread, 4)
void grow()
{
    Point p = points[0];
    TIMES(Unrol, 2) for (int i = 0; i < 2; i++) PART(p, x) *= 2;
    points[0] = p;
}
