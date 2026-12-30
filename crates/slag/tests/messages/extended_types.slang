#lang 2026
interface I { associatedtype R; int m(); }
interface J { int n(); }
interface G<T> { T value(); }
struct A : I { typealias R = int; int k; int m() { return k; } }

// Nothing is of an interface itself, so an extension is for the types that conform to it.
extension I { int more() { return m() + 1; } }
extension I & J { int both() { return m() + n(); } }
extension<T> G<T> { T again() { return value(); } }

// Without a constraint an extension would be for every type there is.
extension<T> T { int all() { return 1; } }
extension<T> T : J { int n() { return 1; } }
extension<each T : I> T { int many() { return 1; } }

typealias F = functype (int) -> int;
extension F { int call() { return 1; } }

// These say for which types they are.
extension<T> T where T : I { int right() { return m(); } }
extension<T : I & J> T { int right_as_well() { return m() + n(); } }

// Only the members of a type know what `This` is.
extension This { }
interface K : This { }
struct Q<T> : I where T == This { typealias R = int; int m() { return 1; } }
