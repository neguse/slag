// Places that can be written to, and still have no address that a `ref` accessor could return.

struct Holder
{
    int stored;
    int flag : 1;
    float4 color;

    property int by_set { get { return stored; } set { stored = newValue; } }
    property float2 parts { get { return color.xz; } [mutating] ref { return color.xz; } }
    property int one_bit { get { return flag; } [mutating] ref { return flag; } }
    property int forwarded { get { return stored; } [mutating] ref { return by_set; } }
}
