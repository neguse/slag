#lang 2026

// Each call makes a pack that is twice as long.
Tuple<expand each T, expand each T> twice<each T>(Tuple<expand each T> t) { return concat(t, t); }

void test()
{
    let a = twice(twice(twice(twice(makeTuple(1, 2)))));
    let b = twice(twice(twice(twice(a))));
    let c = twice(twice(twice(twice(b))));
    let d = twice(twice(twice(c)));
    let e = twice(d);
    let f = twice(e);
}
