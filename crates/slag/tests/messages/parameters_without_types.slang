int first<let N>() { return N; }
func second(x) -> int { return x; }
func third(a: int, inout b) {}
func fourth(int) {}

enum Wrong { Value }
void fails() throws Wrong { throw Wrong.Value; }
void catches()
{
    do { try fails(); } catch (e) {}
}
// The property says the type here.
struct Cell { int x; property int value { get { return x; } set(v) { x = v; } } }
