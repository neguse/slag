// 'void' says that there is no value, so nothing can hold one.
typedef void Nothing;
struct Hollow
{
    void part;
    Nothing named;
    property void both { get { return; } }
    __subscript(int i) -> void { get { return; } }
}
cbuffer Loose { void first; float second; }
static void kept;
groupshared void shared;
void several(int a, void b) {}
void unnamed(int a, void) {}
void later(void a = void()) {}
interface IShape { void area(void a, int b); }
void list(void a[2]) {}

void main()
{
    void local;
    let made = void();
    let call = (void a) => 1;
    // These say nothing about a value.
    let dropped = (void)1;
    void* place = nullptr;
    int size = sizeof(void);
    none();
    Tuple<int, void> pair = makeTuple(1, (void)2);
}
void none(void) {}
