// Modules that say in different ways how one type conforms to an interface. The whole program uses one of them.
import things;
import earlier;
import later;

extension Free : INumber { int number() { return 9; } }
extension Own : INumber { int number() { return 8; } }
extension Wide : INumber { int number() { return 7; } }
int here<T : INumber>(T t) { return t.number(); }
int other<T : IOther>(T t) { return t.number() * 100 + t.other(); }

void main()
{
    // Of the modules that are imported the last one counts, but what the program itself says goes before that.
    printf("%d %d %d %d\n", numberOf(Bare()), here(Bare()), bareEarlier(), bareLater());
    printf("%d %d %d %d\n", numberOf(Free()), here(Free()), freeEarlier(), freeLater());

    // An extension is further away than what a type itself claims.
    printf("%d %d %d\n", numberOf(Own()), here(Own()), ownHere());
    printf("%d %d %d %d\n", numberOf(Wide()), here(Wide()), wideHere(), other(Wide()));

    // An extension of the type goes before those of all types, and of these the one whose interface the type has first.
    printf("%d %d\n", numberOf(Marked()), here(Marked()));
    printf("%d %d %d %d\n", numberOf(Noted()), here(Noted()), notedEarlier(), notedLater());
}
