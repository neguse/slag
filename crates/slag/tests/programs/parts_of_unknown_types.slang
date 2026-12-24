// What an associated type is can depend on a value, and variables can have a type that contains it.

interface IHandle { int id(); }
struct File : IHandle { int number; int id() { return number; } }
struct Socket : IHandle { float pad[3]; int number; int id() { return number + 1000; } }

interface IMaker
{
    associatedtype Product : IHandle;
    Product make(int number);
    Ref<Product> shared();
}

static File oneFile;
static Socket oneSocket;
struct FileMaker : IMaker
{
    typealias Product = File;
    File make(int number) { return File(number); }
    Ref<File> shared() { return oneFile; }
}
struct SocketMaker : IMaker
{
    typealias Product = Socket;
    Socket make(int number) { Socket s = {}; s.number = number; return s; }
    Ref<Socket> shared() { return oneSocket; }
}

static int kind = 0;
static int calls = 0;
IMaker maker()
{
    calls++;
    if (kind == 0)
        return FileMaker();
    return SocketMaker();
}

struct Box<T> { int count; T value; T more[2]; }
void add<T : IHandle>(inout Box<T> box) { box.count += box.value.id(); }
void swap<T : IHandle>(inout T a, inout T b) { T t = a; a = b; b = t; }

void main()
{
    for (kind = 0; kind < 2; kind++)
    {
        let m = maker();
        Box<m.Product> box;
        box.count = 7;
        box.value = m.make(5);
        box.more[0] = m.make(6);
        box.more[1] = m.make(8);
        printf("%d: %d %d %d\n", box.count, box.value.id(), box.more[0].id(), box.more[1].id());
        add(box);
        swap(box.value, box.more[1]);
        printf("%d: %d %d\n", box.count, box.value.id(), box.more[1].id());
        int last = calls - kind;
        box.more[last] = m.make(20);
        printf("%d\n", box.more[1].id());

        oneFile.number = 1;
        oneSocket.number = 2;
        calls = kind;
        let h = maker().shared();
        printf("%d %d\n", h.id(), calls);
        calls = 1 + kind;
    }
}
