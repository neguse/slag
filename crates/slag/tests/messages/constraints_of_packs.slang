// What `where` can say about packs and derivatives.
int fewer<each T, each U>(expand each T t, expand each U u) where countof(T) < countof(U) { return 0; }
int turned<each T, each U>(expand each T t, expand each U u) where 2 == countof(U) { return 0; }
int asked<T>(T t) where optional __hasDiffTypeInfo(T) { return 0; }
