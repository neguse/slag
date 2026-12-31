// A vector has elements like an array, so a struct cannot be an element of a vector in it.
struct Turn { vector<Turn, 2> parts; }
struct Outer { matrix<Inner, 2, 2> parts; }
struct Inner { Outer outer; }

Turn start() { Turn turn = 1; return turn; }
