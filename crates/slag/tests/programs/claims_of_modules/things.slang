module things;
public interface INumber { public int number(); }
public interface IOther : INumber { public int other(); }
public interface IMarked { public int marked(); }
public interface INoted { public int noted(); }
public struct Bare { public int v; public __init() { v = 0; } }
public struct Free { public int v; public __init() { v = 0; } }
public struct Own : INumber { public int v; public __init() { v = 0; } public int number() { return 5; } }
public struct Wide : IOther { public int v; public __init() { v = 0; } public int number() { return 6; } public int other() { return 60; } }
public struct Marked : IMarked { public int v; public __init() { v = 0; } public int marked() { return 50; } }
public struct Noted : INoted, IMarked { public int v; public __init() { v = 0; } public int marked() { return 70; } public int noted() { return 80; } }
public int numberOf<T : INumber>(T t) { return t.number(); }
public int ownHere() { return numberOf(Own()); }
public int wideHere() { return numberOf(Wide()); }
