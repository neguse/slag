// Enums, with and without names of their own.
enum Color { Red, Green = 5, Blue }
[Flags] enum Mode { Read, Write, Run, All = Read | Write | Run }
[UnscopedEnum] enum Side { Left = 1, Right }
enum { Lone = 42 }
enum Small : uint16_t { One = 1 }
enum Switch : bool { Off = false, On = true }
int side(Switch s) { switch (s) { case Switch.Off: return 1; case Switch.On: return 2; } return 3; }
int name(Color c)
{
    switch (c)
    {
    case Color.Red: return 10;
    case Color.Blue: return 30;
    default: return 0;
    }
}
void main()
{
    printf("%d %d %d\n", int(Color.Red), int(Color.Green), int(Color.Blue));
    printf("%d %d %d %d\n", int(Mode.Read), int(Mode.Write), int(Mode.Run), int(Mode.All));
    printf("%d %d %d\n", int(Left), int(Side.Right), int(Lone));
    Mode m = Mode.Read | Mode.Run;
    printf("%d %d\n", int(m & Mode.Write), int((m & Mode.Run) != 0));
    printf("%d %d %d\n", name(Color.Red), name(Color(6)), name(Color.Green));
    printf("%d %d\n", int(Color.Red == Color.Green), int(Small.One));
    printf("%d %d\n", side(Switch.On), side(Switch.Off));
}
