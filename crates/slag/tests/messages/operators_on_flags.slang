// Operators that only see whether both sides are 0 say so, because whoever wrote them may have meant more.
enum Kind { First, Second }
enum Small : uint8_t { None, One }
enum Long : int64_t { Zero, Most }

void pointers(int* p, float* q, int* same, int n, int2 v, Kind kind)
{
    let bits = p & 15;
    let mixed = v | p;
    let both = p ^ same;
    let equal = p == q;
    let differ = q != p;
    let addresses = p == same;
    let parts = p == v;
    let number = p == kind;
    if (p && n > 0 || p == 0 || p == nullptr) { }
    let several = p && v;
}
void enums(Kind kind, Small small, Long long, int2 v, float list[2])
{
    let equal = kind == small;
    let bits = small | long;
    let numbers = (int)kind == (int)small;
    let several = kind && v;
    let element = list[small];
}

// An operator that writes keeps the type on its left.
void update(int* p, int n, Kind kind, Small small)
{
    n &= p;
    kind |= small;
}
