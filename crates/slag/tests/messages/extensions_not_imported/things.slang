module things;
public struct Thing { public int x; }
public interface IAnswer { public int value(); }
public int ask<T : IAnswer>(T t) { return t.value(); }
