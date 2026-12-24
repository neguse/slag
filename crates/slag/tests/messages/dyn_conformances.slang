#language slang 2026
dyn interface IGet { int get(); }

struct Late { int x; int get() { return x; } }
extension Late : IGet { }
struct Any<T> : IGet { T x; int get() { return 1; } }
struct Endless : IGet { int numbers[]; int get() { return 1; } }
[__NonCopyableType]
struct Single { int x; }
struct Owner : IGet { Single single; int get() { return 1; } }
interface IMore<T> : IGet { T more(); }
dyn interface IBoth : IGet { }
