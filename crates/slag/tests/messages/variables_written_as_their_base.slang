struct Base { int x; }
struct Middle : Base { int y; }
struct Top : Middle { int z; }

void set(inout Base b) { b.x = 1; }
void down(inout Middle m) { m.y = 1; }
void all(inout Base b[2]) { b[0].x = 1; }
Middle make() { return { 1, 2 }; }

void twice(inout Base b) { b.x = 1; }
void twice(inout Middle m) { m.y = 1; }
void reads(inout Base b) { b.x = 1; }
void reads(Base b) {}

[shader("compute")]
[numthreads(1, 1, 1)]
void main()
{
    Middle m = { 1, 2 };
    set(m);
    const Middle fixed = { 1, 2 };
    set(fixed);
    set(make());
    Base b = { 1 };
    down(b);
    Middle list[2] = { { 1, 2 }, { 3, 4 } };
    all(list);
    // Neither of two functions is nearer, whether one goes up further or only reads.
    Top t = { 1, 2, 3 };
    twice(t);
    reads(m);
}
