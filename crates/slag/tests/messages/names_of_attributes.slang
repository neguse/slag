// Names that are almost those of attributes.

struct Holder
{
    float size;
    [mutatin] void grow() { size *= 2; }
    [forceinline] float half() { return size / 2; }
}

[[binding(0, 1)]] Texture2D first;
[[vk::bindin(1, 1)]] Texture2D second;
[vk_Binding(2, 1)] Texture2D third;

RWStructuredBuffer<float> sizes;

[Shadr("compute")]
[NumThread(4)]
void main_of_all()
{
    Holder h = { sizes[0] };
    [lop] while (h.half() < 4) h.grow();
    [branhc] if (h.size > 8) h.size = 8;
    // It is spelled like one, but that one belongs to functions.
    [numthread(4)] if (h.size > 6) h.size = 6;
    sizes[0] = h.size;
}
