module wanted;
public interface IShape { int id(); }
public interface INamed : IShape { int name(); }
// Nobody supplies these.
public extern static const int missing;
public extern int missingFunction(int x);
public extern struct MissingType : INamed;
public int noBody(int x);
// What the other module has does not fit.
public extern static const int number;
public extern int function(int x);
public extern struct Fields { public int a; public float b; }
public extern struct Promise : INamed;
public extern static const int late;
// Two modules supply these.
public extern static const int twice;
public extern int twiceFunction(int x) { return x; }
// Nobody uses this one, so nobody has to supply it.
public extern static const int unused;
