// targets: spirv
struct Pair<int X, int Y> {}
struct Filled<T, U = int> {}
struct Rest<int X, int Y, each U> {}

typealias One = Pair<1>;
typealias Three = Pair<1, 2, 3>;
typealias None = Filled<>;
typealias Short = Rest<1>;
typealias Bare = Pair;
