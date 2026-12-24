// The type of a pointer says by which rules the memory behind it is laid out.

struct Part
{
    float3 color;
    uint count;
    bool first;
    bool second;
    float2 corners[2];
}

static uint memory[64];

uint* start() { return __getAddress(memory[0]); }
void clear() { for (int i = 0; i < 64; i++) memory[i] = 0; }

void write<L : IBufferDataLayout>(LayoutPtr<Part, L> p)
{
    p[1].color.z = 1;
    p[1].count = 7;
    p[1].second = true;
    p[1].corners[1] = float2(1, 2);
}
void show(String name)
{
    printf("%s:", name);
    for (int i = 0; i < 64; i++)
        if (memory[i] != 0)
            printf(" %d=%x", i, memory[i]);
    printf("\n");
    clear();
}

void main()
{
    clear();
    write(LayoutPtr<Part, Std140DataLayout>(uint64_t(start())));
    show("std140");
    write(LayoutPtr<Part, Std430DataLayout>(uint64_t(start())));
    show("std430");
    write(LayoutPtr<Part, ScalarDataLayout>(uint64_t(start())));
    show("scalar");
    write(LayoutPtr<Part, CDataLayout>(uint64_t(start())));
    show("C");

    // A whole value has to be turned, because the two places do not lie alike.
    let wide = LayoutPtr<Part, Std140DataLayout>(uint64_t(start()));
    let dense = LayoutPtr<Part, CDataLayout>(uint64_t(start() + 32));
    wide->corners[0] = float2(3, 4);
    wide->corners[1] = float2(5, 6);
    wide->second = true;
    Part whole = *wide;
    *dense = whole;
    printf("%f %f %d %d\n", dense->corners[1].x, dense->corners[1].y, int(dense->first), int(dense->second));

    LayoutPtr<float3, Std430DataLayout> padded = LayoutPtr<float3, Std430DataLayout>(uint64_t(start()));
    LayoutPtr<float3, ScalarDataLayout> close = LayoutPtr<float3, ScalarDataLayout>(uint64_t(start()));
    printf("%d %d\n", int(uint64_t(padded + 2) - uint64_t(padded)), int(uint64_t(close + 2) - uint64_t(close)));
}
