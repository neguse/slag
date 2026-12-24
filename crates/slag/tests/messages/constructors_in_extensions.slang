struct Point { int x; int y; }

// A value without arguments is what the type itself says.
extension Point
{
    __init() { x = 1; y = 1; }
    __init(int both) { x = both; y = both; }
}

void main()
{
    Point p = Point(2);
}
