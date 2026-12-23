// Modules of the library have to be imported, and some may still change.
import slang.functional;
import slang.nothing;

void test()
{
    int3(1, 2, 3).map((int x) => x + 1);
}
