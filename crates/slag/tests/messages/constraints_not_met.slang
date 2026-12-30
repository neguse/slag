// Constraints that the caller sees to be wrong, or that nobody can fulfil.
interface INumber { associatedtype Half; }
struct Whole : INumber { typealias Half = float; }
struct Name { int length; }
struct Box<T> { struct Lid { }; }
void halves<T : INumber>(T t) where T.Half == int { }
void equal<T, U>(T t, U u) where T == U { }
void inside<T>() where T == Box<T>.Lid { }
void itself<T>() where T == Box<T> { }
T converted<T, U>(U u) where T(U) { return T(u); }
struct Sorted<T : IComparable> { T t; }
interface ICounted { }
extension int : ICounted { }
void counted<T : ICounted>(T t) { }
void counts<T : ICounted & __BuiltinFloatingPointType>(T t) { }
void main()
{
    Whole whole;
    Name name;
    halves(name);
    halves(whole);
    halves<Name>(name);
    equal(1, 2.0f);
    equal<int, float>(1, 2);
    inside<int>();
    itself<int>();
    converted<int>(name);
    converted<Name, int>(1);
    Sorted<Name> sorted;
    // An 'int' could be counted, but a 'uint' does not become one by itself.
    counted(1u);
    // An 'int' could be counted, but no conversion makes a 'float' of a 'bool' by itself.
    counts(true);
    // Each of the two could be had from an 'int', but no type has both.
    counts(1);
}
