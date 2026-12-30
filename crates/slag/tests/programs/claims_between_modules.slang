// Several modules have extensions for the same types. Which claim counts depends on who asks, and in which order the program comes to them.
import things;
import more;

namespace decided_where_it_is_claimed
{
    extension<T : I2> T : I0 { int m0() { return 4002; } }
    void run() { printf("%d %d %d\n", inside(), f0(S0()), g2(S0())); }
}

namespace own_extensions_first
{
    void run() { printf("%d %d\n", inside(), f3(S1())); }
}

namespace conditions_before_modules
{
    extension<T : I3> T : I2 { int m1() { return 6; } int m2() { return 7; } }
    extension<T : I1> T : I0 { int m0() { return 1; } }
    void run() { printf("%d\n", f0(S2())); }
}

namespace looked_up
{
    extension<T : I0> T : I1 { int m1() { return 1; } }
    // One more function that uses the extension of the other module lets the program come to that one first.
    void run()
    {
        printf("%d %d\n", through2(S1()), f1(S1()));
        printf("%d %d %d\n", f1(S0()), through2(S0()), through0(S0()));
    }
}

namespace replaced
{
    extension S1 : I2 { int m2() { return 11; } int m0() { return 12; } int m1() { return 13; } }
    int g0<T : I2>(T t) { return f0(t); }
    void run() { printf("%d %d\n", g0(S1()), through(S1())); }
}

namespace made_of_each_other
{
    int g0<T : I2>(T t) { return f0(t); }
    void run() { printf("%d %d\n", g0(S1()), through(S1())); }
}

namespace waiting_for_one_answer
{
    extension<T : I0> T : I3 { int m3() { return 9; } }
    int g3<T : I3>(T t) { return f3(t); }
    int both<T : I1 & I2>(T t) { return through(t) * 100 + g3(t); }
    int only_one<T : I1 & I2>(T t) { return through(t); }
    void run() { printf("%d %d\n", both(S0()), only_one(S1())); }
}

namespace not_needed
{
    int g3<T : I1>(T t) { return f3(t); }
    int g4<T : I1 & I3>(T t) { return f4(t); }
    void run()
    {
        G<S0> g = {};
        printf("%d %d\n", g3(g), g4(g));
    }
}

void main()
{
    decided_where_it_is_claimed::run();
    own_extensions_first::run();
    conditions_before_modules::run();
    looked_up::run();
    replaced::run();
    made_of_each_other::run();
    waiting_for_one_answer::run();
    not_needed::run();
}
