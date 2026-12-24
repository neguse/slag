// On a CPU a text is the address of its bytes, so it can go wherever an address can go.

interface INamed { NativeString name(); }
struct Named : INamed
{
    NativeString text;
    NativeString name() { return text; }
}
struct Numbered : INamed
{
    int id;
    NativeString name() { return "numbered"; }
}
INamed make(int id, NativeString text)
{
    if (id == 0)
        return Named(text);
    return Numbered(id);
}

int lengthOf(NativeString text)
{
    let bytes = Ptr<uint8_t>(text.getBuffer());
    int n = 0;
    while (bytes[n] != 0)
        n++;
    return n;
}

struct Holder { int id; NativeString text; }
struct Address { int id; uint64_t address; }

static int zero = 0;

void main()
{
    printf("%d %d %d\n", lengthOf(""), lengthOf("one"), lengthOf("\xe3\x81\x82"));
    INamed a = make(zero, "hello");
    INamed b = make(zero + 1, "hello");
    printf("%s %d, %s %d\n", a.name(), lengthOf(a.name()), b.name(), lengthOf(b.name()));

    Holder holder = { 3, "back again" };
    let address = reinterpret<Address>(holder);
    let restored = reinterpret<Holder>(address);
    printf("%s %d\n", restored.text, restored.id);
}
