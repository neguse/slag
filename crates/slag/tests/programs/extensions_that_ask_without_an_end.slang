// Every box is an `IOwn`, so that the extension for `IThird` asks about a box in a box, and so on. The first levels have the answer.
interface IOwn { int own(); }
interface IFirst { int first(); }
interface ISecond { int second(); }
interface IThird { int third(); }
struct Box<U> { U u; }
struct Thing : IOwn { int own() { return 5; } }
extension<U> Box<U> : IOwn { int own() { return 1; } }
extension<U : IFirst> Box<U> : ISecond { int second() { return u.first() * 10; } }
extension<T : IOwn> T : IThird where Box<T> : ISecond { int third() { Box<T> box = { this }; return box.second() + 7; } }
extension<T : IOwn> T : IFirst { int first() { return own() + 3; } }

int third<T : IThird>(T t) { return t.third(); }

void main()
{
    Thing thing = {};
    Box<Thing> box = { thing };
    printf("%d %d\n", third(thing), third(box));
}
