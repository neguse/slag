// A call can leave out an argument of a method that the type lacks. The type is what has to be repaired.
interface INamed { int id(int offset = 5); }
struct Named : INamed { }
int use(Named n) { return n.id(); }
