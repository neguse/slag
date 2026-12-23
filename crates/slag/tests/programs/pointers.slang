// Pointers to variables, which only a CPU has.
struct Node
{
    int value;
    Node* next;
    float3 place;
    int marks[4];
}

struct Counter
{
    int n;
    [mutating] int* place() { return &n; }
    [mutating] void add() { int* p = &this.n; (*p)++; }
    int get() { return n; }
    property int twice { get { return n * 2; } set { n = newValue / 2; } }
    __subscript(int i) -> int { get { return n + i; } }
}

struct Slice<T>
{
    T* data;
    int count;
    T get(int i) { return data[i]; }
    void put(int i, T value) { data[i] = value; }
}

struct Mixed { uint8_t a; uint16_t b; uint c; }

static int counter = 5;

int sum(Node* n)
{
    int s = 0;
    while (n)
    {
        s += n->value;
        n = n->next;
    }
    return s;
}

void bump(int* p)
{
    *p += 1;
    p[1] = 9;
}

void change(inout int x)
{
    int* p = &x;
    *p = *p * 2;
}

int* pick(bool first, int* x, int* y) { return first ? x : y; }
void both(out int a, inout Counter c) { a = 3; c.n += a; }
int readOnly(Ptr<int, Access.Read> p) { return p[0] + *p; }

void which(bool b) { printf("bool\n"); }
void which(uint64_t b) { printf("uint64_t\n"); }

void show(Optional<int*> o) { printf("%d %d\n", (int)o.hasValue, o.hasValue ? *o.value : -1); }
bool has<T>(Optional<T> v) { return v != none; }

void variables()
{
    int x = 3;
    int* p = &x;
    *p = 4;
    printf("%d %d\n", x, *p);
    x = 7;
    (*p)++;
    ++*p;
    *p += 5;
    printf("%d\n", x);
    change(x);
    printf("%d\n", x);
    int* g = &counter;
    *g = 6;
    printf("%d\n", counter);
    int y = 1;
    *pick(x > 1000, &x, &y) = 77;
    printf("%d %d\n", x, y);
    int** pp = &p;
    **pp = 12;
    *pp = &y;
    *p = 13;
    printf("%d %d\n", x, y);
    printf("%d %d %d\n", p == &y, p != &x, p == nullptr);
    p = nullptr;
    printf("%d %d %d\n", p == nullptr, !p, p ? 1 : 0);
    for (int i = 0; i < 3; i++)
    {
        int z = i;
        int* zp = &z;
        *zp += 10;
        printf("%d ", z);
    }
    printf("\n");
}

void parts()
{
    int a[4] = { 1, 2, 3, 4 };
    int* q = &a[0];
    q[2] = 30;
    *(q + 1) = 20;
    q++;
    printf("%d %d %d\n", *q, q[-1], a[2]);
    bump(q);
    printf("%d %d %d\n", a[1], a[2], *(q - 1));
    float3 v = float3(1, 2, 3);
    float* y = &v.y;
    *y = 9;
    y[1] = 8;
    printf("%f %f\n", v.y, v.z);
    Node first = {};
    Node second = {};
    first.value = 1;
    second.value = 2;
    first.next = &second;
    first.next->value = 10;
    printf("%d %d\n", second.value, sum(&first));
    Node* n = &first;
    n->place = float3(1, 2, 3);
    n->place.y = 5;
    n->marks[2] = 6;
    printf("%f %f %d\n", first.place.x, first.place.y, first.marks[2]);
    Node copy = *n;
    copy.value = 100;
    printf("%d\n", first.value);
    *n = copy;
    printf("%d\n", first.value);
    int* pointers[2] = { &a[0], &a[2] };
    *pointers[1] = 5;
    printf("%d %d\n", a[2], *pointers[0]);
    Slice<int> s;
    s.data = &a[0];
    s.count = 4;
    s.put(1, 40);
    printf("%d %d\n", s.get(1), a[1]);
}

void members()
{
    Counter c = { 1 };
    Counter* p = &c;
    c.add();
    p->add();
    *p->place() = c.n + 5;
    printf("%d %d\n", c.n, p->get());
    p->twice = 20;
    printf("%d %d %d\n", c.n, p->twice, (*p)[5]);
    int a;
    int* q = &a;
    both(*q, *p);
    printf("%d %d %d\n", a, c.n, readOnly(Ptr<int, Access.Read>(q)));
}

void numbers()
{
    uint u = 0x11223344;
    uint8_t* b = (uint8_t*)&u;
    printf("%x %x\n", (uint)b[0], (uint)b[3]);
    b[3] = 0xff;
    printf("%x\n", u);
    float f = 1.0;
    printf("%x\n", *(uint*)&f);
    Mixed m = { 1, 2, 3 };
    printf("%d %d\n", (int)*((uint16_t*)&m + 1), (int)*((uint*)&m + 1));
    int x[3] = { 1, 2, 3 };
    int* p = &x[0];
    int* q = &x[2];
    printf("%d\n", (int)((int64_t)q - (int64_t)p));
    printf("%d %d %d %d\n", p < q, p <= q, p > q, p >= q);
    printf("%d %d\n", *(int*)((uint64_t)p + 4), *(int*)((intptr_t)p + 8));
    printf("%d\n", *(int*)(void*)p);
    if (p && q)
        printf("both\n");
    // A pointer is only a condition for a type that cannot hold it.
    printf("%d %d\n", (int)p, (int)(int*)nullptr);
    which(p);
    printf("%d\n", *bit_cast<int*>(bit_cast<uint2>(q)));
}

void optionals()
{
    int x = 3;
    int y = 4;
    int* null = nullptr;
    show(&x);
    show(none);
    show(null);
    Optional<int*> o = &y;
    printf("%d %d\n", (int)(o == none), (int)(o != none));
    if (let q = o)
        *q = 9;
    printf("%d %d\n", y, sizeof(Optional<int*>));
    printf("%d %d\n", (int)has<int*>(null), (int)has<int*>(&x));
    Optional<int*> a[2] = { none, &y };
    a[0] = a[1];
    show(a[0]);
}

struct Holder
{
    void* any;
}

bool same(void* a, void* b)
{
    return a == b;
}

void untyped()
{
    Holder h = { nullptr };
    printf("%d\n", (int)(h.any == nullptr));
    int i = 5;
    float f = 2.5;
    h.any = (void*)&i;
    printf("%d %d\n", *(int*)h.any, (int)same(h.any, (void*)&i));
    void* p = Ptr<void>(&f);
    *(float*)p = 4;
    printf("%d %d\n", (int)f, (int)same(p, h.any));
    p = (void*)(uint64_t)h.any;
    printf("%d %d\n", *(int*)p, p ? 1 : 0);
}

void main()
{
    variables();
    parts();
    members();
    numbers();
    optionals();
    untyped();
}
