// The body of a `ref` changes the value that it belongs to only behind `[mutating]`.
struct Inner
{
    int cells[4];
    __subscript(int i) -> int { [mutating] ref { return cells[i]; } }
    [mutating] void change() { cells[0] = 1; }
}
void add(inout int n) { n += 1; }
struct Counting
{
    int uses;
    Inner inner;
    property int silent { ref { uses++; return uses; } }
    property int passes { [nonmutating] ref { add(uses); return uses; } }
    property int calls { ref { inner.change(); return uses; } }
    property int whole { ref { this = {}; return uses; } }
    property int hands_on { ref { return inner[0]; } }
    property int marked { [mutating] ref { uses++; add(uses); inner.change(); return inner[0]; } }
}
