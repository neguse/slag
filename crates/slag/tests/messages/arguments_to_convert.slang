// Of several functions the one is meant whose arguments the program can convert.
struct Meter { float v; }
struct Second { float v; __init(float x) { v = x; } }
struct Fixed { float v; int digits; }
enum Kind { First, Second }

void show(Meter a) {}
void show(Fixed a) {}
void place(Second at, int row) {}
void place(Fixed at, int row) {}
void pick(Kind kind, float share) {}
void pick(Fixed a, float share) {}
Meter operator+(Meter a, Meter b) { return { a.v + b.v }; }
Meter operator<<(Meter a, int b) { return a; }
void both(Meter a, Meter b) {}

void main()
{
    float x = 1;
    int i = 1;
    Meter m = { 1 };
    show(x);
    show(i);
    place(x, 2.5);
    pick(1, x);
    both(x, i);
    let sum = m + x;
    let moved = x << 1.5;
    let shifted = m << m;
    m += x;
}
