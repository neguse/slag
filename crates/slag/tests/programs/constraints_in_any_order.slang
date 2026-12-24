// The constraints of an interface can need what others say, wherever these are written.

interface IContext
{
    int value();
}
interface IStage<T> where T : IContext
{
    associatedtype Out : IContext;
    Out run(T context);
}

interface ILayout
{
    // Each stage takes what the one behind it gives.
    associatedtype Last : IStage<Middle.Out>;
    associatedtype Middle : IStage<First.Out>;
    associatedtype First : IStage<Start>;
    associatedtype Start : IContext;

    // Only the equation says that this one is a context.
    associatedtype Other : IStage<Alias>;
    associatedtype Again : IStage<Alias>;
    associatedtype Alias;
    __constraint Alias == First.Out;

    Start start();
    First first();
    Middle middle();
    Last last();
    Other other();
    Again again();
}

int through<L : ILayout>(L layout)
{
    let a = layout.first().run(layout.start());
    let b = layout.middle().run(a);
    let c = layout.last().run(b);
    let d = layout.other().run(a);
    let e = layout.again().run(a);
    return c.value() * 10000 + d.value() * 100 + e.value();
}

struct Number : IContext
{
    int number;
    int value() { return number; }
}
struct Square : IContext
{
    int side;
    int value() { return side * side; }
}
struct Adds<T : IContext> : IStage<T>
{
    int more;
    typealias Out = Square;
    Square run(T context) { return { context.value() + more }; }
}
struct Doubles<T : IContext> : IStage<T>
{
    typealias Out = Number;
    Number run(T context) { return { context.value() * 2 }; }
}

struct Layout : ILayout
{
    typealias Start = Number;
    typealias First = Adds<Number>;
    typealias Middle = Doubles<Square>;
    typealias Last = Adds<Number>;
    typealias Other = Doubles<Square>;
    typealias Again = Adds<Square>;
    typealias Alias = Square;

    Number start() { return { 1 }; }
    Adds<Number> first() { return { 1 }; }
    Doubles<Square> middle() { return { }; }
    Adds<Number> last() { return { 3 }; }
    Doubles<Square> other() { return { }; }
    Adds<Square> again() { return { 2 }; }
}

void main()
{
    Layout layout;
    printf("%d\n", through(layout));
}
