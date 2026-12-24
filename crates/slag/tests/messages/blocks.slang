// The declarations in a block are known only there.
int first(bool b)
{
    {
        struct Point { int x; }
        typedef float Number;
        static const int SIZE = 2;
        enum Way { In }
        interface IInner { }
        Point p;
    }
    Point p;
    Number n;
    int list[SIZE];
    if (b) { struct Point { float y; } Point q = { 1.5 }; return int(q.y); }
    for (int i = 0; i < 1; i++) { typedef int Number; Number m = i; }
    return Way::In;
}
struct Lamp { int light; int with(This other) { return other.light; } }
This nowhere;
int outside(This other) { return 1; }
int main() { return first(true); }
// The members of a buffer in a function are names of the function.
void buffers_in_functions()
{
    cbuffer Inside { float size; float other; }
    int size = 1;
    int other_name = 2;
    cbuffer Again { int other_name; }
}
