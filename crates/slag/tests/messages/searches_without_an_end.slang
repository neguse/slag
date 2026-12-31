// Whether a type conforms leads to the same question for bigger and bigger types, on more ways than anybody can try.
interface IPart { associatedtype Part; int size(); }
interface ILink : IPart { associatedtype Next : ILink; int next(); }
struct Wrap<T : IPart> : IPart { T inner; typealias Part = T; int size() { return 1; } }

extension<T : IPart> T : ILink where Wrap<T> : ILink where T : IPart where T.Part == Wrap<T.Part>
{
    typealias Next = Wrap<T>;
    int next() { return 2; }
}

struct End : ILink { typealias Next = Wrap<End>; int next() { return 3; } }

// What follows from the search is not reported, but what has nothing to do with it is.
int other() { return missing; }
