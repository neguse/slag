// The program links what its code names in the order of the code, also in an `expand`. This decides to which claim it comes first when several ones are known from the start.
import things;
import more;

extension<T : I0> T : I2 { int m2() { return m0() + 1; } }
int through<T : I0>(T t) { return f2(t); }
void add(inout int r, int k) { r = r * 100 + k; }
int repeat(A a, B b, B c)
{
    let p = makeTuple(a, b, c);
    int r = 0;
    expand add(r, first(each p) * 10 + through(each p));
    return r;
}

void main()
{
    A a = {};
    B b = {};
    printf("%d %d %d\n", repeat(a, b, b), second(b), first(b));
}
