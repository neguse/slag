module later;
import things;
public extension Bare : INumber { public int number() { return 2; } }
public extension Free : INumber { public int number() { return 2; } }
public extension Marked : INumber { public int number() { return 3; } }
public extension<T : INoted> T : INumber { public int number() { return noted() + 2; } }
public int bareLater() { return numberOf(Bare()); }
public int freeLater() { return numberOf(Free()); }
public int notedLater() { return numberOf(Noted()); }
