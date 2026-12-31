// Each of these questions leads to the same one about a bigger type. The search for an answer has to end all the same.
interface IFirst { int first(); }
interface ISecond { int second(); }
interface IThird { int third(); }
struct Box<U> { U u; }
extension<U : IFirst> Box<U> : ISecond { int second() { return u.first(); } }
extension<T : IMissing> T : IThird where Box<T> : ISecond { int third() { return 1; } }
extension<T : IMissing> T : IFirst { int first() { return 3; } }
struct Own { }
int ask<T : IThird>(T t) { return t.third(); }
int start() { Own own; return ask(own); }
