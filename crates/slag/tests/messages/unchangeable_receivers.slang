// A method can change `this` only when it says so.
interface IShape { float area(); }
struct Disc : IShape { float r; float area() { return r * r; } }
struct Counter
{
    int count;
    int list[2];
    void add() { count += 1; }
    void set(int i) { this.list[i] = 0; }
    void replace() { this = {}; }
    [mutating] void reset() { count = 0; }
    void restart() { reset(); }
}
bool same(IShape a, IShape b) { return a == b; }
