// Types that the numbers of an enumeration cannot have.
struct Name { }
interface IShape { }
enum Part : float { Half, Whole = 2 }
enum Named : Name { First, Second = 2 }
enum Picture : Texture2D { Front }
enum Shape : IShape { Disc }
enum Several : int, uint { One }
enum Pair : int2 { Both }
struct Holder<T> { enum Inner : T { One }; }
int main() { return int(Part::Whole) + int(Named::Second); }
