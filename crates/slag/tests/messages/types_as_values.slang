// The name of a type where a value has to be.
struct Point { int x; }
int whole(int x) { return x; }
int size() { return float; }
void main()
{
    int a = Point;
    a = Point + 1;
    a = -Point;
    a += Point;
    whole(Point);
    let b = Point;
    if (Point) { }
    while (int) { }
    int c[2] = { Point, 1 };
    float2 d = float2(Point, 1);
    c[Point] = 1;
    Point.x = 1;
    switch (Point) { case 1: break; }
}
