module right;
import things;
public extension Thing
{
    public static const int SIZE = 2;
    public typealias Part = int3;
    public int name() { return x + 2; }
    public int only_right() { return x * 2; }
    public property int half { get { return x / 4; } }
    public __subscript(int i) -> int { get { return x + i * 2; } }
    public __init(int a, int b) { x = a - b * 2; }
}
public int right_size() { return Thing.SIZE; }
public int right_name() { Thing t = { 10 }; return t.name(); }
public int right_part() { Thing::Part p = 1; return dot(p, p); }
public int right_half() { Thing t = { 10 }; return t.half; }
public int right_item() { Thing t = { 10 }; return t[5]; }
public int right_made() { return Thing(10, 1).x; }
