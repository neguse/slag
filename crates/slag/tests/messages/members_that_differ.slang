// A type has something with the right name, but it does not do what the interface asks for.
interface ISized { property int size { get; } }
interface IResizable { property int size { get; set; } }
interface IWritten { property int size { get; [nonmutating] set; } }
interface IPlaced { property int size { ref; } }
interface IRow { __subscript(int index) -> int { get; } }
interface ITable { __subscript(int index) -> int { get; set; } }
interface IRunning { int run(int a); }
interface ILimited { static const int limit; }
interface IUnit { associatedtype Unit; }
interface IMade { __init(int a); }

struct Wide : ISized { float4 size; }
struct Method : ISized { int size() { return 1; } }
struct Locked : IResizable { const int size; }
struct Read : IResizable { property int size { get { return 1; } } }
struct Placed : IPlaced { property int size { get { return 1; } set {} } }
struct Held : IPlaced { uint size; }
struct Stored : IWritten { int size; }

struct Pair : IRow { __subscript(int x, int y) -> int { get { return x; } } }
struct Vectors : IRow { __subscript(int i) -> float4 { get { return i; } } }
struct Several : ITable
{
    __subscript(uint i) -> int { get { return 1; } }
    __subscript(uint8_t i) -> int { get { return 2; } set {} }
    __subscript(int x, int y) -> int { get { return 3; } }
}
extension float4x4 : IRow {}
extension<T> Ptr<T> : IRow {}
interface ILoading { int Load(int index); }
extension<T> StructuredBuffer<T> : ILoading {}

struct Named : IRunning { typealias run = int; }
struct Twice : IRunning
{
    int run() { return 1; }
    int run(int a, int b) { return 1; }
}
struct Real : ILimited { static const float limit = 1; }
struct Loose : ILimited { static let limit : int = 1; }
struct Typed : IUnit { int Unit; }
struct Made : IMade { __init(ISized a) {} }

// The member may stand anywhere in the type.
struct Later : ISized {}
extension Later { property float4 size { get { return 1; } } }

// What is wrong with the type of a member says nothing about the requirement.
struct Unknown : ISized { Missing size; }
