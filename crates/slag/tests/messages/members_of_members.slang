interface IShaped { associatedtype Scalar; }
interface IWhole : IShaped { associatedtype Part : IShaped; }
T.Part.Scalar take<T : IWhole>(T.Scalar s) { return s; }
T.Part.Scalar same<T : IWhole>(T.Part.Scalar s) { return s; }
