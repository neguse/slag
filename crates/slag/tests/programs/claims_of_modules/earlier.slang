module earlier;
import things;
public extension Bare : INumber { public int number() { return 1; } }
public extension Free : INumber { public int number() { return 1; } }
public extension<T : IMarked> T : INumber { public int number() { return marked() + 1; } }
public int bareEarlier() { return numberOf(Bare()); }
public int freeEarlier() { return numberOf(Free()); }
public int notedEarlier() { return numberOf(Noted()); }
