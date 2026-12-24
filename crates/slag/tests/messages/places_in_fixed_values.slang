// What a `ref` accessor gives can be a part of the value that it belongs to.
// A write there changes this value, so it has to be a variable.
struct Marked
{
    int cells[4];
    __subscript(int i) -> int { [mutating] ref { return cells[i]; } }
    property int first { [mutating] ref { return cells[0]; } }
    void set() { this[1] = 1; }
    [mutating] void change() { this[1] = 1; }
}
// Without the word it depends on what the accessors give.
struct Unmarked
{
    int cells[4];
    __subscript(int i) -> int { ref { return cells[i]; } }
    property int first { ref { return this[0]; } }
    void set() { this[1] = 1; }
    [mutating] void change() { this[1] = 1; }
}
struct View
{
    RWStructuredBuffer<int> cells;
    int start;
    __subscript(int i) -> int { ref { return cells[start + i]; } }
    property int first { ref { return this[0]; } }
    void set() { this[1] = 1; }
}
struct Around { Marked marked; Unmarked unmarked; }

StructuredBuffer<Marked> read_only;
RWStructuredBuffer<int> memory;

Unmarked make() { return {}; }
void add(inout int n) { n += 1; }
int look(__constref int n) { return n; }

void write_marked(in Marked own)
{
    const Marked fixed = {};
    let late = own;
    const Around around = {};
    fixed[0] = 1;
    late.first += 1;
    add(around.marked[1]);
    read_only[0][1] = 2;
    own[0] = fixed[0] + look(late.first) + read_only[0].first;
}
void write_unmarked(in Unmarked own)
{
    const Unmarked fixed = {};
    let late = own;
    const Around around = {};
    fixed[0] = 1;
    late.first += 1;
    add(around.unmarked[1]);
    make()[1] = 2;
    own[0] = fixed[0] + look(late.first) + make().first;
}
void write_memory()
{
    const View fixed = { memory, 4 };
    fixed[0] = 1;
    fixed.first += 1;
    add(fixed[1]);
}
void write_array<T : IRWArray<int>>(in T own)
{
    const T fixed = own;
    fixed[0] = 1;
    own[0] = fixed[1];
}

interface ICells { __subscript(int i) -> int { ref; } property int first { ref; } }
struct Own : ICells
{
    int cells[4];
    __subscript(int i) -> int { ref { return cells[i]; } }
    property int first { ref { return memory[0]; } }
}
struct Far : ICells
{
    __subscript(int i) -> int { ref { return memory[i]; } }
    property int first { ref { return memory[0]; } }
}
struct Holder<T : ICells>
{
    T cells;
    void set() { cells[1] = 1; cells.first = 1; }
    [mutating] void change() { cells[1] = 1; }
}
