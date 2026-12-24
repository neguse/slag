// Cases without a number follow the one in front of them, until their type has no more.
enum Small : uint8_t { Last = 255, Next, After }
enum Signed : int8_t { Top = 127, Bottom, Set = -128, Fine }
[Flags] enum Bits : uint8_t { High = 0x80, Low, Second }
[Flags] enum Wide { None = 0, One, Two }
void main()
{
    static_assert(int(Small.Next) == 0 && int(Small.After) == 1, "they start again");
    static_assert(int(Signed.Bottom) == -128, "the smallest one follows");
    static_assert(int(Bits.Low) == 1 && int(Bits.Second) == 2, "the bits start again");
    static_assert(int(Wide.One) == 1 && int(Wide.Two) == 2, "nothing starts again");
}
