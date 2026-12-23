enum Err { Bad }
enum Other { Worse }
struct Box { int x; property int half { get { return x / 2; } } }
int f(int n) throws Err { if (n == 1) throw Err.Bad; return n; }
int plain(int n) { return n; }
int uncovered() throws Err { return f(1); }
int uncaught() { return try f(1); }
int thrown() { throw Err.Bad; }
int other() throws Other { return try f(1); }
int mixed() throws Other { throw Err.Bad; }
int nothing() throws Err { return try plain(1); }
int member(Box b) throws Err { return try b.half; }
int around() throws Err { return try (f(1)); }
void late() throws Err { defer { try f(1); } defer { throw Err.Bad; } }
int unused() { do { return try f(1); } catch (e : Other) { return 1; } }
interface IStep { int step() throws Err; int stay(); }
struct Loud : IStep { int step() throws Other { return 1; } int stay() throws Err { return 1; } }
void main() { let a = f(1); }
