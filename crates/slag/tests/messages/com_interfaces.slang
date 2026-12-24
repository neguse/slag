[COM("01234567-89ab-cdef-0123-456789abcdef")]
interface IObject
{
    int count();
}
[COM("01234567-89ab-cdef-0123-456789abcdee")]
interface IWithType
{
    associatedtype Element;
    int count();
}
[COM("0123")]
interface IShort { int count(); }

interface IDerived : IObject { int more(); }

struct Plain : IObject
{
    int count() { return 1; }
}
