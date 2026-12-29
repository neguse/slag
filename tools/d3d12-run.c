// Runs DXIL containers on a Direct3D 12 device with the resources that a plan describes, and prints what they leave behind.
//
//     cl /O2 tools\d3d12-run.c d3d12.lib dxgi.lib dxguid.lib
//     d3d12-run <plan> [<adapter>]
//     d3d12-run --name [<adapter>]
//
// The adapter is a number, or `warp` for the renderer of Windows that needs no GPU. Without it the first one is taken. `--name` prints its name.
// On other systems vkd3d stands in for Direct3D 12, and the adapter is the library of a driver for Vulkan. `tools/upstream/vkd3d.py` builds that program.
//
// A plan is a text file. Each line is one command, and single spaces separate its words.
//
//     buffer <name> <bytes> [<data>]
//     texture <name> <shape> <format> <width> <height> <depth> <layers> <levels> <samples> <use>
//     texels <name> <layer> <level> <data>
//     view <name> <buffer> <format>
//     elements <name> <buffer> <stride> [<buffer>]
//     sampler <name> <word>...
//     handle <buffer> <offset> <class> <name>
//     program <name> <file>
//     compute <job> <program> <groups x> <y> <z>
//     draw <job> <program of the vertex shader> <program of the pixel shader or -> <vertices> <instances> <primitive>
//     mesh <job> <program of the mesh shader> <program of the pixel shader or -> <groups x> <y> <z>
//     amplify <job> <program of the amplification shader>
//     attribute <job> <semantic> <vertex format> <buffer> <offset> <stride>
//     target <job> <index or depth> <texture>
//     set <job> <class> <register> <space> <name>
//     run <job>
//     show <buffer>
//
// - `<data>` is hexadecimal bytes without spaces, or `@` and the path of a file. What it leaves open is zero. Data that is too long loses its end.
// - `<shape>` is 1d, 2d, 3d or cube. A cube counts its faces as layers, and `-` means that the texture is not an array.
// - A texture with several samples has the texels of all samples side by side. All of them have to be equal, because Direct3D copies nothing into such textures.
// - `<use>` joins read, write and target with `+`.
// - `<class>` is the letter of the registers: b, t, u or s.
// - `view` lets a shader read or write a buffer as texels, and `elements` as structures of a size. The second buffer holds the number that such a buffer counts with.
// - The words of a sampler are linear or point, repeat, clamp or mirror, and the name of a comparison such as less.
// - `handle` writes the number that a descriptor has in the heap into 8 bytes of a buffer.
// - `amplify` puts an amplification shader before the mesh shader of a job, which then starts groups of the first one.
// - `show` prints `<name> <hexadecimal bytes>`.
//
// The container itself says which registers it needs. A job that asks for a register that no line sets does not run.
// The exit code is 1 for a mistake in the plan, 2 without a device, 3 when a job lacks something, a container has no usable form, or the device reports an error or needs too much time, and 4 when the device lacks what a container or a resource needs.
#include <float.h>
#include <math.h>
#include <stdarg.h>
#include <stdbool.h>
#include <stdint.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <time.h>

#define COBJMACROS
#ifdef _WIN32
#include <windows.h>
#include <d3d12.h>
#include <dxgi1_4.h>
static void rest(void) { Sleep(1); }
#else
#include <dlfcn.h>
#include <unistd.h>
#include <vkd3d.h>
static void rest(void) { usleep(200); }
#endif

enum { WRONG = 1, NO_DEVICE = 2, BROKEN = 3, LACKING = 4 };

static void fail(int code, const char *format, ...) {
    va_list args;
    va_start(args, format);
    vfprintf(stderr, format, args);
    va_end(args);
    fputc('\n', stderr);
    fflush(stderr);
    // A device that is still busy must not keep the program from ending.
    _Exit(code);
}

/// Memory that lives as long as the program, which runs one plan.
static void *room(size_t count, size_t size) {
    void *made = calloc(count ? count : 1, size);
    if (!made) fail(BROKEN, "no memory");
    return made;
}

static ID3D12Device *device;
static ID3D12CommandQueue *queue;
static ID3D12Fence *fence;
static char adapter[256];

/// The seconds that one run may take. A loop without an end would keep the device from everybody else.
/// A processor in the place of a device is many times slower, and it still has time for others.
static int longest = 10;
enum { LONGEST_ON_PROCESSOR = 120 };

static void must(HRESULT result, const char *what) {
    if (SUCCEEDED(result)) return;
    HRESULT why = device ? ID3D12Device_GetDeviceRemovedReason(device) : S_OK;
    if (FAILED(why)) fail(BROKEN, "%s: the device is lost (%08x)", what, (unsigned)why);
    fail(BROKEN, "%s: error %08x", what, (unsigned)result);
}

#ifdef _WIN32
static void openDevice(const char *asked) {
    IDXGIFactory4 *factory;
    IDXGIAdapter1 *chosen = NULL;
    if (FAILED(CreateDXGIFactory2(0, &IID_IDXGIFactory4, (void **)&factory))) fail(NO_DEVICE, "the system has no DXGI");
    if (asked && !strcmp(asked, "warp")) IDXGIFactory4_EnumWarpAdapter(factory, &IID_IDXGIAdapter1, (void **)&chosen);
    else IDXGIFactory4_EnumAdapters1(factory, asked ? (UINT)atoi(asked) : 0, &chosen);
    if (!chosen) fail(NO_DEVICE, "no adapter %s", asked ? asked : "0");
    DXGI_ADAPTER_DESC1 desc;
    IDXGIAdapter1_GetDesc1(chosen, &desc);
    WideCharToMultiByte(CP_UTF8, 0, desc.Description, -1, adapter, sizeof adapter, NULL, NULL);
    if (desc.Flags & DXGI_ADAPTER_FLAG_SOFTWARE) longest = LONGEST_ON_PROCESSOR;
    HRESULT made = D3D12CreateDevice((IUnknown *)chosen, D3D_FEATURE_LEVEL_11_0, &IID_ID3D12Device, (void **)&device);
    if (FAILED(made)) fail(NO_DEVICE, "%s has no Direct3D 12: error %08x", adapter, (unsigned)made);
}

static HRESULT serialize(const D3D12_ROOT_SIGNATURE_DESC *desc, ID3DBlob **made, ID3DBlob **why) {
    return D3D12SerializeRootSignature(desc, D3D_ROOT_SIGNATURE_VERSION_1, made, why);
}
#else
static HRESULT ignore(HANDLE event) { (void)event; return S_OK; }

static PFN_vkGetInstanceProcAddr functions;
static PFN_vkCreateDevice create;
static PFN_vkEnumerateDeviceExtensionProperties extensions;

/// vkd3d asks for some extensions in any case, and a driver may leave out the name of one that has become a part of Vulkan itself.
static VKAPI_ATTR VkResult VKAPI_CALL createWithKnown(VkPhysicalDevice from, const VkDeviceCreateInfo *info, const VkAllocationCallbacks *memory, VkDevice *made) {
    uint32_t count = 0;
    extensions(from, NULL, &count, NULL);
    VkExtensionProperties *known = room(count, sizeof *known);
    extensions(from, NULL, &count, known);
    const char **names = room(info->enabledExtensionCount, sizeof *names);
    VkDeviceCreateInfo changed = *info;
    changed.ppEnabledExtensionNames = names;
    changed.enabledExtensionCount = 0;
    for (uint32_t i = 0; i < info->enabledExtensionCount; i++)
        for (uint32_t k = 0; k < count; k++)
            if (!strcmp(known[k].extensionName, info->ppEnabledExtensionNames[i])) names[changed.enabledExtensionCount++] = info->ppEnabledExtensionNames[i];
    return create(from, &changed, memory, made);
}

static VKAPI_ATTR PFN_vkVoidFunction VKAPI_CALL functionOf(VkInstance instance, const char *name) {
    PFN_vkVoidFunction found = functions(instance, name);
    if (!found || strcmp(name, "vkCreateDevice")) return found;
    create = (PFN_vkCreateDevice)found;
    extensions = (PFN_vkEnumerateDeviceExtensionProperties)functions(instance, "vkEnumerateDeviceExtensionProperties");
    return (PFN_vkVoidFunction)createWithKnown;
}

static void openDevice(const char *asked) {
    void *library = asked ? dlopen(asked, RTLD_NOW | RTLD_LOCAL) : NULL;
    if (!library) fail(NO_DEVICE, "no driver for Vulkan: %s", asked ? asked : "an argument has to name it");
    // The loader has the first name. A driver by itself can have only the second one.
    functions = (PFN_vkGetInstanceProcAddr)dlsym(library, "vkGetInstanceProcAddr");
    if (!functions) functions = (PFN_vkGetInstanceProcAddr)dlsym(library, "vk_icdGetInstanceProcAddr");
    if (!functions) fail(NO_DEVICE, "%s is no driver for Vulkan", asked);
    struct vkd3d_application_info app = {VKD3D_STRUCTURE_TYPE_APPLICATION_INFO, .api_version = VKD3D_API_VERSION_2_2};
    struct vkd3d_instance_create_info instance = {VKD3D_STRUCTURE_TYPE_INSTANCE_CREATE_INFO, &app, .pfn_signal_event = ignore, .wchar_size = sizeof(WCHAR),
        .pfn_vkGetInstanceProcAddr = functionOf};
    struct vkd3d_device_create_info info = {VKD3D_STRUCTURE_TYPE_DEVICE_CREATE_INFO, .minimum_feature_level = D3D_FEATURE_LEVEL_11_0, .instance_create_info = &instance};
    HRESULT made = vkd3d_create_device(&info, &IID_ID3D12Device, (void **)&device);
    if (FAILED(made)) fail(NO_DEVICE, "vkd3d makes no device with %s: error %08x", asked, (unsigned)made);
    VkPhysicalDeviceDriverProperties driver = {VK_STRUCTURE_TYPE_PHYSICAL_DEVICE_DRIVER_PROPERTIES};
    VkPhysicalDeviceProperties2 properties = {VK_STRUCTURE_TYPE_PHYSICAL_DEVICE_PROPERTIES_2, &driver};
    VkInstance parent = vkd3d_instance_get_vk_instance(vkd3d_instance_from_device(device));
    PFN_vkGetPhysicalDeviceProperties2 ask = (PFN_vkGetPhysicalDeviceProperties2)functions(parent, "vkGetPhysicalDeviceProperties2");
    if (ask) ask(vkd3d_get_vk_physical_device(device), &properties);
    if (properties.properties.deviceType == VK_PHYSICAL_DEVICE_TYPE_CPU) longest = LONGEST_ON_PROCESSOR;
    snprintf(adapter, sizeof adapter, "vkd3d with %s on %s", driver.driverName, properties.properties.deviceName);
}

static HRESULT serialize(const D3D12_ROOT_SIGNATURE_DESC *desc, ID3DBlob **made, ID3DBlob **why) {
    return vkd3d_serialize_root_signature(desc, D3D_ROOT_SIGNATURE_VERSION_1, made, why);
}
#endif

/// What the device can do. A structure that the system does not know yet stays zero.
static struct {
    D3D12_FEATURE_DATA_D3D12_OPTIONS base;
    D3D12_FEATURE_DATA_D3D12_OPTIONS1 waves;
    D3D12_FEATURE_DATA_D3D12_OPTIONS3 inputs;
    D3D12_FEATURE_DATA_D3D12_OPTIONS4 words;
    D3D12_FEATURE_DATA_D3D12_OPTIONS5 rays;
    D3D12_FEATURE_DATA_D3D12_OPTIONS6 rates;
    D3D12_FEATURE_DATA_D3D12_OPTIONS7 mesh;
    D3D12_FEATURE_DATA_D3D12_OPTIONS9 atomics;
    D3D12_FEATURE_DATA_D3D12_OPTIONS11 heaps;
    uint32_t model;
} can;

static void start(const char *asked) {
    openDevice(asked);
#define ASK(feature, into) if (FAILED(ID3D12Device_CheckFeatureSupport(device, feature, &into, sizeof into))) memset(&into, 0, sizeof into)
    ASK(D3D12_FEATURE_D3D12_OPTIONS, can.base);
    ASK(D3D12_FEATURE_D3D12_OPTIONS1, can.waves);
    ASK(D3D12_FEATURE_D3D12_OPTIONS3, can.inputs);
    ASK(D3D12_FEATURE_D3D12_OPTIONS4, can.words);
    ASK(D3D12_FEATURE_D3D12_OPTIONS5, can.rays);
    ASK(D3D12_FEATURE_D3D12_OPTIONS6, can.rates);
    ASK(D3D12_FEATURE_D3D12_OPTIONS7, can.mesh);
    ASK(D3D12_FEATURE_D3D12_OPTIONS9, can.atomics);
    ASK(D3D12_FEATURE_D3D12_OPTIONS11, can.heaps);
    // A system that is older than a shader model does not know the question about it.
    for (uint32_t model = 0x6a; model >= 0x60 && !can.model; model--) {
        D3D12_FEATURE_DATA_SHADER_MODEL highest = {(D3D_SHADER_MODEL)model};
        if (SUCCEEDED(ID3D12Device_CheckFeatureSupport(device, D3D12_FEATURE_SHADER_MODEL, &highest, sizeof highest))) can.model = highest.HighestShaderModel;
    }
    D3D12_COMMAND_QUEUE_DESC desc = {.Type = D3D12_COMMAND_LIST_TYPE_DIRECT};
    must(ID3D12Device_CreateCommandQueue(device, &desc, &IID_ID3D12CommandQueue, (void **)&queue), "a queue");
    must(ID3D12Device_CreateFence(device, 0, D3D12_FENCE_FLAG_NONE, &IID_ID3D12Fence, (void **)&fence), "a fence");
}

typedef struct { const char *name; DXGI_FORMAT format; uint32_t bytes; } Format;
static const Format FORMATS[] = {
    {"r8unorm", DXGI_FORMAT_R8_UNORM, 1}, {"r8snorm", DXGI_FORMAT_R8_SNORM, 1}, {"r8uint", DXGI_FORMAT_R8_UINT, 1}, {"r8sint", DXGI_FORMAT_R8_SINT, 1},
    {"r16unorm", DXGI_FORMAT_R16_UNORM, 2}, {"r16snorm", DXGI_FORMAT_R16_SNORM, 2}, {"r16uint", DXGI_FORMAT_R16_UINT, 2}, {"r16sint", DXGI_FORMAT_R16_SINT, 2}, {"r16float", DXGI_FORMAT_R16_FLOAT, 2},
    {"rg8unorm", DXGI_FORMAT_R8G8_UNORM, 2}, {"rg8snorm", DXGI_FORMAT_R8G8_SNORM, 2}, {"rg8uint", DXGI_FORMAT_R8G8_UINT, 2}, {"rg8sint", DXGI_FORMAT_R8G8_SINT, 2},
    {"r32uint", DXGI_FORMAT_R32_UINT, 4}, {"r32sint", DXGI_FORMAT_R32_SINT, 4}, {"r32float", DXGI_FORMAT_R32_FLOAT, 4},
    {"rg16unorm", DXGI_FORMAT_R16G16_UNORM, 4}, {"rg16snorm", DXGI_FORMAT_R16G16_SNORM, 4}, {"rg16uint", DXGI_FORMAT_R16G16_UINT, 4}, {"rg16sint", DXGI_FORMAT_R16G16_SINT, 4}, {"rg16float", DXGI_FORMAT_R16G16_FLOAT, 4},
    {"rgba8unorm", DXGI_FORMAT_R8G8B8A8_UNORM, 4}, {"rgba8unorm_srgb", DXGI_FORMAT_R8G8B8A8_UNORM_SRGB, 4}, {"rgba8snorm", DXGI_FORMAT_R8G8B8A8_SNORM, 4}, {"rgba8uint", DXGI_FORMAT_R8G8B8A8_UINT, 4}, {"rgba8sint", DXGI_FORMAT_R8G8B8A8_SINT, 4},
    {"bgra8unorm", DXGI_FORMAT_B8G8R8A8_UNORM, 4}, {"rgb10a2unorm", DXGI_FORMAT_R10G10B10A2_UNORM, 4}, {"rgb10a2uint", DXGI_FORMAT_R10G10B10A2_UINT, 4}, {"rg11b10float", DXGI_FORMAT_R11G11B10_FLOAT, 4},
    {"rg32uint", DXGI_FORMAT_R32G32_UINT, 8}, {"rg32sint", DXGI_FORMAT_R32G32_SINT, 8}, {"rg32float", DXGI_FORMAT_R32G32_FLOAT, 8},
    {"rgba16unorm", DXGI_FORMAT_R16G16B16A16_UNORM, 8}, {"rgba16snorm", DXGI_FORMAT_R16G16B16A16_SNORM, 8}, {"rgba16uint", DXGI_FORMAT_R16G16B16A16_UINT, 8}, {"rgba16sint", DXGI_FORMAT_R16G16B16A16_SINT, 8}, {"rgba16float", DXGI_FORMAT_R16G16B16A16_FLOAT, 8},
    {"rgb32uint", DXGI_FORMAT_R32G32B32_UINT, 12}, {"rgb32sint", DXGI_FORMAT_R32G32B32_SINT, 12}, {"rgb32float", DXGI_FORMAT_R32G32B32_FLOAT, 12},
    {"rgba32uint", DXGI_FORMAT_R32G32B32A32_UINT, 16}, {"rgba32sint", DXGI_FORMAT_R32G32B32A32_SINT, 16}, {"rgba32float", DXGI_FORMAT_R32G32B32A32_FLOAT, 16},
    {"depth16unorm", DXGI_FORMAT_D16_UNORM, 2}, {"depth32float", DXGI_FORMAT_D32_FLOAT, 4},
};

static bool isDepth(const Format *f) { return f->format == DXGI_FORMAT_D16_UNORM || f->format == DXGI_FORMAT_D32_FLOAT; }

/// The format in which shaders read a texture. A depth has another one, and the resource itself has none.
static DXGI_FORMAT shownAs(const Format *f) {
    return f->format == DXGI_FORMAT_D16_UNORM ? DXGI_FORMAT_R16_UNORM : f->format == DXGI_FORMAT_D32_FLOAT ? DXGI_FORMAT_R32_FLOAT : f->format;
}

static DXGI_FORMAT storedAs(const Format *f) {
    return f->format == DXGI_FORMAT_D16_UNORM ? DXGI_FORMAT_R16_TYPELESS : f->format == DXGI_FORMAT_D32_FLOAT ? DXGI_FORMAT_R32_TYPELESS : f->format;
}

enum { D1, D2, D3, CUBE };

typedef struct {
    const char *name;
    ID3D12Resource *made;
    /// The bytes of a buffer as the plan says them. What is made is larger, because a view of constants has a multiple of 256.
    size_t size;
    /// The size of an element for structured buffers.
    uint32_t stride;
    ID3D12Resource *counter;
    const Format *format;
    int shape;
    bool isArray, isBuffer, isSampler;
    uint32_t width, height, depth, layers, levels, samples;
    D3D12_SAMPLER_DESC sampler;
} Resource;

static D3D12_HEAP_PROPERTIES heapOf(D3D12_HEAP_TYPE type) { return (D3D12_HEAP_PROPERTIES){.Type = type, .CreationNodeMask = 1, .VisibleNodeMask = 1}; }

static ID3D12Resource *bytesIn(D3D12_HEAP_TYPE type, uint64_t size, D3D12_RESOURCE_STATES state) {
    D3D12_HEAP_PROPERTIES heap = heapOf(type);
    D3D12_RESOURCE_DESC desc = {.Dimension = D3D12_RESOURCE_DIMENSION_BUFFER, .Width = size, .Height = 1, .DepthOrArraySize = 1, .MipLevels = 1, .SampleDesc = {1, 0},
        .Layout = D3D12_TEXTURE_LAYOUT_ROW_MAJOR, .Flags = type == D3D12_HEAP_TYPE_DEFAULT ? D3D12_RESOURCE_FLAG_ALLOW_UNORDERED_ACCESS : D3D12_RESOURCE_FLAG_NONE};
    ID3D12Resource *made;
    must(ID3D12Device_CreateCommittedResource(device, &heap, D3D12_HEAP_FLAG_NONE, &desc, state, NULL, &IID_ID3D12Resource, (void **)&made), "a buffer");
    return made;
}

static ID3D12GraphicsCommandList *begin(void) {
    ID3D12CommandAllocator *from;
    ID3D12GraphicsCommandList *list;
    must(ID3D12Device_CreateCommandAllocator(device, D3D12_COMMAND_LIST_TYPE_DIRECT, &IID_ID3D12CommandAllocator, (void **)&from), "a command allocator");
    must(ID3D12Device_CreateCommandList(device, 0, D3D12_COMMAND_LIST_TYPE_DIRECT, from, NULL, &IID_ID3D12GraphicsCommandList, (void **)&list), "a command list");
    return list;
}

static void finish(ID3D12GraphicsCommandList *list, const char *what) {
    static uint64_t done;
    must(ID3D12GraphicsCommandList_Close(list), what);
    ID3D12CommandList *lists[] = {(ID3D12CommandList *)list};
    ID3D12CommandQueue_ExecuteCommandLists(queue, 1, lists);
    must(ID3D12CommandQueue_Signal(queue, fence, ++done), what);
    for (time_t start = time(NULL); ID3D12Fence_GetCompletedValue(fence) < done; rest())
        if (time(NULL) - start > longest) fail(BROKEN, "%s: the device is not ready after %d seconds", what, longest);
    // A lost device says that everything is done.
    must(ID3D12Device_GetDeviceRemovedReason(device), what);
}

static void change(ID3D12GraphicsCommandList *list, ID3D12Resource *made, D3D12_RESOURCE_STATES from, D3D12_RESOURCE_STATES to) {
    D3D12_RESOURCE_BARRIER barrier = {.Type = D3D12_RESOURCE_BARRIER_TYPE_TRANSITION, .Transition = {made, D3D12_RESOURCE_BARRIER_ALL_SUBRESOURCES, from, to}};
    if (from != to) ID3D12GraphicsCommandList_ResourceBarrier(list, 1, &barrier);
}

static int position(const char *word, const char *const *names, int count) {
    for (int i = 0; i < count; i++) if (!strcmp(names[i], word)) return i;
    return -1;
}

static uint64_t number(const char *word) {
    char *end;
    uint64_t value = strtoull(word, &end, 10);
    if (!*word || *end) fail(WRONG, "'%s' is not a number", word);
    return value;
}

static const Format *formatOf(const char *name) {
    for (size_t i = 0; i < sizeof FORMATS / sizeof *FORMATS; i++) if (!strcmp(FORMATS[i].name, name)) return &FORMATS[i];
    // Direct3D has no texels with numbers of 64 bits.
    if (!strncmp(name, "r64", 3)) fail(LACKING, "Direct3D has no format '%s'", name);
    fail(WRONG, "no format '%s'", name);
    return NULL;
}

static uint8_t *readFile(const char *path, size_t *size) {
    FILE *file = fopen(path, "rb");
    if (!file) fail(WRONG, "%s cannot be read", path);
    size_t space = 1 << 16, used = 0, got;
    uint8_t *bytes = malloc(space + 1);
    while (bytes && (got = fread(bytes + used, 1, space - used, file))) {
        used += got;
        if (used == space) bytes = realloc(bytes, (space *= 2) + 1);
    }
    if (!bytes) fail(BROKEN, "no memory");
    fclose(file);
    bytes[used] = 0;
    *size = used;
    return bytes;
}

/// Puts data where it belongs, as far as there is room.
static void fill(uint8_t *into, size_t size, const char *word) {
    if (*word == '@') {
        size_t given;
        uint8_t *bytes = readFile(word + 1, &given);
        memcpy(into, bytes, given < size ? given : size);
        return;
    }
    for (size_t i = 0; i < size && word[2 * i] && word[2 * i + 1]; i++) {
        unsigned value;
        if (sscanf(word + 2 * i, "%2x", &value) != 1) fail(WRONG, "bad data");
        into[i] = (uint8_t)value;
    }
}

/// Copies bytes into a buffer. The device finds all buffers in the common state, and they return to it after each list.
static void put(ID3D12Resource *into, size_t at, const uint8_t *bytes, size_t size) {
    ID3D12Resource *from = bytesIn(D3D12_HEAP_TYPE_UPLOAD, size, D3D12_RESOURCE_STATE_GENERIC_READ);
    void *mapped;
    must(ID3D12Resource_Map(from, 0, NULL, &mapped), "a buffer to copy from");
    memcpy(mapped, bytes, size);
    ID3D12Resource_Unmap(from, 0, NULL);
    ID3D12GraphicsCommandList *list = begin();
    ID3D12GraphicsCommandList_CopyBufferRegion(list, into, at, from, 0, size);
    finish(list, "a copy");
}

static Resource newBuffer(char **w, int count) {
    Resource r = {.isBuffer = true, .size = number(w[2])};
    size_t size = (r.size + 255) / 256 * 256;
    if (!size) size = 256;
    r.made = bytesIn(D3D12_HEAP_TYPE_DEFAULT, size, D3D12_RESOURCE_STATE_COMMON);
    uint8_t *bytes = room(size, 1);
    if (count > 3) fill(bytes, r.size, w[3]);
    put(r.made, 0, bytes, size);
    return r;
}

static void show(const Resource *r) {
    ID3D12Resource *to = bytesIn(D3D12_HEAP_TYPE_READBACK, (r->size + 255) / 256 * 256 + 256, D3D12_RESOURCE_STATE_COPY_DEST);
    ID3D12GraphicsCommandList *list = begin();
    if (r->size) ID3D12GraphicsCommandList_CopyBufferRegion(list, to, 0, r->made, 0, r->size);
    finish(list, "a copy");
    uint8_t *mapped;
    must(ID3D12Resource_Map(to, 0, NULL, (void **)&mapped), "a buffer to copy into");
    printf("%s ", r->name);
    for (size_t i = 0; i < r->size; i++) printf("%02x", mapped[i]);
    printf("\n");
}

static Resource newTexture(char **w) {
    static const char *SHAPES[] = {"1d", "2d", "3d", "cube"};
    Resource r = {.shape = position(w[2], SHAPES, 4), .isArray = strcmp(w[7], "-"), .format = formatOf(w[3])};
    if (r.shape < 0) fail(WRONG, "no shape '%s'", w[2]);
    r.width = (uint32_t)number(w[4]);
    r.height = (uint32_t)number(w[5]);
    r.depth = (uint32_t)number(w[6]);
    r.layers = r.isArray ? (uint32_t)number(w[7]) : r.shape == CUBE ? 6 : 1;
    r.levels = (uint32_t)number(w[8]);
    r.samples = (uint32_t)number(w[9]);
    D3D12_FEATURE_DATA_FORMAT_SUPPORT known = {shownAs(r.format)}, target = {r.format->format};
    ID3D12Device_CheckFeatureSupport(device, D3D12_FEATURE_FORMAT_SUPPORT, &known, sizeof known);
    ID3D12Device_CheckFeatureSupport(device, D3D12_FEATURE_FORMAT_SUPPORT, &target, sizeof target);
    D3D12_RESOURCE_FLAGS flags = D3D12_RESOURCE_FLAG_NONE;
    if (strstr(w[10], "read") && !(known.Support1 & (D3D12_FORMAT_SUPPORT1_SHADER_LOAD | D3D12_FORMAT_SUPPORT1_SHADER_SAMPLE))) fail(LACKING, "the device cannot read textures of %s", w[3]);
    if (strstr(w[10], "write")) {
        if (!(known.Support1 & D3D12_FORMAT_SUPPORT1_TYPED_UNORDERED_ACCESS_VIEW)) fail(LACKING, "the device cannot write textures of %s", w[3]);
        flags |= D3D12_RESOURCE_FLAG_ALLOW_UNORDERED_ACCESS;
    }
    // Only a clear can fill a texture with several samples, and that needs a target.
    if (strstr(w[10], "target") || r.samples > 1) {
        D3D12_FORMAT_SUPPORT1 needs = isDepth(r.format) ? D3D12_FORMAT_SUPPORT1_DEPTH_STENCIL : D3D12_FORMAT_SUPPORT1_RENDER_TARGET;
        if (!(target.Support1 & needs)) fail(LACKING, "the device cannot draw into textures of %s", w[3]);
        flags |= isDepth(r.format) ? D3D12_RESOURCE_FLAG_ALLOW_DEPTH_STENCIL : D3D12_RESOURCE_FLAG_ALLOW_RENDER_TARGET;
    }
    if (r.samples > 1) {
        D3D12_FEATURE_DATA_MULTISAMPLE_QUALITY_LEVELS levels = {.Format = r.format->format, .SampleCount = r.samples};
        if (FAILED(ID3D12Device_CheckFeatureSupport(device, D3D12_FEATURE_MULTISAMPLE_QUALITY_LEVELS, &levels, sizeof levels)) || !levels.NumQualityLevels)
            fail(LACKING, "the device has no textures of %s with %u samples", w[3], r.samples);
    }
    D3D12_HEAP_PROPERTIES heap = heapOf(D3D12_HEAP_TYPE_DEFAULT);
    D3D12_RESOURCE_DESC desc = {.Dimension = r.shape == D1 ? D3D12_RESOURCE_DIMENSION_TEXTURE1D : r.shape == D3 ? D3D12_RESOURCE_DIMENSION_TEXTURE3D : D3D12_RESOURCE_DIMENSION_TEXTURE2D,
        .Width = r.width, .Height = r.height, .DepthOrArraySize = (UINT16)(r.shape == D3 ? r.depth : r.layers), .MipLevels = (UINT16)r.levels, .Format = storedAs(r.format),
        .SampleDesc = {r.samples, 0}, .Flags = flags};
    must(ID3D12Device_CreateCommittedResource(device, &heap, D3D12_HEAP_FLAG_NONE, &desc, D3D12_RESOURCE_STATE_COMMON, NULL, &IID_ID3D12Resource, (void **)&r.made), w[1]);
    return r;
}

static D3D12_CPU_DESCRIPTOR_HANDLE firstOf(ID3D12DescriptorHeap *heap) {
    // The headers of the systems disagree about the macro for it, but not about the function.
    D3D12_CPU_DESCRIPTOR_HANDLE first;
    heap->lpVtbl->GetCPUDescriptorHandleForHeapStart(heap, &first);
    return first;
}

static ID3D12DescriptorHeap *newHeap(D3D12_DESCRIPTOR_HEAP_TYPE type, uint32_t count, bool isShown) {
    D3D12_DESCRIPTOR_HEAP_DESC desc = {type, count, isShown ? D3D12_DESCRIPTOR_HEAP_FLAG_SHADER_VISIBLE : D3D12_DESCRIPTOR_HEAP_FLAG_NONE};
    ID3D12DescriptorHeap *made;
    must(ID3D12Device_CreateDescriptorHeap(device, &desc, &IID_ID3D12DescriptorHeap, (void **)&made), "a heap of descriptors");
    return made;
}

static float half(uint32_t bits) {
    uint32_t exponent = bits >> 10 & 31, digits = (bits & 1023) | (exponent ? 1024 : 0);
    float value = exponent == 31 ? INFINITY : exponent > 25 ? (float)(digits << (exponent - 25)) : (float)digits / (float)(1 << (25 - (exponent ? exponent : 1)));
    return bits >> 15 ? -value : value;
}

/// The numbers of a texel, as a command wants them that fills a whole texture.
static void numbersOf(const Format *f, const uint8_t *texel, float all[4]) {
    static const char *KINDS[] = {"unorm", "snorm", "uint", "sint", "float"};
    uint32_t parts = !strncmp(f->name, "rgba", 4) ? 4 : !strncmp(f->name, "rgb", 3) ? 3 : !strncmp(f->name, "rg", 2) ? 2 : 1, bytes = f->bytes / parts;
    int is = position(f->name + strspn(f->name, "rgba0123456789"), KINDS, 5);
    if (is < 0 || bytes * parts != f->bytes || bytes == 3) fail(LACKING, "no texture with several samples of %s can be filled", f->name);
    for (uint32_t i = 0; i < parts; i++) {
        uint32_t bits = 0;
        memcpy(&bits, texel + i * bytes, bytes);
        int32_t signed_ = (int32_t)(bits << (32 - 8 * bytes)) >> (32 - 8 * bytes);
        float real;
        memcpy(&real, &bits, 4);
        all[i] = is == 0 ? (float)bits / (float)(bytes == 1 ? 255 : 65535) : is == 1 ? (float)signed_ / (float)(bytes == 1 ? 127 : 32767)
            : is == 2 ? (float)bits : is == 3 ? (float)signed_ : bytes == 2 ? half(bits) : real;
        // The command takes floats for whole numbers too, and not each of these is one.
        if ((is == 2 && (uint32_t)all[i] != bits) || (is == 3 && (int32_t)all[i] != signed_)) fail(LACKING, "no texture with several samples can be filled with %u", bits);
    }
}

static void fillSamples(const Resource *r, uint32_t layer, const char *word) {
    uint32_t bytes = r->format->bytes, count = r->width * r->height * r->samples;
    uint8_t *texels = room(count, bytes);
    fill(texels, (size_t)count * bytes, word);
    for (uint32_t i = 1; i < count; i++) if (memcmp(texels, texels + i * bytes, bytes)) fail(LACKING, "the texels of a texture with several samples have to be equal");
    ID3D12GraphicsCommandList *list = begin();
    if (isDepth(r->format)) {
        float depth;
        if (bytes == 4) memcpy(&depth, texels, 4);
        else depth = (float)(texels[0] | texels[1] << 8) / 65535;
        D3D12_CPU_DESCRIPTOR_HANDLE at = firstOf(newHeap(D3D12_DESCRIPTOR_HEAP_TYPE_DSV, 1, false));
        D3D12_DEPTH_STENCIL_VIEW_DESC view = {.Format = r->format->format, .ViewDimension = D3D12_DSV_DIMENSION_TEXTURE2DMSARRAY, .Texture2DMSArray = {layer, 1}};
        ID3D12Device_CreateDepthStencilView(device, r->made, &view, at);
        change(list, r->made, D3D12_RESOURCE_STATE_COMMON, D3D12_RESOURCE_STATE_DEPTH_WRITE);
        ID3D12GraphicsCommandList_ClearDepthStencilView(list, at, D3D12_CLEAR_FLAG_DEPTH, depth, 0, 0, NULL);
        change(list, r->made, D3D12_RESOURCE_STATE_DEPTH_WRITE, D3D12_RESOURCE_STATE_COMMON);
    } else {
        float numbers[4] = {0};
        numbersOf(r->format, texels, numbers);
        D3D12_CPU_DESCRIPTOR_HANDLE at = firstOf(newHeap(D3D12_DESCRIPTOR_HEAP_TYPE_RTV, 1, false));
        D3D12_RENDER_TARGET_VIEW_DESC view = {.Format = r->format->format, .ViewDimension = D3D12_RTV_DIMENSION_TEXTURE2DMSARRAY, .Texture2DMSArray = {layer, 1}};
        ID3D12Device_CreateRenderTargetView(device, r->made, &view, at);
        change(list, r->made, D3D12_RESOURCE_STATE_COMMON, D3D12_RESOURCE_STATE_RENDER_TARGET);
        ID3D12GraphicsCommandList_ClearRenderTargetView(list, at, numbers, 0, NULL);
        change(list, r->made, D3D12_RESOURCE_STATE_RENDER_TARGET, D3D12_RESOURCE_STATE_COMMON);
    }
    finish(list, r->name);
}

static void putTexels(const Resource *r, uint32_t layer, uint32_t level, const char *word) {
    if (r->samples > 1) { fillSamples(r, layer, word); return; }
    uint32_t w = r->width >> level, h = r->height >> level, d = r->depth >> level;
    if (!w) w = 1;
    if (!h) h = 1;
    if (!d) d = 1;
    size_t row = (size_t)w * r->format->bytes, pitch = (row + D3D12_TEXTURE_DATA_PITCH_ALIGNMENT - 1) / D3D12_TEXTURE_DATA_PITCH_ALIGNMENT * D3D12_TEXTURE_DATA_PITCH_ALIGNMENT;
    uint8_t *texels = room(row, (size_t)h * d);
    fill(texels, row * h * d, word);
    ID3D12Resource *from = bytesIn(D3D12_HEAP_TYPE_UPLOAD, pitch * h * d, D3D12_RESOURCE_STATE_GENERIC_READ);
    uint8_t *mapped;
    must(ID3D12Resource_Map(from, 0, NULL, (void **)&mapped), "a buffer to copy from");
    for (size_t i = 0; i < (size_t)h * d; i++) memcpy(mapped + i * pitch, texels + i * row, row);
    ID3D12Resource_Unmap(from, 0, NULL);
    ID3D12GraphicsCommandList *list = begin();
    D3D12_TEXTURE_COPY_LOCATION source = {.pResource = from, .Type = D3D12_TEXTURE_COPY_TYPE_PLACED_FOOTPRINT, .PlacedFootprint = {0, {storedAs(r->format), w, h, d, (UINT)pitch}}};
    D3D12_TEXTURE_COPY_LOCATION into = {.pResource = r->made, .Type = D3D12_TEXTURE_COPY_TYPE_SUBRESOURCE_INDEX, .SubresourceIndex = layer * r->levels + level};
    change(list, r->made, D3D12_RESOURCE_STATE_COMMON, D3D12_RESOURCE_STATE_COPY_DEST);
    ID3D12GraphicsCommandList_CopyTextureRegion(list, &into, 0, 0, 0, &source, NULL);
    change(list, r->made, D3D12_RESOURCE_STATE_COPY_DEST, D3D12_RESOURCE_STATE_COMMON);
    finish(list, r->name);
}

static Resource newSampler(char **w, int count) {
    static const char *WRAPS[] = {"repeat", "mirror", "clamp"};
    static const char *COMPARISONS[] = {"never", "less", "equal", "lessequal", "greater", "notequal", "greaterequal", "always"};
    Resource r = {.isSampler = true};
    int wrap = 0, comparison = 0;
    bool isLinear = false;
    for (int i = 2; i < count; i++) {
        int wraps = position(w[i], WRAPS, 3), compares = position(w[i], COMPARISONS, 8);
        if (!strcmp(w[i], "linear")) isLinear = true;
        else if (!strcmp(w[i], "point")) isLinear = false;
        else if (wraps >= 0) wrap = wraps;
        else if (compares >= 0) comparison = compares;
        else fail(WRONG, "no sampler word '%s'", w[i]);
    }
    D3D12_TEXTURE_ADDRESS_MODE mode = (D3D12_TEXTURE_ADDRESS_MODE)(D3D12_TEXTURE_ADDRESS_MODE_WRAP + wrap);
    // A sampler that never compares is an ordinary one.
    r.sampler = (D3D12_SAMPLER_DESC){.Filter = comparison ? (isLinear ? D3D12_FILTER_COMPARISON_MIN_MAG_MIP_LINEAR : D3D12_FILTER_COMPARISON_MIN_MAG_MIP_POINT)
        : isLinear ? D3D12_FILTER_MIN_MAG_MIP_LINEAR : D3D12_FILTER_MIN_MAG_MIP_POINT,
        .AddressU = mode, .AddressV = mode, .AddressW = mode, .MaxAnisotropy = 1, .ComparisonFunc = (D3D12_COMPARISON_FUNC)(D3D12_COMPARISON_FUNC_NEVER + comparison), .MaxLOD = FLT_MAX};
    return r;
}

/// The kinds that a container gives to its resources.
enum { IsSampler = 1, IsConstants, IsTexels, IsBytes, IsElements, WritesTexels, WritesBytes, WritesElements, CountsElements };
/// The shapes, in the words of the container.
enum { Texture1D = 1, Texture2D, Texture2DMS, Texture3D, TextureCube, Texture1DArray, Texture2DArray, Texture2DMSArray, TextureCubeArray, SceneShape = 16 };

/// Registers that a shader asks for. The last number is the largest one when the array has no length.
typedef struct { uint32_t type, space, first, last, shape; } Need;

static char classOf(uint32_t type) { return type == IsSampler ? 's' : type == IsConstants ? 'b' : type <= IsElements ? 't' : 'u'; }

/// The shape in which a shader sees a texture that the plan says nothing else about.
static uint32_t shapeOf(const Resource *r) {
    if (r->samples > 1) return r->isArray ? Texture2DMSArray : Texture2DMS;
    static const uint32_t ALONE[] = {Texture1D, Texture2D, Texture3D, TextureCube}, MANY[] = {Texture1DArray, Texture2DArray, Texture3D, TextureCubeArray};
    return r->isArray ? MANY[r->shape] : ALONE[r->shape];
}

/// Makes the descriptor for something in a class of registers. Any buffer can be read as bytes, if the shader does that.
static bool describe(const Resource *r, char class, uint32_t shape, bool asBytes, D3D12_CPU_DESCRIPTOR_HANDLE at) {
    if (class == 's') {
        if (r->isSampler) ID3D12Device_CreateSampler(device, &r->sampler, at);
        return r->isSampler;
    }
    if (r->isSampler) return false;
    if (class == 'b') {
        if (!r->isBuffer) return false;
        size_t size = (r->size + 255) / 256 * 256, most = D3D12_REQ_CONSTANT_BUFFER_ELEMENT_COUNT * 16;
        D3D12_CONSTANT_BUFFER_VIEW_DESC view = {ID3D12Resource_GetGPUVirtualAddress(r->made), (UINT)(size < most ? size ? size : 256 : most)};
        ID3D12Device_CreateConstantBufferView(device, &view, at);
        return true;
    }
    if (!shape || shape > TextureCubeArray) shape = r->isBuffer ? 0 : shapeOf(r);
    if (r->isBuffer != !shape) return false;
    UINT stride = r->format || asBytes ? 0 : r->stride;
    bool isRaw = !r->format && !stride;
    DXGI_FORMAT format = r->format ? shownAs(r->format) : isRaw ? DXGI_FORMAT_R32_TYPELESS : DXGI_FORMAT_UNKNOWN;
    UINT elements = (UINT)(r->isBuffer ? r->size / (r->format ? r->format->bytes : isRaw ? 4 : stride) : 0);
    if (class == 't') {
        D3D12_SHADER_RESOURCE_VIEW_DESC view = {.Format = format, .Shader4ComponentMapping = D3D12_DEFAULT_SHADER_4_COMPONENT_MAPPING};
        switch (shape) {
        case 0: view.ViewDimension = D3D12_SRV_DIMENSION_BUFFER; view.Buffer = (D3D12_BUFFER_SRV){0, elements, stride, isRaw ? D3D12_BUFFER_SRV_FLAG_RAW : D3D12_BUFFER_SRV_FLAG_NONE}; break;
        case Texture1D: view.ViewDimension = D3D12_SRV_DIMENSION_TEXTURE1D; view.Texture1D.MipLevels = r->levels; break;
        case Texture2D: view.ViewDimension = D3D12_SRV_DIMENSION_TEXTURE2D; view.Texture2D.MipLevels = r->levels; break;
        case Texture2DMS: view.ViewDimension = D3D12_SRV_DIMENSION_TEXTURE2DMS; break;
        case Texture3D: view.ViewDimension = D3D12_SRV_DIMENSION_TEXTURE3D; view.Texture3D.MipLevels = r->levels; break;
        case TextureCube: view.ViewDimension = D3D12_SRV_DIMENSION_TEXTURECUBE; view.TextureCube.MipLevels = r->levels; break;
        case Texture1DArray: view.ViewDimension = D3D12_SRV_DIMENSION_TEXTURE1DARRAY; view.Texture1DArray = (D3D12_TEX1D_ARRAY_SRV){0, r->levels, 0, r->layers, 0}; break;
        case Texture2DArray: view.ViewDimension = D3D12_SRV_DIMENSION_TEXTURE2DARRAY; view.Texture2DArray = (D3D12_TEX2D_ARRAY_SRV){0, r->levels, 0, r->layers, 0, 0}; break;
        case Texture2DMSArray: view.ViewDimension = D3D12_SRV_DIMENSION_TEXTURE2DMSARRAY; view.Texture2DMSArray = (D3D12_TEX2DMS_ARRAY_SRV){0, r->layers}; break;
        case TextureCubeArray: view.ViewDimension = D3D12_SRV_DIMENSION_TEXTURECUBEARRAY; view.TextureCubeArray = (D3D12_TEXCUBE_ARRAY_SRV){0, r->levels, 0, r->layers / 6, 0}; break;
        }
        ID3D12Device_CreateShaderResourceView(device, r->made, &view, at);
        return true;
    }
    D3D12_UNORDERED_ACCESS_VIEW_DESC view = {.Format = format};
    switch (shape) {
    case 0: view.ViewDimension = D3D12_UAV_DIMENSION_BUFFER; view.Buffer = (D3D12_BUFFER_UAV){0, elements, stride, 0, isRaw ? D3D12_BUFFER_UAV_FLAG_RAW : D3D12_BUFFER_UAV_FLAG_NONE}; break;
    case Texture1D: view.ViewDimension = D3D12_UAV_DIMENSION_TEXTURE1D; break;
    case Texture2D: view.ViewDimension = D3D12_UAV_DIMENSION_TEXTURE2D; break;
    case Texture3D: view.ViewDimension = D3D12_UAV_DIMENSION_TEXTURE3D; view.Texture3D.WSize = r->depth; break;
    case Texture1DArray: view.ViewDimension = D3D12_UAV_DIMENSION_TEXTURE1DARRAY; view.Texture1DArray = (D3D12_TEX1D_ARRAY_UAV){0, 0, r->layers}; break;
    // Shaders write a cube as the array of its faces.
    case TextureCube: case TextureCubeArray: case Texture2DArray: view.ViewDimension = D3D12_UAV_DIMENSION_TEXTURE2DARRAY; view.Texture2DArray = (D3D12_TEX2D_ARRAY_UAV){0, 0, r->layers, 0}; break;
    default: fail(LACKING, "%s: no view to write textures with several samples", r->name);
    }
    ID3D12Device_CreateUnorderedAccessView(device, r->made, r->counter, &view, at);
    return true;
}

/// The two heaps that shaders see. The descriptors of handles come first, and each run takes the ones behind them.
enum { MOST_VIEWS = 4096, MOST_SAMPLERS = 1024 };
typedef struct { ID3D12DescriptorHeap *heap; uint32_t used, most, step; D3D12_CPU_DESCRIPTOR_HANDLE first; D3D12_GPU_DESCRIPTOR_HANDLE shown; } Heap;
static Heap views, samplers;

static Heap openHeap(D3D12_DESCRIPTOR_HEAP_TYPE type, uint32_t most) {
    Heap h = {newHeap(type, most, true), 0, most, ID3D12Device_GetDescriptorHandleIncrementSize(device, type)};
    h.first = firstOf(h.heap);
    h.heap->lpVtbl->GetGPUDescriptorHandleForHeapStart(h.heap, &h.shown);
    return h;
}

static void openHeaps(void) {
    if (views.heap) return;
    views = openHeap(D3D12_DESCRIPTOR_HEAP_TYPE_CBV_SRV_UAV, MOST_VIEWS);
    samplers = openHeap(D3D12_DESCRIPTOR_HEAP_TYPE_SAMPLER, MOST_SAMPLERS);
}

static uint32_t take(Heap *h, uint32_t count) {
    if (count > h->most - h->used) fail(LACKING, "the plan needs more descriptors than this program has");
    h->used += count;
    return h->used - count;
}

static D3D12_CPU_DESCRIPTOR_HANDLE placeOf(const Heap *h, uint32_t index) { return (D3D12_CPU_DESCRIPTOR_HANDLE){h->first.ptr + (SIZE_T)index * h->step}; }

/// The stages, in the numbers of the container.
enum { PixelStage = 0, VertexStage = 1, ComputeStage = 5, MeshStage = 13, AmplificationStage = 14 };

typedef struct {
    const char *name;
    D3D12_SHADER_BYTECODE code;
    uint32_t stage;
    uint64_t features;
    Need *needs;
    uint32_t count;
} Program;

enum { HEAP_OF_VIEWS = 0x2000000, HEAP_OF_SAMPLERS = 0x4000000 };

/// What the device lacks of the features that a container names.
static const char *lacks(uint64_t features) {
    struct { uint64_t bit; bool isThere; const char *name; } all[] = {
        {0x1, can.base.DoublePrecisionFloatShaderOps, "doubles"}, {0x20, can.base.DoublePrecisionFloatShaderOps, "divisions of doubles"}, {0x200, can.base.PSSpecifiedStencilRefSupported, "stencil values from shaders"},
        {0x400, can.base.ConservativeRasterizationTier >= D3D12_CONSERVATIVE_RASTERIZATION_TIER_3, "inner coverage"},
        {0x800, can.base.TypedUAVLoadAdditionalFormats, "reads of writable textures"}, {0x1000, can.base.ROVsSupported, "ordered views"}, {0x4000, can.waves.WaveOps, "wave operations"}, {0x8000, can.waves.Int64ShaderOps, "integers of 64 bits"},
        {0x10000, can.inputs.ViewInstancingTier != D3D12_VIEW_INSTANCING_TIER_NOT_SUPPORTED, "several views"}, {0x20000, can.inputs.BarycentricsSupported, "barycentrics"}, {0x40000, can.words.Native16BitShaderOpsSupported, "numbers of 16 bits"},
        {0x80000, can.rates.VariableShadingRateTier >= D3D12_VARIABLE_SHADING_RATE_TIER_2, "shading rates"}, {0x100000, can.rays.RaytracingTier >= 11, "ray queries"}, {0x200000, can.mesh.SamplerFeedbackTier, "sampler feedback"},
        {0x400000, can.atomics.AtomicInt64OnTypedResourceSupported, "64-bit atomics on textures"}, {0x800000, can.atomics.AtomicInt64OnGroupSharedSupported, "64-bit atomics on shared memory"},
        {0x1000000, can.atomics.DerivativesInMeshAndAmplificationShadersSupported, "derivatives in mesh shaders"},
        {HEAP_OF_VIEWS, can.base.ResourceBindingTier >= D3D12_RESOURCE_BINDING_TIER_3, "shaders that index the heap"}, {HEAP_OF_SAMPLERS, can.base.ResourceBindingTier >= D3D12_RESOURCE_BINDING_TIER_3, "shaders that index the heap of samplers"},
        {0x10000000, can.heaps.AtomicInt64OnDescriptorHeapResourceSupported, "64-bit atomics on resources of the heap"},
    };
    for (size_t i = 0; i < sizeof all / sizeof *all; i++) if (features & all[i].bit && !all[i].isThere) return all[i].name;
    return NULL;
}

static uint32_t wordAt(const uint8_t *bytes, size_t size, size_t at) {
    uint32_t word = 0;
    if (at + 4 <= size) memcpy(&word, bytes + at, 4);
    return word;
}

/// Reads the parts of a container that say what the shader needs.
static Program newProgram(const char *name, const char *path) {
    size_t size;
    uint8_t *bytes = readFile(path, &size);
    if (size < 32 || memcmp(bytes, "DXBC", 4)) fail(BROKEN, "%s is not a container", path);
    Program p = {name, {bytes, size}};
    bool hasCode = false;
    for (uint32_t i = 0; i < wordAt(bytes, size, 28); i++) {
        size_t at = wordAt(bytes, size, 32 + 4 * (size_t)i);
        if (at + 8 > size || wordAt(bytes, size, at + 4) > size - at - 8) fail(BROKEN, "%s ends in the middle of a part", path);
        const uint8_t *part = bytes + at + 8;
        size_t length = wordAt(bytes, size, at + 4);
        if (!memcmp(bytes + at, "DXIL", 4)) {
            uint32_t version = wordAt(part, length, 0), model = version & 0xff;
            hasCode = true;
            p.stage = version >> 16;
            if (model > can.model) fail(LACKING, "%s: the device has shader model %u.%u and not %u.%u", path, can.model >> 4, can.model & 15, model >> 4, model & 15);
        } else if (!memcmp(bytes + at, "SFI0", 4)) {
            memcpy(&p.features, part, length < 8 ? length : 8);
            const char *missing = lacks(p.features);
            if (missing) fail(LACKING, "%s: the device has no %s", path, missing);
        } else if (!memcmp(bytes + at, "PSV0", 4)) {
            size_t from = 4 + (size_t)wordAt(part, length, 0), step = wordAt(part, length, from + 4);
            p.count = wordAt(part, length, from);
            if (p.count && (step < 16 || from + 8 + p.count * step > length)) fail(BROKEN, "%s: the part about its resources is broken", path);
            p.needs = room(p.count, sizeof *p.needs);
            for (uint32_t k = 0; k < p.count; k++) {
                size_t one = from + 8 + k * step;
                p.needs[k] = (Need){wordAt(part, length, one), wordAt(part, length, one + 4), wordAt(part, length, one + 8), wordAt(part, length, one + 12), step < 20 ? 0 : wordAt(part, length, one + 16)};
            }
        }
    }
    if (!hasCode) fail(BROKEN, "%s has no DXIL", path);
    if (p.stage >= MeshStage && can.mesh.MeshShaderTier == D3D12_MESH_SHADER_TIER_NOT_SUPPORTED) fail(LACKING, "%s: the device has no mesh shaders", path);
    return p;
}

typedef struct { char class; uint32_t index, space; const Resource *resource; } Setting;
enum { MOST = 4096, TARGETS = 8, INPUTS = 32, RANGES = 256 };

/// The shaders of a job: the compute, vertex or mesh shader, the pixel shader, and the amplification shader.
enum { PROGRAMS = 3 };

typedef struct {
    const char *name;
    const Program *programs[PROGRAMS];
    uint32_t groups[3], vertices, instances;
    D3D12_PRIMITIVE_TOPOLOGY primitive;
    Setting settings[MOST];
    uint32_t settingCount;
    D3D12_INPUT_ELEMENT_DESC inputs[INPUTS];
    D3D12_VERTEX_BUFFER_VIEW buffers[INPUTS];
    uint32_t inputCount;
    const Resource *targets[TARGETS], *depth;
} Job;

static const Resource *setting(const Job *j, char class, uint32_t space, uint32_t index) {
    for (uint32_t i = 0; i < j->settingCount; i++) {
        const Setting *s = &j->settings[i];
        if (s->class == class && s->space == space && s->index == index) return s->resource;
    }
    return NULL;
}

/// Registers that share a descriptor table, and where their descriptors are.
typedef struct { D3D12_DESCRIPTOR_RANGE range; Need need; uint32_t at; } Bound;

/// The registers of all stages of a job. An array without a length gets as many descriptors as the plan sets.
static uint32_t gather(const Job *j, Bound *all) {
    uint32_t count = 0;
    for (int k = 0; k < PROGRAMS; k++) for (uint32_t i = 0; j->programs[k] && i < j->programs[k]->count; i++) {
        Need n = j->programs[k]->needs[i];
        char class = classOf(n.type);
        uint32_t at = 0;
        while (at < count && (classOf(all[at].need.type) != class || all[at].need.space != n.space || all[at].need.first != n.first || all[at].need.last != n.last)) at++;
        if (at < count) continue;
        if (count == RANGES) fail(LACKING, "%s: more resources than this program can bind", j->name);
        bool isOpen = n.last == ~0u;
        uint32_t end = n.first;
        for (uint32_t s = 0; isOpen && s < j->settingCount; s++) {
            const Setting *one = &j->settings[s];
            if (one->class == class && one->space == n.space && one->index >= end) end = one->index + 1;
        }
        uint32_t size = isOpen ? end - n.first : n.last - n.first + 1;
        D3D12_DESCRIPTOR_RANGE_TYPE type = class == 's' ? D3D12_DESCRIPTOR_RANGE_TYPE_SAMPLER : class == 'b' ? D3D12_DESCRIPTOR_RANGE_TYPE_CBV
            : class == 't' ? D3D12_DESCRIPTOR_RANGE_TYPE_SRV : D3D12_DESCRIPTOR_RANGE_TYPE_UAV;
        Heap *h = class == 's' ? &samplers : &views;
        all[count++] = (Bound){{type, isOpen ? ~0u : size, n.first, n.space, 0}, n, take(h, size)};
        for (uint32_t e = 0; e < size; e++) {
            const Resource *r = setting(j, class, n.space, n.first + e);
            if (!r) fail(BROKEN, "%s: nothing is set for register %c%u in space %u", j->name, class, n.first + e, n.space);
            if (n.shape == SceneShape) fail(LACKING, "%s: no plan can set an acceleration structure", j->name);
            // A buffer has a view for each way to read it, and only the plan knows the size of an element.
            bool isRight = true;
            if (n.type == IsTexels || n.type == WritesTexels) isRight = r->format != NULL;
            else if (n.type == IsBytes || n.type == WritesBytes) isRight = r->isBuffer && !r->format;
            else if (n.type == IsElements || n.type == WritesElements || n.type == CountsElements) isRight = r->isBuffer && r->stride && (n.type != CountsElements || r->counter);
            if (!isRight || !describe(r, class, n.shape, n.type == IsBytes || n.type == WritesBytes, placeOf(h, all[count - 1].at + e))) fail(BROKEN, "%s: %s cannot be register %c%u in space %u", j->name, r->name, class, n.first + e, n.space);
        }
    }
    return count;
}

/// Makes the root signature for the registers of a job, with a table for each group of them.
static ID3D12RootSignature *signatureOf(const Job *j, const Bound *all, uint32_t count) {
    D3D12_ROOT_PARAMETER *tables = room(count, sizeof *tables);
    for (uint32_t i = 0; i < count; i++)
        tables[i] = (D3D12_ROOT_PARAMETER){.ParameterType = D3D12_ROOT_PARAMETER_TYPE_DESCRIPTOR_TABLE, .DescriptorTable = {1, &all[i].range}, .ShaderVisibility = D3D12_SHADER_VISIBILITY_ALL};
    uint64_t features = 0;
    for (int k = 0; k < PROGRAMS; k++) if (j->programs[k]) features |= j->programs[k]->features;
    D3D12_ROOT_SIGNATURE_DESC desc = {count, tables, 0, NULL, D3D12_ROOT_SIGNATURE_FLAG_ALLOW_INPUT_ASSEMBLER_INPUT_LAYOUT};
    if (features & HEAP_OF_VIEWS) desc.Flags |= D3D12_ROOT_SIGNATURE_FLAG_CBV_SRV_UAV_HEAP_DIRECTLY_INDEXED;
    if (features & HEAP_OF_SAMPLERS) desc.Flags |= D3D12_ROOT_SIGNATURE_FLAG_SAMPLER_HEAP_DIRECTLY_INDEXED;
    ID3DBlob *made, *why = NULL;
    HRESULT result = serialize(&desc, &made, &why);
    if (FAILED(result)) fail(BROKEN, "%s: no root signature (%08x) %s", j->name, (unsigned)result, why ? (const char *)ID3D10Blob_GetBufferPointer(why) : "");
    ID3D12RootSignature *signature;
    must(ID3D12Device_CreateRootSignature(device, 0, ID3D10Blob_GetBufferPointer(made), ID3D10Blob_GetBufferSize(made), &IID_ID3D12RootSignature, (void **)&signature), j->name);
    return signature;
}

/// Puts everything that a job writes as a texture into the state for it, or back.
static void changeAll(const Job *j, ID3D12GraphicsCommandList *list, bool isBefore) {
    for (uint32_t i = 0; i < j->settingCount; i++) {
        const Setting *s = &j->settings[i];
        if (s->class != 'u' || s->resource->isBuffer) continue;
        bool isKnown = false;
        for (uint32_t k = 0; k < i; k++) isKnown |= j->settings[k].class == 'u' && j->settings[k].resource->made == s->resource->made;
        if (isKnown) continue;
        change(list, s->resource->made, isBefore ? D3D12_RESOURCE_STATE_COMMON : D3D12_RESOURCE_STATE_UNORDERED_ACCESS, isBefore ? D3D12_RESOURCE_STATE_UNORDERED_ACCESS : D3D12_RESOURCE_STATE_COMMON);
    }
}

static D3D12_GPU_DESCRIPTOR_HANDLE shownAt(const Bound *b) {
    const Heap *h = classOf(b->need.type) == 's' ? &samplers : &views;
    return (D3D12_GPU_DESCRIPTOR_HANDLE){h->shown.ptr + (UINT64)b->at * h->step};
}

static void dispatch(const Job *j, const Bound *all, uint32_t count) {
    ID3D12RootSignature *signature = signatureOf(j, all, count);
    D3D12_COMPUTE_PIPELINE_STATE_DESC desc = {.pRootSignature = signature, .CS = j->programs[0]->code};
    ID3D12PipelineState *pipeline;
    must(ID3D12Device_CreateComputePipelineState(device, &desc, &IID_ID3D12PipelineState, (void **)&pipeline), j->name);
    ID3D12GraphicsCommandList *list = begin();
    ID3D12DescriptorHeap *heaps[] = {views.heap, samplers.heap};
    ID3D12GraphicsCommandList_SetDescriptorHeaps(list, 2, heaps);
    ID3D12GraphicsCommandList_SetComputeRootSignature(list, signature);
    for (uint32_t i = 0; i < count; i++) ID3D12GraphicsCommandList_SetComputeRootDescriptorTable(list, i, shownAt(&all[i]));
    ID3D12GraphicsCommandList_SetPipelineState(list, pipeline);
    changeAll(j, list, true);
    ID3D12GraphicsCommandList_Dispatch(list, j->groups[0], j->groups[1], j->groups[2]);
    changeAll(j, list, false);
    finish(list, j->name);
}

/// Makes the pipeline of a job that draws. Only a stream of its parts can name a mesh shader.
static ID3D12PipelineState *pipelineOf(const Job *j, ID3D12RootSignature *signature, uint32_t count) {
    static const D3D12_PRIMITIVE_TOPOLOGY_TYPE KINDS[] = {0, D3D12_PRIMITIVE_TOPOLOGY_TYPE_POINT, D3D12_PRIMITIVE_TOPOLOGY_TYPE_LINE, D3D12_PRIMITIVE_TOPOLOGY_TYPE_LINE, D3D12_PRIMITIVE_TOPOLOGY_TYPE_TRIANGLE, D3D12_PRIMITIVE_TOPOLOGY_TYPE_TRIANGLE};
    D3D12_GRAPHICS_PIPELINE_STATE_DESC desc = {.pRootSignature = signature, .VS = j->programs[0]->code, .SampleMask = ~0u, .RasterizerState = {.FillMode = D3D12_FILL_MODE_SOLID, .CullMode = D3D12_CULL_MODE_NONE, .DepthClipEnable = TRUE},
        .InputLayout = {j->inputs, j->inputCount}, .PrimitiveTopologyType = KINDS[j->primitive], .NumRenderTargets = count, .SampleDesc = {1, 0}};
    if (j->programs[1]) desc.PS = j->programs[1]->code;
    for (uint32_t i = 0; i < count; i++) {
        if (j->targets[i]) desc.RTVFormats[i] = j->targets[i]->format->format;
        desc.BlendState.RenderTarget[i].RenderTargetWriteMask = D3D12_COLOR_WRITE_ENABLE_ALL;
    }
    if (j->depth) {
        desc.DSVFormat = j->depth->format->format;
        desc.DepthStencilState = (D3D12_DEPTH_STENCIL_DESC){.DepthEnable = TRUE, .DepthWriteMask = D3D12_DEPTH_WRITE_MASK_ALL, .DepthFunc = D3D12_COMPARISON_FUNC_ALWAYS};
    }
    ID3D12PipelineState *pipeline;
    if (j->programs[0]->stage == VertexStage) {
        must(ID3D12Device_CreateGraphicsPipelineState(device, &desc, &IID_ID3D12PipelineState, (void **)&pipeline), j->name);
        return pipeline;
    }
#define PART(kind, type, name) struct { D3D12_PIPELINE_STATE_SUBOBJECT_TYPE is_##name; type name; }
    // Each part begins at a multiple of the size of a pointer.
    union Aligned { void *pointer; };
#define SPACED(kind, type, name) union { union Aligned space_##name; PART(kind, type, name); }
    struct {
        SPACED(, ID3D12RootSignature *, root);
        SPACED(, D3D12_SHADER_BYTECODE, amplification);
        SPACED(, D3D12_SHADER_BYTECODE, mesh);
        SPACED(, D3D12_SHADER_BYTECODE, pixel);
        SPACED(, D3D12_BLEND_DESC, blend);
        SPACED(, UINT, mask);
        SPACED(, D3D12_RASTERIZER_DESC, raster);
        SPACED(, D3D12_DEPTH_STENCIL_DESC, depth);
        SPACED(, struct D3D12_RT_FORMAT_ARRAY, targets);
        SPACED(, DXGI_FORMAT, format);
        SPACED(, DXGI_SAMPLE_DESC, samples);
    } parts;
    memset(&parts, 0, sizeof parts);
#define SET(kind, name, value) parts.is_##name = D3D12_PIPELINE_STATE_SUBOBJECT_TYPE_##kind; parts.name = value
    SET(ROOT_SIGNATURE, root, signature);
    SET(AS, amplification, j->programs[2] ? j->programs[2]->code : (D3D12_SHADER_BYTECODE){0});
    SET(MS, mesh, j->programs[0]->code);
    SET(PS, pixel, desc.PS);
    SET(BLEND, blend, desc.BlendState);
    SET(SAMPLE_MASK, mask, ~0u);
    SET(RASTERIZER, raster, desc.RasterizerState);
    SET(DEPTH_STENCIL, depth, desc.DepthStencilState);
    struct D3D12_RT_FORMAT_ARRAY formats = {.NumRenderTargets = count};
    memcpy(formats.RTFormats, desc.RTVFormats, sizeof formats.RTFormats);
    SET(RENDER_TARGET_FORMATS, targets, formats);
    SET(DEPTH_STENCIL_FORMAT, format, desc.DSVFormat);
    SET(SAMPLE_DESC, samples, desc.SampleDesc);
    ID3D12Device2 *newer;
    must(ID3D12Device_QueryInterface(device, &IID_ID3D12Device2, (void **)&newer), j->name);
    D3D12_PIPELINE_STATE_STREAM_DESC stream = {sizeof parts, &parts};
    must(ID3D12Device2_CreatePipelineState(newer, &stream, &IID_ID3D12PipelineState, (void **)&pipeline), j->name);
    return pipeline;
}

static void draw(const Job *j, const Bound *all, uint32_t count) {
    ID3D12RootSignature *signature = signatureOf(j, all, count);
    uint32_t targets = 0;
    const Resource *some = j->depth;
    for (uint32_t i = 0; i < TARGETS; i++) if (j->targets[i]) { targets = i + 1; some = j->targets[i]; }
    ID3D12PipelineState *pipeline = pipelineOf(j, signature, targets);
    ID3D12GraphicsCommandList *list = begin();
    ID3D12DescriptorHeap *heaps[] = {views.heap, samplers.heap};
    ID3D12GraphicsCommandList_SetDescriptorHeaps(list, 2, heaps);
    ID3D12GraphicsCommandList_SetGraphicsRootSignature(list, signature);
    for (uint32_t i = 0; i < count; i++) ID3D12GraphicsCommandList_SetGraphicsRootDescriptorTable(list, i, shownAt(&all[i]));
    ID3D12GraphicsCommandList_SetPipelineState(list, pipeline);
    changeAll(j, list, true);
    D3D12_CPU_DESCRIPTOR_HANDLE colours[TARGETS], deep = {0}, first = firstOf(newHeap(D3D12_DESCRIPTOR_HEAP_TYPE_RTV, TARGETS, false));
    uint32_t step = ID3D12Device_GetDescriptorHandleIncrementSize(device, D3D12_DESCRIPTOR_HEAP_TYPE_RTV);
    for (uint32_t i = 0; i < targets; i++) {
        const Resource *t = j->targets[i];
        const float black[4] = {0};
        D3D12_RENDER_TARGET_VIEW_DESC none = {.Format = DXGI_FORMAT_R8G8B8A8_UNORM, .ViewDimension = D3D12_RTV_DIMENSION_TEXTURE2D};
        colours[i].ptr = first.ptr + (SIZE_T)i * step;
        ID3D12Device_CreateRenderTargetView(device, t ? t->made : NULL, t ? NULL : &none, colours[i]);
        if (!t) continue;
        change(list, t->made, D3D12_RESOURCE_STATE_COMMON, D3D12_RESOURCE_STATE_RENDER_TARGET);
        ID3D12GraphicsCommandList_ClearRenderTargetView(list, colours[i], black, 0, NULL);
    }
    if (j->depth) {
        deep = firstOf(newHeap(D3D12_DESCRIPTOR_HEAP_TYPE_DSV, 1, false));
        D3D12_DEPTH_STENCIL_VIEW_DESC view = {.Format = j->depth->format->format, .ViewDimension = D3D12_DSV_DIMENSION_TEXTURE2D};
        ID3D12Device_CreateDepthStencilView(device, j->depth->made, &view, deep);
        change(list, j->depth->made, D3D12_RESOURCE_STATE_COMMON, D3D12_RESOURCE_STATE_DEPTH_WRITE);
        ID3D12GraphicsCommandList_ClearDepthStencilView(list, deep, D3D12_CLEAR_FLAG_DEPTH, 1, 0, 0, NULL);
    }
    ID3D12GraphicsCommandList_OMSetRenderTargets(list, targets, colours, FALSE, j->depth ? &deep : NULL);
    uint32_t width = some ? some->width : 1, height = some ? some->height : 1;
    D3D12_VIEWPORT port = {0, 0, (float)width, (float)height, 0, 1};
    D3D12_RECT whole = {0, 0, (LONG)width, (LONG)height};
    ID3D12GraphicsCommandList_RSSetViewports(list, 1, &port);
    ID3D12GraphicsCommandList_RSSetScissorRects(list, 1, &whole);
    if (j->programs[0]->stage == MeshStage) {
        ID3D12GraphicsCommandList6 *newer;
        must(ID3D12GraphicsCommandList_QueryInterface(list, &IID_ID3D12GraphicsCommandList6, (void **)&newer), j->name);
        ID3D12GraphicsCommandList6_DispatchMesh(newer, j->groups[0], j->groups[1], j->groups[2]);
    } else {
        ID3D12GraphicsCommandList_IASetPrimitiveTopology(list, j->primitive);
        if (j->inputCount) ID3D12GraphicsCommandList_IASetVertexBuffers(list, 0, j->inputCount, j->buffers);
        ID3D12GraphicsCommandList_DrawInstanced(list, j->vertices, j->instances, 0, 0);
    }
    for (uint32_t i = 0; i < targets; i++) if (j->targets[i]) change(list, j->targets[i]->made, D3D12_RESOURCE_STATE_RENDER_TARGET, D3D12_RESOURCE_STATE_COMMON);
    if (j->depth) change(list, j->depth->made, D3D12_RESOURCE_STATE_DEPTH_WRITE, D3D12_RESOURCE_STATE_COMMON);
    changeAll(j, list, false);
    finish(list, j->name);
}

static void run(const Job *j) {
    openHeaps();
    uint32_t views_ = views.used, samplers_ = samplers.used;
    Bound *all = room(RANGES, sizeof *all);
    uint32_t count = gather(j, all);
    if (j->programs[0]->stage == ComputeStage) dispatch(j, all, count); else draw(j, all, count);
    // Everything is done, so the next run can have the descriptors.
    views.used = views_;
    samplers.used = samplers_;
}

/// Everything that lines have made so far, by name. The last thing with a name counts.
typedef struct { const char *name; void *made; } Named;
typedef struct { Named *all; size_t count, room; } Names;

static void *keep(Names *names, const char *name, const void *made, size_t size) {
    if (names->count == names->room) {
        names->room = names->room ? names->room * 2 : 64;
        names->all = realloc(names->all, names->room * sizeof *names->all);
        if (!names->all) fail(BROKEN, "no memory");
    }
    void *copy = memcpy(room(1, size), made, size);
    names->all[names->count++] = (Named){name, copy};
    return copy;
}

static void *find(const Names *names, const char *what, const char *name) {
    for (size_t i = names->count; i-- > 0;) if (!strcmp(names->all[i].name, name)) return names->all[i].made;
    fail(WRONG, "no %s '%s'", what, name);
    return NULL;
}

static char classFrom(const char *word) {
    if (!strchr("btus", *word) || word[1]) fail(WRONG, "no class of registers '%s'", word);
    return *word;
}

static D3D12_INPUT_ELEMENT_DESC newInput(char *semantic, const char *format, uint32_t slot, uint32_t offset) {
    static const struct { const char *name; DXGI_FORMAT format; } KNOWN[] = {
        {"float", DXGI_FORMAT_R32_FLOAT}, {"float2", DXGI_FORMAT_R32G32_FLOAT}, {"float3", DXGI_FORMAT_R32G32B32_FLOAT}, {"float4", DXGI_FORMAT_R32G32B32A32_FLOAT},
        {"int", DXGI_FORMAT_R32_SINT}, {"int2", DXGI_FORMAT_R32G32_SINT}, {"int3", DXGI_FORMAT_R32G32B32_SINT}, {"int4", DXGI_FORMAT_R32G32B32A32_SINT},
        {"uint", DXGI_FORMAT_R32_UINT}, {"uint2", DXGI_FORMAT_R32G32_UINT}, {"uint3", DXGI_FORMAT_R32G32B32_UINT}, {"uint4", DXGI_FORMAT_R32G32B32A32_UINT}};
    D3D12_INPUT_ELEMENT_DESC i = {.InputSlot = slot, .AlignedByteOffset = offset};
    for (int k = 0; k < 12; k++) if (!strcmp(KNOWN[k].name, format)) i.Format = KNOWN[k].format;
    if (!i.Format) fail(WRONG, "no vertex format '%s'", format);
    // The number at the end of a semantic is not part of its name.
    size_t end = strlen(semantic);
    while (end && semantic[end - 1] >= '0' && semantic[end - 1] <= '9') end--;
    i.SemanticIndex = (UINT)atoi(semantic + end);
    char *name = room(end + 1, 1);
    memcpy(name, semantic, end);
    i.SemanticName = name;
    return i;
}

int main(int argc, char **argv) {
    if (argc < 2 || argc > 3) fail(WRONG, "usage: d3d12-run <plan or --name> [<adapter>]");
    const char *asked = argc > 2 ? argv[2] : NULL;
#ifndef _WIN32
    // MoltenVK also tells what is no mistake, unless somebody asks for less.
    setenv("MVK_CONFIG_LOG_LEVEL", "1", 0);
    // It also lets Metal's compiler change calculations as if there were no NaN, although no shader has allowed that.
    setenv("MVK_CONFIG_FAST_MATH_ENABLED", "0", 0);
#endif
    if (!strcmp(argv[1], "--name")) {
        start(asked);
        printf("%s with shader model %u.%u\n", adapter, can.model >> 4, can.model & 15);
        return 0;
    }
    size_t size;
    char *plan = (char *)readFile(argv[1], &size);
    start(asked);
    Names resources = {0}, programs = {0}, jobs = {0};
    static const struct { const char *kind; int words; } COMMANDS[] = {
        {"buffer", 3}, {"texture", 11}, {"texels", 5}, {"view", 4}, {"elements", 4}, {"sampler", 2}, {"handle", 5}, {"program", 3}, {"compute", 6}, {"draw", 7}, {"mesh", 7}, {"amplify", 3}, {"attribute", 7},
        {"target", 4}, {"set", 6}, {"run", 2}, {"show", 2},
    };
    for (char *line = plan, *next; line; line = next) {
        next = strchr(line, '\n');
        if (next) *next++ = 0;
        char *w[64] = {line};
        int count = 1;
        for (char *at = line; (at = strchr(at, ' ')) && count < 64;) { *at++ = 0; w[count++] = at; }
        if (!*line) continue;
        size_t known = 0;
        while (known < sizeof COMMANDS / sizeof *COMMANDS && strcmp(COMMANDS[known].kind, w[0])) known++;
        if (known == sizeof COMMANDS / sizeof *COMMANDS) fail(WRONG, "no command '%s'", w[0]);
        if (count < COMMANDS[known].words) fail(WRONG, "a line with '%s' is too short", w[0]);
        const char *kind = w[0];
        Resource *made = NULL, r;
        if (!strcmp(kind, "buffer")) { r = newBuffer(w, count); made = &r; }
        else if (!strcmp(kind, "texture")) { r = newTexture(w); made = &r; }
        else if (!strcmp(kind, "sampler")) { r = newSampler(w, count); made = &r; }
        else if (!strcmp(kind, "view") || !strcmp(kind, "elements")) {
            r = *(Resource *)find(&resources, "resource", w[2]);
            if (!r.isBuffer) fail(WRONG, "%s is not a buffer", w[2]);
            if (!strcmp(kind, "view")) r.format = formatOf(w[3]);
            else if (!(r.stride = (uint32_t)number(w[3]))) fail(WRONG, "%s: no element is empty", w[1]);
            if (count > 4) r.counter = ((Resource *)find(&resources, "resource", w[4]))->made;
            made = &r;
        } else if (!strcmp(kind, "texels")) {
            Resource *t = find(&resources, "resource", w[1]);
            if (!t->made || t->isBuffer) fail(WRONG, "%s is not a texture", w[1]);
            putTexels(t, (uint32_t)number(w[2]), (uint32_t)number(w[3]), w[4]);
        } else if (!strcmp(kind, "handle")) {
            Resource *b = find(&resources, "resource", w[1]), *to = find(&resources, "resource", w[4]);
            size_t at = number(w[2]);
            char class = classFrom(w[3]);
            if (!b->isBuffer || at + 8 > b->size) fail(WRONG, "'%s' has no place for the handle of '%s'", w[1], w[4]);
            openHeaps();
            Heap *h = class == 's' ? &samplers : &views;
            uint64_t index = take(h, 1);
            if (!describe(to, class, 0, false, placeOf(h, (uint32_t)index))) fail(WRONG, "'%s' has no descriptor of class %c", w[4], class);
            put(b->made, at, (const uint8_t *)&index, 8);
        } else if (!strcmp(kind, "program")) {
            Program p = newProgram(w[1], w[2]);
            keep(&programs, w[1], &p, sizeof p);
        } else if (!strcmp(kind, "compute") || !strcmp(kind, "draw") || !strcmp(kind, "mesh")) {
            static const char *PRIMITIVES[] = {"point", "line", "linestrip", "triangle", "trianglestrip"};
            Job *j = room(1, sizeof *j);
            j->name = w[1];
            j->programs[0] = find(&programs, "program", w[2]);
            uint32_t wanted = *kind == 'c' ? ComputeStage : *kind == 'd' ? VertexStage : MeshStage;
            if (wanted != ComputeStage && strcmp(w[3], "-")) j->programs[1] = find(&programs, "program", w[3]);
            if (j->programs[0]->stage != wanted) fail(WRONG, "%s: '%s' is a shader of another stage", w[1], w[2]);
            if (j->programs[1] && j->programs[1]->stage != PixelStage) fail(WRONG, "%s: '%s' is no pixel shader", w[1], w[3]);
            if (wanted == VertexStage) {
                j->vertices = (uint32_t)number(w[4]);
                j->instances = (uint32_t)number(w[5]);
                int primitive = position(w[6], PRIMITIVES, 5);
                if (primitive < 0) fail(WRONG, "no primitive '%s'", w[6]);
                j->primitive = (D3D12_PRIMITIVE_TOPOLOGY)(D3D_PRIMITIVE_TOPOLOGY_POINTLIST + primitive);
            } else for (int i = 0; i < 3; i++) j->groups[i] = (uint32_t)number(w[(wanted == MeshStage ? 4 : 3) + i]);
            keep(&jobs, w[1], &j, sizeof j);
        } else if (!strcmp(kind, "amplify")) {
            Job *j = *(Job **)find(&jobs, "job", w[1]);
            j->programs[2] = find(&programs, "program", w[2]);
            if (j->programs[0]->stage != MeshStage || j->programs[2]->stage != AmplificationStage) fail(WRONG, "%s: '%s' does not start meshes", w[1], w[2]);
        } else if (!strcmp(kind, "attribute")) {
            Job *j = *(Job **)find(&jobs, "job", w[1]);
            Resource *b = find(&resources, "resource", w[4]);
            if (!b->isBuffer) fail(WRONG, "%s is not a buffer", w[4]);
            if (j->inputCount == INPUTS) fail(WRONG, "%s: too many attributes", w[1]);
            j->inputs[j->inputCount] = newInput(w[2], w[3], j->inputCount, (uint32_t)number(w[5]));
            j->buffers[j->inputCount++] = (D3D12_VERTEX_BUFFER_VIEW){ID3D12Resource_GetGPUVirtualAddress(b->made), (UINT)b->size, (UINT)number(w[6])};
        } else if (!strcmp(kind, "target")) {
            Job *j = *(Job **)find(&jobs, "job", w[1]);
            Resource *t = find(&resources, "resource", w[3]);
            if (!t->made || t->isBuffer) fail(WRONG, "%s is not a texture", w[3]);
            if (!strcmp(w[2], "depth")) j->depth = t;
            else if (number(w[2]) >= TARGETS) fail(WRONG, "no target %s", w[2]);
            else j->targets[number(w[2])] = t;
        } else if (!strcmp(kind, "set")) {
            Job *j = *(Job **)find(&jobs, "job", w[1]);
            if (j->settingCount == MOST) fail(WRONG, "%s: too many registers", w[1]);
            j->settings[j->settingCount++] = (Setting){classFrom(w[2]), (uint32_t)number(w[3]), (uint32_t)number(w[4]), find(&resources, "resource", w[5])};
        } else if (!strcmp(kind, "run")) run(*(Job **)find(&jobs, "job", w[1]));
        else {
            Resource *b = find(&resources, "resource", w[1]);
            if (!b->isBuffer) fail(WRONG, "%s is not a buffer", w[1]);
            show(b);
        }
        if (made) { made->name = w[1]; keep(&resources, w[1], made, sizeof *made); }
    }
    fflush(stdout);
    // The operating system takes everything back. Some drivers are slow or fail when they end on their own.
    _Exit(0);
}
