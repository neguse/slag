// Counts the bytes that a process has from `malloc`, for `tools/cost.cpp`.
//
//     clang -O2 -dynamiclib tools/heap.c -o heap.dylib
//     DYLD_INSERT_LIBRARIES=heap.dylib cost ...
//
// Only macOS puts these functions in the place of its own.
#include <malloc/malloc.h>
#include <stdatomic.h>
#include <stdlib.h>

static _Atomic long live, peak;

static void add(long bytes) {
    const long now = atomic_fetch_add(&live, bytes) + bytes;
    long old = atomic_load(&peak);
    while (now > old && !atomic_compare_exchange_weak(&peak, &old, now)) {
    }
}

static long size_of(const void *p) { return p ? (long)malloc_size(p) : 0; }

/// Begins to look for the peak, and gives the bytes that there are now.
long heap_mark(void) {
    const long now = atomic_load(&live);
    atomic_store(&peak, now);
    return now;
}

long heap_peak(void) { return atomic_load(&peak); }

static void *my_malloc(size_t n) {
    void *p = malloc(n);
    add(size_of(p));
    return p;
}

static void *my_calloc(size_t n, size_t size) {
    void *p = calloc(n, size);
    add(size_of(p));
    return p;
}

static void my_free(void *p) {
    add(-size_of(p));
    free(p);
}

static void *my_realloc(void *p, size_t n) {
    const long old = size_of(p);
    void *q = realloc(p, n);
    if (q && q != p) {
        // While a block moves, both are there.
        add(size_of(q));
        add(-old);
    } else if (q) {
        add(size_of(q) - old);
    }
    return q;
}

static int my_posix_memalign(void **p, size_t align, size_t n) {
    const int error = posix_memalign(p, align, n);
    if (!error) add(size_of(*p));
    return error;
}

static void *my_aligned_alloc(size_t align, size_t n) {
    void *p = aligned_alloc(align, n);
    add(size_of(p));
    return p;
}

#define INSTEAD(function)                                                                                                       \
    __attribute__((used, section("__DATA,__interpose"))) static const void *const instead_of_##function[] = {(void *)my_##function, \
                                                                                                             (void *)function};
INSTEAD(malloc)
INSTEAD(calloc)
INSTEAD(free)
INSTEAD(realloc)
INSTEAD(posix_memalign)
INSTEAD(aligned_alloc)
