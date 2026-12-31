// A general extension can ask for something about a type that is made of the one that it extends.
interface IOwn { int own(); }
interface IFirst { int first(); }
interface ISecond { int second(); }
interface IThird { int third(); }
struct Box<U> { U u; }
struct Pair<U> { U u; }
struct Thing : IOwn { int own() { return 5; } }

// What a box can do depends on what is in it. Upstream does not know that yet when it asks, and takes the other extension.
extension<U : IOwn> Box<U> : IFirst { int first() { return u.own() + 100; } }
extension<T : IOwn> T : ISecond where Box<T> : IFirst { int second() { return 1; } }
extension<T : IOwn> T : ISecond { int second() { return 2; } }

// What a pair can do depends on nothing, so that the first extension counts.
extension<U> Pair<U> : IFirst { int first() { return 200; } }
extension<T : IOwn> T : IThird where Pair<T> : IFirst { int third() { return 3; } }
extension<T : IOwn> T : IThird { int third() { return 4; } }

int first<T : IFirst>(T t) { return t.first(); }
int second<T : ISecond>(T t) { return t.second(); }
int third<T : IThird>(T t) { return t.third(); }

void main()
{
    Thing thing = {};
    Pair<Thing> pair = { thing };
    printf("%d %d %d\n", second(thing), third(thing), first(pair));
}
