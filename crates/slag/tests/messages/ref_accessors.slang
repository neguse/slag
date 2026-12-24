// What a `ref` accessor cannot return.

int make() { return 3; }

struct Holder
{
    int stored;
    int flag : 1;
    int cells[4];
    float4 color;

    property int local { get { return 0; } [mutating] ref { int a = 1; return a; } }
    __subscript(int cells[2], int i) -> int { get { return 0; } [mutating] ref { return cells[i]; } }
    property int literal { get { return 0; } [mutating] ref { return 0; } }
    property int call { get { return 0; } [mutating] ref { return make(); } }
    property int read_only { get { return 0; } }
    property int through { get { return 0; } [mutating] ref { return read_only; } }

    // These are fine.
    property int field { get { return stored; } [mutating] ref { return stored; } }
    __subscript(int i) -> int { get { return cells[i]; } [mutating] ref { return cells[i]; } }
    property float red { get { return color.x; } [mutating] ref { return color.x; } }
    property int kept { get { return 0; } ref { static int k = 0; return k; } }
}
