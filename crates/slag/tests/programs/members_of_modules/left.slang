module left;
import things;
public extension Thing
{
    public static const int SIZE = 1;
    public typealias Part = int2;
    public int name() { return x + 1; }
    public int only_left() { return x * 1; }
    public property int half { get { return x / 2; } }
    public __subscript(int i) -> int { get { return x + i * 1; } }
    public __init(int a, int b) { x = a - b * 1; }
}
public int left_size() { return Thing.SIZE; }
public int left_name() { Thing t = { 10 }; return t.name(); }
public int left_part() { Thing::Part p = 1; return dot(p, p); }
public int left_half() { Thing t = { 10 }; return t.half; }
public int left_item() { Thing t = { 10 }; return t[5]; }
public int left_made() { return Thing(10, 1).x; }
