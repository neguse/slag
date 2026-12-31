// Each type that conforms to an interface has its own associated types, so the name of the interface leads to none of them.
interface IShaped { associatedtype Scalar; int size(); }
interface IWhole : IShaped { associatedtype Part : IShaped; }

IWhole.Part.Scalar result<T : IWhole>(T.Scalar s) { return s; }
int parameter(IWhole.Part.Scalar s) { return 1; }
int method(IWhole.Part p) { return p.size(); }
struct Field { IWhole.Part.Scalar s; }

int only_shaped<T : IShaped>() { return 1; }
int argument() { return only_shaped<IWhole.Part>(); }

// Through a type parameter there is one.
T.Part.Scalar right<T : IWhole>(T.Part.Scalar s) { return s; }
