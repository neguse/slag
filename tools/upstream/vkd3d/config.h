// What `configure` would write for the few files that `tools/upstream/vkd3d.py` compiles, on macOS and Linux.
#define PACKAGE_NAME "vkd3d"
#define PACKAGE_STRING PACKAGE_NAME " " PACKAGE_VERSION
// `tools/d3d12-run.c` opens the driver itself, so nothing looks for this one.
#define SONAME_LIBVULKAN ""

#define HAVE_ATOMIC_EXCHANGE_N 1
#define HAVE_BUILTIN_ADD_OVERFLOW 1
#define HAVE_BUILTIN_CLZ 1
#define HAVE_BUILTIN_CTZ 1
#define HAVE_BUILTIN_POPCOUNT 1
#define HAVE_DLFCN_H 1
#define HAVE_PTHREAD_H 1
#define HAVE_STRTOF_L 1
#define HAVE_SYNC_ADD_AND_FETCH 1
#define HAVE_SYNC_BOOL_COMPARE_AND_SWAP 1
#define HAVE_SPIRV_UNIFIED1_GLSL_STD_450_H 1
#define HAVE_SPIRV_UNIFIED1_SPIRV_H 1
#ifdef __APPLE__
#define HAVE_PTHREAD_SETNAME_NP_1 1
#define HAVE_PTHREAD_THREADID_NP 1
#define HAVE_XLOCALE_H 1
#else
#define _GNU_SOURCE 1
#define HAVE_DECL_PROGRAM_INVOCATION_NAME 1
#define HAVE_GETTID 1
#define HAVE_PTHREAD_SETNAME_NP_2 1
#endif
