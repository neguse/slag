// Runs SPIR-V modules on a Vulkan device with the resources that a plan describes, and prints what they leave behind.
//
//     cc -O2 -I <Vulkan-Headers>/include tools/vulkan-run.c -o vulkan-run
//     vulkan-run <plan> [<library>]
//     vulkan-run --name [<library>]
//
// The library is a driver or the loader. Without it the loader of the system is taken. `--name` prints the name of the driver.
//
// A plan is a text file. Each line is one command, and single spaces separate its words.
//
//     buffer <name> <bytes> [<data>]
//     texture <name> <shape> <format> <width> <height> <depth> <layers> <levels> <samples> <use>
//     texels <name> <layer> <level> <data>
//     view <name> <buffer> <format>
//     sampler <name> <word>...
//     address <buffer> <offset> <buffer> [<distance>]
//     program <name> <file>
//     compute <job> <program> <groups x> <y> <z>
//     draw <job> <program of the vertex shader> <program of the fragment shader or -> <vertices> <instances> <primitive>
//     attribute <job> <location> <vertex format> <buffer> <offset> <stride>
//     target <job> <index or depth> <texture>
//     set <job> <set> <binding> <element> <name>
//     push <job> <buffer>
//     run <job>
//     show <buffer>
//
// - `<data>` is hexadecimal bytes without spaces, or `@` and the path of a file. What it leaves open is zero. Data that is too long loses its end.
// - `<shape>` is 1d, 2d, 3d or cube. A cube counts its faces as layers, and `-` means that the texture is not an array.
// - A texture with several samples has the texels of all samples side by side. All of them have to be equal, because Vulkan copies nothing into such textures.
// - `<use>` joins read, write and target with `+`.
// - `view` lets a shader read or write a buffer as texels.
// - The words of a sampler are linear or point, repeat, clamp or mirror, and the name of a comparison such as less.
// - `address` writes the address of a buffer into 8 bytes of another one, or that of the byte at a distance from its start.
// - `push` gives the contents of a buffer as push constants.
// - `show` prints `<name> <hexadecimal bytes>`.
//
// The module itself says which kind of descriptor each binding has. A job that asks for a binding that no line sets does not run.
// The exit code is 1 for a mistake in the plan, 2 without a Vulkan device, 3 when a job lacks something, a module has no usable form, or the device reports an error or needs too much time, and 4 when the device lacks what a module or a resource needs.
#include <dlfcn.h>
#include <math.h>
#include <stdarg.h>
#include <stdbool.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>

#define VK_NO_PROTOTYPES
#include <vulkan/vulkan.h>

enum { WRONG = 1, NO_DEVICE = 2, BROKEN = 3, LACKING = 4 };

static void fail(int code, const char *format, ...) {
    va_list args;
    va_start(args, format);
    vfprintf(stderr, format, args);
    va_end(args);
    fputc('\n', stderr);
    exit(code);
}

/// Memory that lives as long as the program, which runs one plan.
static void *room(size_t count, size_t size) {
    void *made = calloc(count ? count : 1, size);
    if (!made) fail(BROKEN, "no memory");
    return made;
}

#define FUNCTIONS(X) \
    X(vkEnumeratePhysicalDevices) X(vkGetPhysicalDeviceProperties2) X(vkGetPhysicalDeviceFeatures2) X(vkGetPhysicalDeviceMemoryProperties) \
    X(vkGetPhysicalDeviceQueueFamilyProperties) X(vkGetPhysicalDeviceFormatProperties) X(vkGetPhysicalDeviceImageFormatProperties) X(vkEnumerateDeviceExtensionProperties) X(vkCreateDevice) X(vkGetDeviceQueue) \
    X(vkCreateBuffer) X(vkGetBufferMemoryRequirements) X(vkAllocateMemory) X(vkBindBufferMemory) X(vkMapMemory) X(vkGetBufferDeviceAddress) \
    X(vkCreateImage) X(vkGetImageMemoryRequirements) X(vkBindImageMemory) X(vkCreateImageView) X(vkCreateBufferView) X(vkCreateSampler) \
    X(vkCreateShaderModule) X(vkCreateDescriptorSetLayout) X(vkCreatePipelineLayout) X(vkCreateComputePipelines) X(vkCreateGraphicsPipelines) \
    X(vkCreateDescriptorPool) X(vkAllocateDescriptorSets) X(vkUpdateDescriptorSets) X(vkCreateCommandPool) X(vkAllocateCommandBuffers) \
    X(vkBeginCommandBuffer) X(vkEndCommandBuffer) X(vkQueueSubmit) X(vkCreateFence) X(vkWaitForFences) X(vkCmdBindPipeline) X(vkCmdBindDescriptorSets) \
    X(vkCmdPushConstants) X(vkCmdDispatch) X(vkCmdPipelineBarrier) X(vkCmdCopyBufferToImage) X(vkCmdClearColorImage) X(vkCmdClearDepthStencilImage) X(vkCmdBeginRendering) X(vkCmdEndRendering) \
    X(vkCmdBindVertexBuffers) X(vkCmdDraw)
#define DECLARE(name) static PFN_##name name;
FUNCTIONS(DECLARE)

static VkPhysicalDevice physical;
static VkDevice device;
static VkQueue queue;
static VkCommandPool commands;
static VkPhysicalDeviceMemoryProperties memories;

static void must(VkResult result, const char *what) {
    if (result == VK_ERROR_FORMAT_NOT_SUPPORTED || result == VK_ERROR_FEATURE_NOT_PRESENT) fail(LACKING, "%s: the device does not support it (%d)", what, result);
    if (result != VK_SUCCESS) fail(BROKEN, "%s: error %d", what, result);
}

/// What the device can do. All of it is turned on, so that only the modules decide what a run needs.
static VkPhysicalDeviceVulkan12Properties limits12 = {VK_STRUCTURE_TYPE_PHYSICAL_DEVICE_VULKAN_1_2_PROPERTIES};
static VkPhysicalDeviceVulkan11Properties limits11 = {VK_STRUCTURE_TYPE_PHYSICAL_DEVICE_VULKAN_1_1_PROPERTIES, &limits12};
static VkPhysicalDeviceProperties2 properties = {VK_STRUCTURE_TYPE_PHYSICAL_DEVICE_PROPERTIES_2, &limits11};
static VkPhysicalDeviceVulkan11Features f11 = {VK_STRUCTURE_TYPE_PHYSICAL_DEVICE_VULKAN_1_1_FEATURES};
static VkPhysicalDeviceVulkan12Features f12 = {VK_STRUCTURE_TYPE_PHYSICAL_DEVICE_VULKAN_1_2_FEATURES, &f11};
static VkPhysicalDeviceVulkan13Features f13 = {VK_STRUCTURE_TYPE_PHYSICAL_DEVICE_VULKAN_1_3_FEATURES, &f12};
static VkPhysicalDeviceFeatures2 features = {VK_STRUCTURE_TYPE_PHYSICAL_DEVICE_FEATURES_2, &f13};
static VkPhysicalDeviceShaderAtomicFloatFeaturesEXT atomicFloat = {VK_STRUCTURE_TYPE_PHYSICAL_DEVICE_SHADER_ATOMIC_FLOAT_FEATURES_EXT};
static VkPhysicalDeviceShaderAtomicFloat2FeaturesEXT atomicFloat2 = {VK_STRUCTURE_TYPE_PHYSICAL_DEVICE_SHADER_ATOMIC_FLOAT_2_FEATURES_EXT};
static VkPhysicalDeviceShaderImageAtomicInt64FeaturesEXT atomicImage = {VK_STRUCTURE_TYPE_PHYSICAL_DEVICE_SHADER_IMAGE_ATOMIC_INT64_FEATURES_EXT};
static VkPhysicalDeviceComputeShaderDerivativesFeaturesKHR derivatives = {VK_STRUCTURE_TYPE_PHYSICAL_DEVICE_COMPUTE_SHADER_DERIVATIVES_FEATURES_KHR};
static VkPhysicalDeviceFragmentShaderBarycentricFeaturesKHR barycentric = {VK_STRUCTURE_TYPE_PHYSICAL_DEVICE_FRAGMENT_SHADER_BARYCENTRIC_FEATURES_KHR};
static VkPhysicalDeviceShaderQuadControlFeaturesKHR quads = {VK_STRUCTURE_TYPE_PHYSICAL_DEVICE_SHADER_QUAD_CONTROL_FEATURES_KHR};
static VkPhysicalDeviceShaderMaximalReconvergenceFeaturesKHR reconvergence = {VK_STRUCTURE_TYPE_PHYSICAL_DEVICE_SHADER_MAXIMAL_RECONVERGENCE_FEATURES_KHR};
static VkPhysicalDeviceShaderSubgroupRotateFeaturesKHR rotation = {VK_STRUCTURE_TYPE_PHYSICAL_DEVICE_SHADER_SUBGROUP_ROTATE_FEATURES_KHR};
static VkPhysicalDeviceShaderReplicatedCompositesFeaturesEXT replication = {VK_STRUCTURE_TYPE_PHYSICAL_DEVICE_SHADER_REPLICATED_COMPOSITES_FEATURES_EXT};
static VkPhysicalDeviceShaderFloat8FeaturesEXT float8 = {VK_STRUCTURE_TYPE_PHYSICAL_DEVICE_SHADER_FLOAT8_FEATURES_EXT};
static VkPhysicalDeviceShaderBfloat16FeaturesKHR bfloat16 = {VK_STRUCTURE_TYPE_PHYSICAL_DEVICE_SHADER_BFLOAT16_FEATURES_KHR};

typedef struct { const char *extension; void *features; } Extra;
static const Extra EXTRAS[] = {
    {VK_EXT_SHADER_ATOMIC_FLOAT_EXTENSION_NAME, &atomicFloat},
    {VK_EXT_SHADER_ATOMIC_FLOAT_2_EXTENSION_NAME, &atomicFloat2},
    {VK_EXT_SHADER_IMAGE_ATOMIC_INT64_EXTENSION_NAME, &atomicImage},
    {VK_KHR_COMPUTE_SHADER_DERIVATIVES_EXTENSION_NAME, &derivatives},
    {VK_KHR_FRAGMENT_SHADER_BARYCENTRIC_EXTENSION_NAME, &barycentric},
    {VK_KHR_SHADER_QUAD_CONTROL_EXTENSION_NAME, &quads},
    {VK_KHR_SHADER_MAXIMAL_RECONVERGENCE_EXTENSION_NAME, &reconvergence},
    {VK_KHR_SHADER_SUBGROUP_ROTATE_EXTENSION_NAME, &rotation},
    {VK_EXT_SHADER_REPLICATED_COMPOSITES_EXTENSION_NAME, &replication},
    {VK_EXT_SHADER_FLOAT8_EXTENSION_NAME, &float8},
    {VK_KHR_SHADER_BFLOAT16_EXTENSION_NAME, &bfloat16},
    {VK_NV_SHADER_SUBGROUP_PARTITIONED_EXTENSION_NAME, NULL},
    {VK_EXT_SHADER_VIEWPORT_INDEX_LAYER_EXTENSION_NAME, NULL},
    {VK_EXT_SHADER_STENCIL_EXPORT_EXTENSION_NAME, NULL},
    {VK_KHR_SHADER_NON_SEMANTIC_INFO_EXTENSION_NAME, NULL},
    {VK_GOOGLE_HLSL_FUNCTIONALITY_1_EXTENSION_NAME, NULL},
    {VK_GOOGLE_USER_TYPE_EXTENSION_NAME, NULL},
    {"VK_KHR_portability_subset", NULL},
};
enum { EXTRA_COUNT = sizeof EXTRAS / sizeof *EXTRAS };
static bool isOn[EXTRA_COUNT];

static bool has(const char *extension) {
    for (int i = 0; i < EXTRA_COUNT; i++) if (!strcmp(EXTRAS[i].extension, extension)) return isOn[i];
    return false;
}

static PFN_vkGetInstanceProcAddr load(const char *asked) {
    const char *names[] = {asked, "libvulkan.so.1", "libvulkan.dylib", "libvulkan.1.dylib", "libMoltenVK.dylib"};
    for (size_t i = 0; i < (asked ? 1 : sizeof names / sizeof *names); i++) {
        void *library = names[i] ? dlopen(names[i], RTLD_NOW | RTLD_LOCAL) : NULL;
        if (!library) continue;
        // The loader has the first name. A driver by itself can have only the second one.
        void *entry = dlsym(library, "vkGetInstanceProcAddr");
        if (!entry) entry = dlsym(library, "vk_icdGetInstanceProcAddr");
        if (entry) return (PFN_vkGetInstanceProcAddr)entry;
    }
    fail(NO_DEVICE, "no Vulkan driver: %s", asked ? asked : "the system has no loader");
    return NULL;
}

/// The seconds that one run may take. A loop without an end would keep the device from everybody else.
/// A processor in the place of a device is many times slower, and it still has time for others.
static int longest = 10;
enum { LONGEST_ON_PROCESSOR = 120 };

static void start(const char *library) {
    PFN_vkGetInstanceProcAddr find = load(library);
    PFN_vkCreateInstance create = (PFN_vkCreateInstance)find(NULL, "vkCreateInstance");
    PFN_vkEnumerateInstanceExtensionProperties list = (PFN_vkEnumerateInstanceExtensionProperties)find(NULL, "vkEnumerateInstanceExtensionProperties");
    if (!create || !list) fail(NO_DEVICE, "the driver has no functions");
    uint32_t count = 0;
    list(NULL, &count, NULL);
    VkExtensionProperties *known = room(count, sizeof *known);
    list(NULL, &count, known);
    const char *portable = VK_KHR_PORTABILITY_ENUMERATION_EXTENSION_NAME;
    bool isPortable = false;
    for (uint32_t i = 0; i < count; i++) isPortable |= !strcmp(known[i].extensionName, portable);
    VkApplicationInfo app = {VK_STRUCTURE_TYPE_APPLICATION_INFO, .apiVersion = VK_API_VERSION_1_3};
    VkInstanceCreateInfo info = {VK_STRUCTURE_TYPE_INSTANCE_CREATE_INFO, .pApplicationInfo = &app};
    if (isPortable) {
        info.flags = VK_INSTANCE_CREATE_ENUMERATE_PORTABILITY_BIT_KHR;
        info.enabledExtensionCount = 1;
        info.ppEnabledExtensionNames = &portable;
    }
    VkInstance instance;
    VkResult made = create(&info, NULL, &instance);
    if (made != VK_SUCCESS) fail(NO_DEVICE, "no instance of Vulkan 1.3: error %d", made);
#define FIND(name) name = (PFN_##name)find(instance, #name);
    FUNCTIONS(FIND)
    count = 1;
    made = vkEnumeratePhysicalDevices(instance, &count, &physical);
    if (made < 0 || !count) fail(NO_DEVICE, "no Vulkan device");

    count = 0;
    vkEnumerateDeviceExtensionProperties(physical, NULL, &count, NULL);
    known = room(count, sizeof *known);
    vkEnumerateDeviceExtensionProperties(physical, NULL, &count, known);
    const char *names[EXTRA_COUNT];
    uint32_t used = 0;
    VkBaseOutStructure *last = (VkBaseOutStructure *)&f11;
    for (int i = 0; i < EXTRA_COUNT; i++) for (uint32_t k = 0; k < count; k++) {
        if (strcmp(known[k].extensionName, EXTRAS[i].extension)) continue;
        isOn[i] = true;
        names[used++] = EXTRAS[i].extension;
        if (EXTRAS[i].features) { last->pNext = EXTRAS[i].features; last = last->pNext; }
    }
    vkGetPhysicalDeviceProperties2(physical, &properties);
    if (properties.properties.deviceType == VK_PHYSICAL_DEVICE_TYPE_CPU) longest = LONGEST_ON_PROCESSOR;
    if (properties.properties.apiVersion < VK_API_VERSION_1_3) fail(NO_DEVICE, "%s has no Vulkan 1.3", properties.properties.deviceName);
    vkGetPhysicalDeviceFeatures2(physical, &features);
    vkGetPhysicalDeviceMemoryProperties(physical, &memories);

    count = 0;
    vkGetPhysicalDeviceQueueFamilyProperties(physical, &count, NULL);
    VkQueueFamilyProperties *families = room(count, sizeof *families);
    vkGetPhysicalDeviceQueueFamilyProperties(physical, &count, families);
    uint32_t family = 0;
    VkQueueFlags wanted = VK_QUEUE_GRAPHICS_BIT | VK_QUEUE_COMPUTE_BIT;
    while (family < count && (families[family].queueFlags & wanted) != wanted) family++;
    if (family == count) fail(NO_DEVICE, "%s has no queue that draws and computes", properties.properties.deviceName);
    float priority = 1;
    VkDeviceQueueCreateInfo one = {VK_STRUCTURE_TYPE_DEVICE_QUEUE_CREATE_INFO, .queueFamilyIndex = family, .queueCount = 1, .pQueuePriorities = &priority};
    VkDeviceCreateInfo with = {VK_STRUCTURE_TYPE_DEVICE_CREATE_INFO, .pNext = &features, .queueCreateInfoCount = 1, .pQueueCreateInfos = &one,
        .enabledExtensionCount = used, .ppEnabledExtensionNames = names};
    must(vkCreateDevice(physical, &with, NULL, &device), "vkCreateDevice");
    vkGetDeviceQueue(device, family, 0, &queue);
    VkCommandPoolCreateInfo pool = {VK_STRUCTURE_TYPE_COMMAND_POOL_CREATE_INFO, .queueFamilyIndex = family};
    must(vkCreateCommandPool(device, &pool, NULL, &commands), "vkCreateCommandPool");
}

typedef struct { const char *name; VkFormat format; uint32_t bytes; } Format;
static const Format FORMATS[] = {
    {"r8unorm", VK_FORMAT_R8_UNORM, 1}, {"r8snorm", VK_FORMAT_R8_SNORM, 1}, {"r8uint", VK_FORMAT_R8_UINT, 1}, {"r8sint", VK_FORMAT_R8_SINT, 1},
    {"r16unorm", VK_FORMAT_R16_UNORM, 2}, {"r16snorm", VK_FORMAT_R16_SNORM, 2}, {"r16uint", VK_FORMAT_R16_UINT, 2}, {"r16sint", VK_FORMAT_R16_SINT, 2}, {"r16float", VK_FORMAT_R16_SFLOAT, 2},
    {"rg8unorm", VK_FORMAT_R8G8_UNORM, 2}, {"rg8snorm", VK_FORMAT_R8G8_SNORM, 2}, {"rg8uint", VK_FORMAT_R8G8_UINT, 2}, {"rg8sint", VK_FORMAT_R8G8_SINT, 2},
    {"r32uint", VK_FORMAT_R32_UINT, 4}, {"r32sint", VK_FORMAT_R32_SINT, 4}, {"r32float", VK_FORMAT_R32_SFLOAT, 4},
    {"rg16unorm", VK_FORMAT_R16G16_UNORM, 4}, {"rg16snorm", VK_FORMAT_R16G16_SNORM, 4}, {"rg16uint", VK_FORMAT_R16G16_UINT, 4}, {"rg16sint", VK_FORMAT_R16G16_SINT, 4}, {"rg16float", VK_FORMAT_R16G16_SFLOAT, 4},
    {"rgba8unorm", VK_FORMAT_R8G8B8A8_UNORM, 4}, {"rgba8unorm_srgb", VK_FORMAT_R8G8B8A8_SRGB, 4}, {"rgba8snorm", VK_FORMAT_R8G8B8A8_SNORM, 4}, {"rgba8uint", VK_FORMAT_R8G8B8A8_UINT, 4}, {"rgba8sint", VK_FORMAT_R8G8B8A8_SINT, 4},
    {"bgra8unorm", VK_FORMAT_B8G8R8A8_UNORM, 4}, {"rgb10a2unorm", VK_FORMAT_A2B10G10R10_UNORM_PACK32, 4}, {"rgb10a2uint", VK_FORMAT_A2B10G10R10_UINT_PACK32, 4}, {"rg11b10float", VK_FORMAT_B10G11R11_UFLOAT_PACK32, 4},
    {"r64uint", VK_FORMAT_R64_UINT, 8}, {"r64sint", VK_FORMAT_R64_SINT, 8},
    {"rg32uint", VK_FORMAT_R32G32_UINT, 8}, {"rg32sint", VK_FORMAT_R32G32_SINT, 8}, {"rg32float", VK_FORMAT_R32G32_SFLOAT, 8},
    {"rgba16unorm", VK_FORMAT_R16G16B16A16_UNORM, 8}, {"rgba16snorm", VK_FORMAT_R16G16B16A16_SNORM, 8}, {"rgba16uint", VK_FORMAT_R16G16B16A16_UINT, 8}, {"rgba16sint", VK_FORMAT_R16G16B16A16_SINT, 8}, {"rgba16float", VK_FORMAT_R16G16B16A16_SFLOAT, 8},
    {"rgb32uint", VK_FORMAT_R32G32B32_UINT, 12}, {"rgb32sint", VK_FORMAT_R32G32B32_SINT, 12}, {"rgb32float", VK_FORMAT_R32G32B32_SFLOAT, 12},
    {"rgba32uint", VK_FORMAT_R32G32B32A32_UINT, 16}, {"rgba32sint", VK_FORMAT_R32G32B32A32_SINT, 16}, {"rgba32float", VK_FORMAT_R32G32B32A32_SFLOAT, 16},
    {"depth16unorm", VK_FORMAT_D16_UNORM, 2}, {"depth32float", VK_FORMAT_D32_SFLOAT, 4},
};

/// The memory type that has all of these properties.
static VkDeviceMemory allocate(VkMemoryRequirements needs, VkMemoryPropertyFlags wanted, bool hasAddress) {
    for (uint32_t i = 0; i < memories.memoryTypeCount; i++) {
        if (!(needs.memoryTypeBits >> i & 1) || (memories.memoryTypes[i].propertyFlags & wanted) != wanted) continue;
        VkMemoryAllocateFlagsInfo flags = {VK_STRUCTURE_TYPE_MEMORY_ALLOCATE_FLAGS_INFO, .flags = VK_MEMORY_ALLOCATE_DEVICE_ADDRESS_BIT};
        VkMemoryAllocateInfo info = {VK_STRUCTURE_TYPE_MEMORY_ALLOCATE_INFO, .pNext = hasAddress ? &flags : NULL, .allocationSize = needs.size, .memoryTypeIndex = i};
        VkDeviceMemory memory;
        must(vkAllocateMemory(device, &info, NULL, &memory), "vkAllocateMemory");
        return memory;
    }
    fail(LACKING, "the device has no memory of the wanted type");
    return VK_NULL_HANDLE;
}

typedef struct {
    const char *name;
    VkBuffer buffer;
    size_t size;
    uint8_t *mapped;
    VkBufferView texels;
    VkImage image;
    VkImageView view;
    const Format *format;
    VkImageAspectFlags aspect;
    uint32_t width, height, depth, layers, samples;
    VkSampler sampler;
} Resource;

static Resource newBuffer(size_t size) {
    Resource r = {.size = size};
    VkBufferUsageFlags usage = VK_BUFFER_USAGE_TRANSFER_SRC_BIT | VK_BUFFER_USAGE_TRANSFER_DST_BIT | VK_BUFFER_USAGE_UNIFORM_BUFFER_BIT | VK_BUFFER_USAGE_STORAGE_BUFFER_BIT
        | VK_BUFFER_USAGE_UNIFORM_TEXEL_BUFFER_BIT | VK_BUFFER_USAGE_STORAGE_TEXEL_BUFFER_BIT | VK_BUFFER_USAGE_VERTEX_BUFFER_BIT;
    if (f12.bufferDeviceAddress) usage |= VK_BUFFER_USAGE_SHADER_DEVICE_ADDRESS_BIT;
    VkBufferCreateInfo info = {VK_STRUCTURE_TYPE_BUFFER_CREATE_INFO, .size = size ? size : 4, .usage = usage};
    must(vkCreateBuffer(device, &info, NULL, &r.buffer), "vkCreateBuffer");
    VkMemoryRequirements needs;
    vkGetBufferMemoryRequirements(device, r.buffer, &needs);
    VkDeviceMemory memory = allocate(needs, VK_MEMORY_PROPERTY_HOST_VISIBLE_BIT | VK_MEMORY_PROPERTY_HOST_COHERENT_BIT, f12.bufferDeviceAddress);
    must(vkBindBufferMemory(device, r.buffer, memory, 0), "vkBindBufferMemory");
    must(vkMapMemory(device, memory, 0, VK_WHOLE_SIZE, 0, (void **)&r.mapped), "vkMapMemory");
    memset(r.mapped, 0, info.size);
    return r;
}

static VkCommandBuffer begin(void) {
    VkCommandBufferAllocateInfo info = {VK_STRUCTURE_TYPE_COMMAND_BUFFER_ALLOCATE_INFO, .commandPool = commands, .level = VK_COMMAND_BUFFER_LEVEL_PRIMARY, .commandBufferCount = 1};
    VkCommandBuffer c;
    must(vkAllocateCommandBuffers(device, &info, &c), "vkAllocateCommandBuffers");
    VkCommandBufferBeginInfo once = {VK_STRUCTURE_TYPE_COMMAND_BUFFER_BEGIN_INFO, .flags = VK_COMMAND_BUFFER_USAGE_ONE_TIME_SUBMIT_BIT};
    must(vkBeginCommandBuffer(c, &once), "vkBeginCommandBuffer");
    return c;
}

static void finish(VkCommandBuffer c, const char *what) {
    // Whatever wrote something, the host and all later commands see it.
    VkMemoryBarrier all = {VK_STRUCTURE_TYPE_MEMORY_BARRIER, .srcAccessMask = VK_ACCESS_MEMORY_WRITE_BIT, .dstAccessMask = VK_ACCESS_MEMORY_READ_BIT | VK_ACCESS_MEMORY_WRITE_BIT | VK_ACCESS_HOST_READ_BIT};
    vkCmdPipelineBarrier(c, VK_PIPELINE_STAGE_ALL_COMMANDS_BIT, VK_PIPELINE_STAGE_ALL_COMMANDS_BIT | VK_PIPELINE_STAGE_HOST_BIT, 0, 1, &all, 0, NULL, 0, NULL);
    must(vkEndCommandBuffer(c), what);
    VkFenceCreateInfo info = {VK_STRUCTURE_TYPE_FENCE_CREATE_INFO};
    VkFence fence;
    must(vkCreateFence(device, &info, NULL, &fence), "vkCreateFence");
    VkSubmitInfo submit = {VK_STRUCTURE_TYPE_SUBMIT_INFO, .commandBufferCount = 1, .pCommandBuffers = &c};
    must(vkQueueSubmit(queue, 1, &submit, fence), what);
    VkResult result = vkWaitForFences(device, 1, &fence, VK_TRUE, longest * 1000000000ull);
    if (result == VK_TIMEOUT) {
        fprintf(stderr, "%s: the device is not ready after %d seconds\n", what, longest);
        // A driver that is still busy must not keep the program from ending.
        _Exit(BROKEN);
    }
    must(result, what);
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
    fail(WRONG, "no format '%s'", name);
    return NULL;
}

static uint8_t *readFile(const char *path, size_t *size) {
    FILE *file = fopen(path, "rb");
    if (!file) fail(WRONG, "%s cannot be read", path);
    size_t room_ = 1 << 16, used = 0, got;
    uint8_t *bytes = malloc(room_ + 1);
    while (bytes && (got = fread(bytes + used, 1, room_ - used, file))) {
        used += got;
        if (used == room_) bytes = realloc(bytes, (room_ *= 2) + 1);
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

static Resource newTexture(char **w) {
    static const char *SHAPES[] = {"1d", "2d", "3d", "cube"};
    int shape = position(w[2], SHAPES, 4);
    if (shape < 0) fail(WRONG, "no shape '%s'", w[2]);
    bool isArray = strcmp(w[7], "-"), isCube = shape == 3;
    Resource r = {.format = formatOf(w[3]), .width = (uint32_t)number(w[4]), .height = (uint32_t)number(w[5]), .depth = (uint32_t)number(w[6])};
    r.layers = isArray ? (uint32_t)number(w[7]) : isCube ? 6 : 1;
    r.samples = (uint32_t)number(w[9]);
    bool isDepth = r.format->format == VK_FORMAT_D16_UNORM || r.format->format == VK_FORMAT_D32_SFLOAT;
    r.aspect = isDepth ? VK_IMAGE_ASPECT_DEPTH_BIT : VK_IMAGE_ASPECT_COLOR_BIT;
    VkFormatProperties can;
    vkGetPhysicalDeviceFormatProperties(physical, r.format->format, &can);
    VkImageUsageFlags usage = VK_IMAGE_USAGE_TRANSFER_DST_BIT | VK_IMAGE_USAGE_TRANSFER_SRC_BIT;
    struct { const char *word; VkImageUsageFlags usage; VkFormatFeatureFlags needs; } uses[] = {
        {"read", VK_IMAGE_USAGE_SAMPLED_BIT, VK_FORMAT_FEATURE_SAMPLED_IMAGE_BIT},
        {"write", VK_IMAGE_USAGE_STORAGE_BIT, VK_FORMAT_FEATURE_STORAGE_IMAGE_BIT},
        {"target", isDepth ? VK_IMAGE_USAGE_DEPTH_STENCIL_ATTACHMENT_BIT : VK_IMAGE_USAGE_COLOR_ATTACHMENT_BIT, isDepth ? VK_FORMAT_FEATURE_DEPTH_STENCIL_ATTACHMENT_BIT : VK_FORMAT_FEATURE_COLOR_ATTACHMENT_BIT},
    };
    for (int i = 0; i < 3; i++) if (strstr(w[10], uses[i].word)) {
        if (!(can.optimalTilingFeatures & uses[i].needs)) fail(LACKING, "the device cannot %s textures of %s", uses[i].word, w[3]);
        usage |= uses[i].usage;
    }
    VkImageCreateInfo info = {VK_STRUCTURE_TYPE_IMAGE_CREATE_INFO, .flags = isCube ? VK_IMAGE_CREATE_CUBE_COMPATIBLE_BIT : 0,
        .imageType = shape == 0 ? VK_IMAGE_TYPE_1D : shape == 2 ? VK_IMAGE_TYPE_3D : VK_IMAGE_TYPE_2D, .format = r.format->format,
        .extent = {r.width, r.height, r.depth}, .mipLevels = (uint32_t)number(w[8]), .arrayLayers = r.layers, .samples = (VkSampleCountFlagBits)r.samples,
        .tiling = VK_IMAGE_TILING_OPTIMAL, .usage = usage};
    VkImageFormatProperties limits;
    VkResult known = vkGetPhysicalDeviceImageFormatProperties(physical, info.format, info.imageType, info.tiling, info.usage, info.flags, &limits);
    if (known != VK_SUCCESS || !(limits.sampleCounts & info.samples) || limits.maxMipLevels < info.mipLevels || limits.maxArrayLayers < info.arrayLayers) fail(LACKING, "the device has no such texture as %s", w[1]);
    must(vkCreateImage(device, &info, NULL, &r.image), w[1]);
    VkMemoryRequirements needs;
    vkGetImageMemoryRequirements(device, r.image, &needs);
    must(vkBindImageMemory(device, r.image, allocate(needs, 0, false), 0), "vkBindImageMemory");
    static const VkImageViewType TYPES[] = {VK_IMAGE_VIEW_TYPE_1D, VK_IMAGE_VIEW_TYPE_2D, VK_IMAGE_VIEW_TYPE_3D, VK_IMAGE_VIEW_TYPE_CUBE,
        VK_IMAGE_VIEW_TYPE_1D_ARRAY, VK_IMAGE_VIEW_TYPE_2D_ARRAY, VK_IMAGE_VIEW_TYPE_3D, VK_IMAGE_VIEW_TYPE_CUBE_ARRAY};
    VkImageViewCreateInfo view = {VK_STRUCTURE_TYPE_IMAGE_VIEW_CREATE_INFO, .image = r.image, .viewType = TYPES[shape + (isArray ? 4 : 0)], .format = r.format->format,
        .subresourceRange = {r.aspect, 0, VK_REMAINING_MIP_LEVELS, 0, VK_REMAINING_ARRAY_LAYERS}};
    must(vkCreateImageView(device, &view, NULL, &r.view), w[1]);
    // One layout serves every use, so nothing has to be remembered about it.
    VkImageMemoryBarrier first = {VK_STRUCTURE_TYPE_IMAGE_MEMORY_BARRIER, .dstAccessMask = VK_ACCESS_MEMORY_WRITE_BIT, .oldLayout = VK_IMAGE_LAYOUT_UNDEFINED, .newLayout = VK_IMAGE_LAYOUT_GENERAL,
        .srcQueueFamilyIndex = VK_QUEUE_FAMILY_IGNORED, .dstQueueFamilyIndex = VK_QUEUE_FAMILY_IGNORED, .image = r.image, .subresourceRange = view.subresourceRange};
    VkCommandBuffer c = begin();
    vkCmdPipelineBarrier(c, VK_PIPELINE_STAGE_TOP_OF_PIPE_BIT, VK_PIPELINE_STAGE_ALL_COMMANDS_BIT, 0, 0, NULL, 0, NULL, 1, &first);
    finish(c, w[1]);
    return r;
}

static float half(uint32_t bits) {
    uint32_t exponent = bits >> 10 & 31, digits = (bits & 1023) | (exponent ? 1024 : 0);
    float value = exponent == 31 ? INFINITY : exponent > 25 ? (float)(digits << (exponent - 25)) : (float)digits / (float)(1 << (25 - (exponent ? exponent : 1)));
    return bits >> 15 ? -value : value;
}

/// The numbers of a texel, as a command wants them that fills a whole texture.
static VkClearColorValue numbersOf(const Format *f, const uint8_t *texel) {
    static const char *KINDS[] = {"unorm", "snorm", "uint", "sint", "float"};
    uint32_t parts = !strncmp(f->name, "rgba", 4) ? 4 : !strncmp(f->name, "rgb", 3) ? 3 : !strncmp(f->name, "rg", 2) ? 2 : 1, bytes = f->bytes / parts;
    const char *kind = f->name + strspn(f->name, "rgba0123456789");
    int is = position(kind, KINDS, 5);
    if (is < 0 || bytes * parts != f->bytes || bytes == 8 || bytes == 3) fail(LACKING, "no texture with several samples of %s can be filled", f->name);
    VkClearColorValue all = {0};
    for (uint32_t i = 0; i < parts; i++) {
        uint32_t bits = 0;
        memcpy(&bits, texel + i * bytes, bytes);
        int32_t number = (int32_t)(bits << (32 - 8 * bytes)) >> (32 - 8 * bytes);
        if (is == 0) all.float32[i] = (float)bits / (float)(bytes == 1 ? 255 : 65535);
        else if (is == 1) all.float32[i] = (float)number / (float)(bytes == 1 ? 127 : 32767);
        else if (is == 4 && bytes == 2) all.float32[i] = half(bits);
        else all.int32[i] = is == 3 ? number : (int32_t)bits;
    }
    return all;
}

static void fillSamples(const Resource *r, uint32_t layer, const char *word) {
    uint32_t bytes = r->format->bytes, count = r->width * r->height * r->samples;
    uint8_t *texels = room(count, bytes);
    fill(texels, (size_t)count * bytes, word);
    for (uint32_t i = 1; i < count; i++) if (memcmp(texels, texels + i * bytes, bytes)) fail(LACKING, "the texels of a texture with several samples have to be equal");
    VkImageSubresourceRange range = {r->aspect, 0, 1, layer, 1};
    VkCommandBuffer c = begin();
    if (r->aspect == VK_IMAGE_ASPECT_DEPTH_BIT) {
        VkClearDepthStencilValue depth = {0};
        if (bytes == 4) memcpy(&depth.depth, texels, 4);
        else depth.depth = (float)(texels[0] | texels[1] << 8) / 65535;
        vkCmdClearDepthStencilImage(c, r->image, VK_IMAGE_LAYOUT_GENERAL, &depth, 1, &range);
    } else {
        VkClearColorValue colour = numbersOf(r->format, texels);
        vkCmdClearColorImage(c, r->image, VK_IMAGE_LAYOUT_GENERAL, &colour, 1, &range);
    }
    finish(c, r->name);
}

static void putTexels(const Resource *r, uint32_t layer, uint32_t level, const char *word) {
    if (r->samples > 1) { fillSamples(r, layer, word); return; }
    uint32_t w = r->width >> level, h = r->height >> level, d = r->depth >> level;
    VkExtent3D size = {w ? w : 1, h ? h : 1, d ? d : 1};
    Resource from = newBuffer((size_t)size.width * size.height * size.depth * r->format->bytes);
    fill(from.mapped, from.size, word);
    VkBufferImageCopy copy = {.imageSubresource = {r->aspect, level, layer, 1}, .imageExtent = size};
    VkCommandBuffer c = begin();
    vkCmdCopyBufferToImage(c, from.buffer, r->image, VK_IMAGE_LAYOUT_GENERAL, 1, &copy);
    finish(c, r->name);
}

static Resource newView(const Resource *from, const Format *f) {
    VkFormatProperties can;
    vkGetPhysicalDeviceFormatProperties(physical, f->format, &can);
    if (!can.bufferFeatures) fail(LACKING, "the device has no buffers with texels of %s", f->name);
    VkBufferViewCreateInfo info = {VK_STRUCTURE_TYPE_BUFFER_VIEW_CREATE_INFO, .buffer = from->buffer, .format = f->format, .range = from->size / f->bytes * f->bytes};
    Resource r = {0};
    must(vkCreateBufferView(device, &info, NULL, &r.texels), "vkCreateBufferView");
    return r;
}

static Resource newSampler(char **w, int count) {
    static const char *WRAPS[] = {"repeat", "mirror", "clamp"};
    static const char *COMPARISONS[] = {"never", "less", "equal", "lessequal", "greater", "notequal", "greaterequal", "always"};
    VkSamplerCreateInfo info = {VK_STRUCTURE_TYPE_SAMPLER_CREATE_INFO, .maxLod = VK_LOD_CLAMP_NONE};
    for (int i = 2; i < count; i++) {
        int wrap = position(w[i], WRAPS, 3), comparison = position(w[i], COMPARISONS, 8);
        if (!strcmp(w[i], "linear")) { info.minFilter = info.magFilter = VK_FILTER_LINEAR; info.mipmapMode = VK_SAMPLER_MIPMAP_MODE_LINEAR; }
        else if (!strcmp(w[i], "point")) { info.minFilter = info.magFilter = VK_FILTER_NEAREST; info.mipmapMode = VK_SAMPLER_MIPMAP_MODE_NEAREST; }
        else if (wrap >= 0) info.addressModeU = info.addressModeV = info.addressModeW = (VkSamplerAddressMode)wrap;
        // A sampler that never compares is an ordinary one.
        else if (comparison >= 0) { info.compareEnable = comparison > 0; info.compareOp = (VkCompareOp)comparison; }
        else fail(WRONG, "no sampler word '%s'", w[i]);
    }
    Resource r = {0};
    must(vkCreateSampler(device, &info, NULL, &r.sampler), "vkCreateSampler");
    return r;
}

/// A descriptor that a module asks for. One without a length has as many elements as the plan sets.
typedef struct { uint32_t set, binding, count; VkDescriptorType type; } Need;

typedef struct {
    const char *name;
    VkShaderModule module;
    const char *entry;
    uint32_t stage;
    Need *needs;
    uint32_t count;
    bool hasConstants;
} Program;

/// The parts of SPIR-V that say what a module asks for.
enum {
    OpExtension = 10, OpEntryPoint = 15, OpExecutionMode = 16, OpCapability = 17, OpTypeFloat = 22, OpTypeImage = 25, OpTypeSampler = 26, OpTypeSampledImage = 27, OpTypeArray = 28, OpTypeRuntimeArray = 29, OpTypePointer = 32,
    OpConstant = 43, OpSpecConstant = 50, OpVariable = 59, OpImageTexelPointer = 60, OpDecorate = 71, OpTypeAccelerationStructureKHR = 5341,
    ModelVertex = 0, ModelFragment = 4, ModelGLCompute = 5,
    ClassUniform = 2, ClassPushConstant = 9, ClassStorageBuffer = 12,
    DecorationBufferBlock = 3, DecorationBinding = 33, DecorationDescriptorSet = 34, DimBuffer = 5, DimSubpassData = 6,
};

/// Whether the device can do what a capability stands for. What is not in the table is part of every device or found out by the driver.
static const char *lacks(uint32_t capability) {
    VkPhysicalDeviceFeatures *f = &features.features;
    VkSubgroupFeatureFlags waves = limits11.subgroupSupportedOperations;
    bool hasFloat = has(VK_EXT_SHADER_ATOMIC_FLOAT_EXTENSION_NAME), hasFloat2 = has(VK_EXT_SHADER_ATOMIC_FLOAT_2_EXTENSION_NAME);
    struct { uint32_t capability; bool isThere; const char *name; } all[] = {
        {2, f->geometryShader, "Geometry"}, {3, f->tessellationShader, "Tessellation"}, {9, f12.shaderFloat16, "Float16"}, {10, f->shaderFloat64, "Float64"}, {11, f->shaderInt64, "Int64"},
        {12, f12.shaderBufferInt64Atomics, "Int64Atomics"}, {22, f->shaderInt16, "Int16"}, {39, f12.shaderInt8, "Int8"},
        {25, f->shaderImageGatherExtended, "ImageGatherExtended"}, {27, f->shaderStorageImageMultisample, "StorageImageMultisample"},
        {28, f->shaderUniformBufferArrayDynamicIndexing, "UniformBufferArrayDynamicIndexing"}, {29, f->shaderSampledImageArrayDynamicIndexing, "SampledImageArrayDynamicIndexing"},
        {30, f->shaderStorageBufferArrayDynamicIndexing, "StorageBufferArrayDynamicIndexing"}, {31, f->shaderStorageImageArrayDynamicIndexing, "StorageImageArrayDynamicIndexing"},
        {32, f->shaderClipDistance, "ClipDistance"}, {33, f->shaderCullDistance, "CullDistance"}, {34, f->imageCubeArray, "ImageCubeArray"}, {35, f->sampleRateShading, "SampleRateShading"},
        {41, f->shaderResourceResidency, "SparseResidency"}, {42, f->shaderResourceMinLod, "MinLod"}, {45, f->imageCubeArray, "SampledCubeArray"},
        {48, f->shaderStorageImageMultisample, "ImageMSArray"}, {49, f->shaderStorageImageExtendedFormats, "StorageImageExtendedFormats"},
        {55, f->shaderStorageImageReadWithoutFormat, "StorageImageReadWithoutFormat"}, {56, f->shaderStorageImageWriteWithoutFormat, "StorageImageWriteWithoutFormat"}, {57, f->multiViewport, "MultiViewport"},
        {61, waves & VK_SUBGROUP_FEATURE_BASIC_BIT, "GroupNonUniform"}, {62, waves & VK_SUBGROUP_FEATURE_VOTE_BIT, "GroupNonUniformVote"}, {63, waves & VK_SUBGROUP_FEATURE_ARITHMETIC_BIT, "GroupNonUniformArithmetic"},
        {64, waves & VK_SUBGROUP_FEATURE_BALLOT_BIT, "GroupNonUniformBallot"}, {65, waves & VK_SUBGROUP_FEATURE_SHUFFLE_BIT, "GroupNonUniformShuffle"},
        {66, waves & VK_SUBGROUP_FEATURE_SHUFFLE_RELATIVE_BIT, "GroupNonUniformShuffleRelative"}, {67, waves & VK_SUBGROUP_FEATURE_CLUSTERED_BIT, "GroupNonUniformClustered"}, {68, waves & VK_SUBGROUP_FEATURE_QUAD_BIT, "GroupNonUniformQuad"},
        {69, f12.shaderOutputLayer, "ShaderLayer"}, {70, f12.shaderOutputViewportIndex, "ShaderViewportIndex"},
        {4427, f11.shaderDrawParameters, "DrawParameters"}, {4431, false, "FragmentShadingRateKHR"},
        {4433, f11.storageBuffer16BitAccess, "StorageBuffer16BitAccess"}, {4434, f11.uniformAndStorageBuffer16BitAccess, "UniformAndStorageBuffer16BitAccess"}, {4435, f11.storagePushConstant16, "StoragePushConstant16"}, {4436, f11.storageInputOutput16, "StorageInputOutput16"},
        {4439, f11.multiview, "MultiView"}, {4441, f11.variablePointersStorageBuffer, "VariablePointersStorageBuffer"}, {4442, f11.variablePointers, "VariablePointers"},
        {4448, f12.storageBuffer8BitAccess, "StorageBuffer8BitAccess"}, {4449, f12.uniformAndStorageBuffer8BitAccess, "UniformAndStorageBuffer8BitAccess"}, {4450, f12.storagePushConstant8, "StoragePushConstant8"},
        {4464, limits11.pNext, "DenormPreserve"}, {4465, limits11.pNext, "DenormFlushToZero"}, {4466, limits11.pNext, "SignedZeroInfNanPreserve"}, {4467, limits11.pNext, "RoundingModeRTE"}, {4468, limits11.pNext, "RoundingModeRTZ"},
        {4472, false, "RayQueryKHR"}, {4479, false, "RayTracingKHR"}, {5013, has(VK_EXT_SHADER_STENCIL_EXPORT_EXTENSION_NAME), "StencilExportEXT"}, {5016, atomicImage.shaderImageInt64Atomics, "Int64ImageEXT"}, {5055, false, "ShaderClockKHR"},
        {5254, f12.shaderOutputLayer && f12.shaderOutputViewportIndex, "ShaderViewportIndexLayerEXT"}, {5283, false, "MeshShadingEXT"}, {5284, barycentric.fragmentShaderBarycentric, "FragmentBarycentricKHR"},
        {5288, derivatives.computeDerivativeGroupQuads, "ComputeDerivativeGroupQuadsKHR"}, {5350, derivatives.computeDerivativeGroupLinear, "ComputeDerivativeGroupLinearKHR"},
        {5297, has(VK_NV_SHADER_SUBGROUP_PARTITIONED_EXTENSION_NAME) && waves & VK_SUBGROUP_FEATURE_PARTITIONED_BIT_NV, "GroupNonUniformPartitionedNV"},
        {5301, f12.descriptorIndexing, "ShaderNonUniform"}, {5302, f12.runtimeDescriptorArray, "RuntimeDescriptorArray"},
        {5306, f12.shaderUniformBufferArrayNonUniformIndexing, "UniformBufferArrayNonUniformIndexing"}, {5307, f12.shaderSampledImageArrayNonUniformIndexing, "SampledImageArrayNonUniformIndexing"},
        {5308, f12.shaderStorageBufferArrayNonUniformIndexing, "StorageBufferArrayNonUniformIndexing"}, {5309, f12.shaderStorageImageArrayNonUniformIndexing, "StorageImageArrayNonUniformIndexing"},
        {5345, f12.vulkanMemoryModel, "VulkanMemoryModel"}, {5346, f12.vulkanMemoryModelDeviceScope, "VulkanMemoryModelDeviceScope"}, {5347, f12.bufferDeviceAddress, "PhysicalStorageBufferAddresses"},
        {5363, false, "FragmentShaderSampleInterlockEXT"}, {5378, false, "FragmentShaderPixelInterlockEXT"}, {5379, f13.shaderDemoteToHelperInvocation, "DemoteToHelperInvocation"},
        {5394, false, "CooperativeVectorNV"}, {5435, false, "CooperativeVectorTrainingNV"}, {6022, false, "CooperativeMatrixKHR"},
        {4212, float8.shaderFloat8, "Float8EXT"}, {5116, bfloat16.shaderBFloat16Type, "BFloat16TypeKHR"},
        {5612, hasFloat2 && atomicFloat2.shaderBufferFloat32AtomicMinMax, "AtomicFloat32MinMaxEXT"}, {5613, hasFloat2 && atomicFloat2.shaderBufferFloat64AtomicMinMax, "AtomicFloat64MinMaxEXT"}, {5616, hasFloat2 && atomicFloat2.shaderBufferFloat16AtomicMinMax, "AtomicFloat16MinMaxEXT"},
        {6033, hasFloat && atomicFloat.shaderBufferFloat32AtomicAdd, "AtomicFloat32AddEXT"}, {6034, hasFloat && atomicFloat.shaderBufferFloat64AtomicAdd, "AtomicFloat64AddEXT"}, {6095, hasFloat2 && atomicFloat2.shaderBufferFloat16AtomicAdd, "AtomicFloat16AddEXT"},
        {5404, false, "AtomicFloat16VectorNV"}, {4408, false, "TileImageColorReadAccessEXT"},
        {6017, f13.shaderIntegerDotProduct, "DotProductInput4x8Bit"}, {6018, f13.shaderIntegerDotProduct, "DotProductInput4x8BitPacked"}, {6019, f13.shaderIntegerDotProduct, "DotProduct"},
        {5087, quads.shaderQuadControl, "QuadControlKHR"}, {6024, replication.shaderReplicatedComposites, "ReplicatedCompositesEXT"}, {6026, rotation.shaderSubgroupRotate, "GroupNonUniformRotateKHR"},
        // Every device has these.
        {0, true, "Matrix"}, {1, true, "Shader"}, {40, true, "InputAttachment"}, {43, true, "Sampled1D"}, {44, true, "Image1D"},
        {46, true, "SampledBuffer"}, {47, true, "ImageBuffer"}, {50, true, "ImageQuery"}, {51, true, "DerivativeControl"},
    };
    for (size_t i = 0; i < sizeof all / sizeof *all; i++) if (all[i].capability == capability) return all[i].isThere ? NULL : all[i].name;
    // A driver can stop the program, or run something else, when nobody has asked for the feature.
    static char unknown[64];
    snprintf(unknown, sizeof unknown, "capability %u that this program knows", capability);
    return unknown;
}

/// Whether the device knows an extension of SPIR-V that comes without a capability. A driver that does not can crash.
static bool knows(const char *extension) {
    struct { const char *name; bool isThere; } all[] = {
        {"SPV_KHR_quad_control", quads.shaderQuadControl}, {"SPV_KHR_maximal_reconvergence", reconvergence.shaderMaximalReconvergence},
    };
    for (size_t i = 0; i < sizeof all / sizeof *all; i++) if (!strcmp(all[i].name, extension)) return all[i].isThere;
    return true;
}

/// Whether the device keeps a promise about floats of `bits` bits. The capability for it does not say for which floats.
static bool promises(uint32_t mode, uint32_t bits) {
    VkPhysicalDeviceVulkan12Properties *l = &limits12;
    struct { uint32_t mode; VkBool32 f16, f32, f64; } all[] = {
        {4459, l->shaderDenormPreserveFloat16, l->shaderDenormPreserveFloat32, l->shaderDenormPreserveFloat64},
        {4460, l->shaderDenormFlushToZeroFloat16, l->shaderDenormFlushToZeroFloat32, l->shaderDenormFlushToZeroFloat64},
        {4461, l->shaderSignedZeroInfNanPreserveFloat16, l->shaderSignedZeroInfNanPreserveFloat32, l->shaderSignedZeroInfNanPreserveFloat64},
        {4462, l->shaderRoundingModeRTEFloat16, l->shaderRoundingModeRTEFloat32, l->shaderRoundingModeRTEFloat64},
        {4463, l->shaderRoundingModeRTZFloat16, l->shaderRoundingModeRTZFloat32, l->shaderRoundingModeRTZFloat64},
    };
    for (size_t i = 0; i < sizeof all / sizeof *all; i++)
        if (all[i].mode == mode) return bits == 16 ? all[i].f16 : bits == 32 ? all[i].f32 : all[i].f64;
    return true;
}

/// Reads which descriptors a module declares. The numbers of the plan are the same ones.
static Program newProgram(const char *name, const char *path) {
    size_t size;
    uint32_t *words = (uint32_t *)readFile(path, &size);
    size_t count = size / 4;
    if (count < 5 || words[0] != 0x07230203) fail(BROKEN, "%s is not a SPIR-V module", path);
    Program p = {.name = name};
    uint32_t bound = words[3];
    // For each ID the instruction that makes it, and what decorations say about it.
    uint32_t **made = room(bound, sizeof *made);
    uint32_t *set = room(bound, 4), *binding = room(bound, 4);
    bool *hasBinding = room(bound, 1), *isBufferBlock = room(bound, 1);
    for (size_t at = 5, length; at < count; at += length) {
        uint32_t *i = words + at, op = i[0] & 0xffff;
        length = i[0] >> 16;
        if (!length || at + length > count) fail(BROKEN, "%s ends in the middle of an instruction", path);
        if (op == OpCapability) {
            const char *missing = lacks(i[1]);
            if (missing) fail(LACKING, "%s: the device has no %s", path, missing);
        } else if (op == OpExtension) {
            if (!knows((const char *)(i + 1))) fail(LACKING, "%s: the device has no %s", path, (const char *)(i + 1));
        } else if (op == OpExecutionMode) {
            if (length > 3 && !promises(i[2], i[3])) fail(LACKING, "%s: the device has no execution mode %u for %u bits", path, i[2], i[3]);
        } else if (op == OpEntryPoint) {
            if (p.entry) fail(BROKEN, "%s has several entry points", path);
            p.stage = i[1];
            p.entry = (const char *)(i + 3);
        } else if (op == OpDecorate) {
            if (i[2] == DecorationDescriptorSet) set[i[1]] = i[3];
            if (i[2] == DecorationBinding) { binding[i[1]] = i[3]; hasBinding[i[1]] = true; }
            if (i[2] == DecorationBufferBlock) isBufferBlock[i[1]] = true;
        } else if (op == OpImageTexelPointer) {
            uint32_t *type = made[made[i[1]][3]];
            // The capabilities for atomic instructions on floats do not tell buffers from images.
            if (type && (type[0] & 0xffff) == OpTypeFloat && !atomicFloat.shaderImageFloat32AtomicAdd)
                fail(LACKING, "%s: the device has no atomic instructions on images of floats", path);
        } else if (op == OpTypeFloat || (op >= OpTypeImage && op <= OpTypePointer)) made[i[1]] = i;
        else if (op == OpTypeAccelerationStructureKHR) made[i[1]] = i;
        else if (op == OpConstant || op == OpSpecConstant || op == OpVariable) made[i[2]] = i;
    }
    if (!p.entry) fail(BROKEN, "%s has no entry point", path);
    p.needs = room(bound, sizeof *p.needs);
    for (uint32_t id = 0; id < bound; id++) {
        uint32_t *v = made[id];
        if (!v || (v[0] & 0xffff) != OpVariable) continue;
        if (v[3] == ClassPushConstant) p.hasConstants = true;
        if (!hasBinding[id]) continue;
        Need n = {set[id], binding[id], 1, VK_DESCRIPTOR_TYPE_UNIFORM_BUFFER};
        uint32_t type = made[v[1]][3];
        while (made[type] && ((made[type][0] & 0xffff) == OpTypeArray || (made[type][0] & 0xffff) == OpTypeRuntimeArray)) {
            bool isOpen = (made[type][0] & 0xffff) == OpTypeRuntimeArray;
            n.count *= isOpen ? 0 : made[made[type][3]][3];
            type = made[type][2];
        }
        uint32_t *t = made[type];
        uint32_t op = t ? t[0] & 0xffff : 0;
        if (op == OpTypeImage) {
            bool isStorage = t[7] == 2;
            n.type = t[3] == DimSubpassData ? VK_DESCRIPTOR_TYPE_INPUT_ATTACHMENT
                : t[3] == DimBuffer ? (isStorage ? VK_DESCRIPTOR_TYPE_STORAGE_TEXEL_BUFFER : VK_DESCRIPTOR_TYPE_UNIFORM_TEXEL_BUFFER)
                : isStorage ? VK_DESCRIPTOR_TYPE_STORAGE_IMAGE : VK_DESCRIPTOR_TYPE_SAMPLED_IMAGE;
        } else if (op == OpTypeSampler) n.type = VK_DESCRIPTOR_TYPE_SAMPLER;
        else if (op == OpTypeSampledImage) n.type = VK_DESCRIPTOR_TYPE_COMBINED_IMAGE_SAMPLER;
        else if (op == OpTypeAccelerationStructureKHR) n.type = VK_DESCRIPTOR_TYPE_ACCELERATION_STRUCTURE_KHR;
        else if (v[3] == ClassStorageBuffer || isBufferBlock[type]) n.type = VK_DESCRIPTOR_TYPE_STORAGE_BUFFER;
        p.needs[p.count++] = n;
    }
    VkShaderModuleCreateInfo info = {VK_STRUCTURE_TYPE_SHADER_MODULE_CREATE_INFO, .codeSize = size, .pCode = words};
    must(vkCreateShaderModule(device, &info, NULL, &p.module), path);
    return p;
}

typedef struct { uint32_t set, binding, element; const Resource *resource; } Setting;
typedef struct { uint32_t location, offset, stride; VkFormat format; const Resource *buffer; } Input;
enum { MOST = 4096, SETS = 32, TARGETS = 8, INPUTS = 32 };

typedef struct {
    const char *name;
    const Program *programs[2];
    uint32_t groups[3], vertices, instances;
    VkPrimitiveTopology primitive;
    Setting settings[MOST];
    uint32_t settingCount;
    Input inputs[INPUTS];
    uint32_t inputCount;
    const Resource *targets[TARGETS], *depth, *constants;
} Job;

static const Resource *setting(const Job *j, uint32_t set, uint32_t binding, uint32_t element) {
    for (uint32_t i = 0; i < j->settingCount; i++) {
        const Setting *s = &j->settings[i];
        if (s->set == set && s->binding == binding && s->element == element) return s->resource;
    }
    return NULL;
}

/// The bindings of all stages of a job. A binding without a length gets as many elements as the plan sets.
static uint32_t gather(const Job *j, Need *all) {
    uint32_t count = 0;
    for (int k = 0; k < 2; k++) for (uint32_t i = 0; j->programs[k] && i < j->programs[k]->count; i++) {
        Need n = j->programs[k]->needs[i];
        for (uint32_t s = 0; !j->programs[k]->needs[i].count && s < j->settingCount; s++)
            if (j->settings[s].set == n.set && j->settings[s].binding == n.binding && j->settings[s].element >= n.count) n.count = j->settings[s].element + 1;
        uint32_t at = 0;
        while (at < count && (all[at].set != n.set || all[at].binding != n.binding)) at++;
        if (at < count && all[at].type != n.type) {
            // Only the arrays from which shaders take descriptors by a number share a binding.
            bool isOpen = !j->programs[k]->needs[i].count;
            fail(isOpen ? LACKING : BROKEN, "%s: binding %u of set %u has descriptors of two types", j->name, n.binding, n.set);
        }
        if (at == MOST || n.set >= SETS) fail(WRONG, "%s: too many bindings", j->name);
        if (at == count) all[count++] = n;
        else if (n.count > all[at].count) all[at].count = n.count;
    }
    return count;
}

static VkPipelineLayout bindAll(const Job *j, VkCommandBuffer c, VkPipelineBindPoint point) {
    Need *all = room(MOST, sizeof *all);
    uint32_t count = gather(j, all), sets = 0;
    VkShaderStageFlags stages = point == VK_PIPELINE_BIND_POINT_COMPUTE ? VK_SHADER_STAGE_COMPUTE_BIT : VK_SHADER_STAGE_VERTEX_BIT | VK_SHADER_STAGE_FRAGMENT_BIT;
    for (uint32_t i = 0; i < count; i++) if (all[i].set >= sets) sets = all[i].set + 1;
    if (sets > properties.properties.limits.maxBoundDescriptorSets) fail(LACKING, "%s: the device has only %u sets of descriptors", j->name, properties.properties.limits.maxBoundDescriptorSets);
    VkDescriptorSetLayout layouts[SETS];
    for (uint32_t s = 0; s < sets; s++) {
        VkDescriptorSetLayoutBinding *bindings = room(count, sizeof *bindings);
        uint32_t n = 0;
        for (uint32_t i = 0; i < count; i++) if (all[i].set == s) bindings[n++] = (VkDescriptorSetLayoutBinding){all[i].binding, all[i].type, all[i].count, stages, NULL};
        VkDescriptorSetLayoutCreateInfo info = {VK_STRUCTURE_TYPE_DESCRIPTOR_SET_LAYOUT_CREATE_INFO, .bindingCount = n, .pBindings = bindings};
        must(vkCreateDescriptorSetLayout(device, &info, NULL, &layouts[s]), j->name);
    }
    VkPushConstantRange range = {stages, 0, j->constants ? (uint32_t)(j->constants->size + 3) / 4 * 4 : 0};
    bool wantsConstants = j->programs[0]->hasConstants || (j->programs[1] && j->programs[1]->hasConstants);
    if (wantsConstants && !range.size) fail(BROKEN, "%s: nobody gives the push constants", j->name);
    if (range.size > properties.properties.limits.maxPushConstantsSize) fail(LACKING, "%s: the device has only %u bytes of push constants", j->name, properties.properties.limits.maxPushConstantsSize);
    VkPipelineLayoutCreateInfo info = {VK_STRUCTURE_TYPE_PIPELINE_LAYOUT_CREATE_INFO, .setLayoutCount = sets, .pSetLayouts = layouts,
        .pushConstantRangeCount = range.size ? 1 : 0, .pPushConstantRanges = &range};
    VkPipelineLayout layout;
    must(vkCreatePipelineLayout(device, &info, NULL, &layout), j->name);
    if (range.size) {
        uint8_t *bytes = room(range.size, 1);
        memcpy(bytes, j->constants->mapped, j->constants->size);
        vkCmdPushConstants(c, layout, stages, 0, range.size, bytes);
    }
    if (!sets) return layout;
    VkDescriptorPoolSize *sizes = room(count, sizeof *sizes);
    uint32_t used = 0;
    for (uint32_t i = 0; i < count; i++) if (all[i].count) sizes[used++] = (VkDescriptorPoolSize){all[i].type, all[i].count};
    VkDescriptorPoolCreateInfo from = {VK_STRUCTURE_TYPE_DESCRIPTOR_POOL_CREATE_INFO, .maxSets = sets, .poolSizeCount = used, .pPoolSizes = sizes};
    VkDescriptorPool pool;
    must(vkCreateDescriptorPool(device, &from, NULL, &pool), j->name);
    VkDescriptorSetAllocateInfo want = {VK_STRUCTURE_TYPE_DESCRIPTOR_SET_ALLOCATE_INFO, .descriptorPool = pool, .descriptorSetCount = sets, .pSetLayouts = layouts};
    VkDescriptorSet given[SETS];
    must(vkAllocateDescriptorSets(device, &want, given), j->name);
    for (uint32_t i = 0; i < count; i++) for (uint32_t e = 0; e < all[i].count; e++) {
        const Resource *r = setting(j, all[i].set, all[i].binding, e);
        if (!r) fail(BROKEN, "%s: nothing is set for element %u of binding %u in set %u", j->name, e, all[i].binding, all[i].set);
        VkDescriptorBufferInfo buffer = {r->buffer, 0, VK_WHOLE_SIZE};
        VkDescriptorImageInfo image = {r->sampler, r->view, VK_IMAGE_LAYOUT_GENERAL};
        VkWriteDescriptorSet write = {VK_STRUCTURE_TYPE_WRITE_DESCRIPTOR_SET, .dstSet = given[all[i].set], .dstBinding = all[i].binding, .dstArrayElement = e, .descriptorCount = 1,
            .descriptorType = all[i].type, .pImageInfo = &image, .pBufferInfo = &buffer, .pTexelBufferView = &r->texels};
        bool isRight = false;
        switch (all[i].type) {
        case VK_DESCRIPTOR_TYPE_UNIFORM_BUFFER: case VK_DESCRIPTOR_TYPE_STORAGE_BUFFER: isRight = r->buffer; break;
        case VK_DESCRIPTOR_TYPE_UNIFORM_TEXEL_BUFFER: case VK_DESCRIPTOR_TYPE_STORAGE_TEXEL_BUFFER: isRight = r->texels; break;
        case VK_DESCRIPTOR_TYPE_SAMPLED_IMAGE: case VK_DESCRIPTOR_TYPE_STORAGE_IMAGE: isRight = r->view; break;
        case VK_DESCRIPTOR_TYPE_SAMPLER: isRight = r->sampler; break;
        case VK_DESCRIPTOR_TYPE_COMBINED_IMAGE_SAMPLER: isRight = r->view && r->sampler; break;
        default: fail(LACKING, "%s: no plan can set descriptors of type %d", j->name, all[i].type);
        }
        if (!isRight) fail(BROKEN, "%s: %s cannot be element %u of binding %u in set %u", j->name, r->name, e, all[i].binding, all[i].set);
        vkUpdateDescriptorSets(device, 1, &write, 0, NULL);
    }
    vkCmdBindDescriptorSets(c, point, layout, 0, sets, given, 0, NULL);
    return layout;
}

static VkPipelineShaderStageCreateInfo stageOf(const Program *p, VkShaderStageFlagBits stage) {
    return (VkPipelineShaderStageCreateInfo){VK_STRUCTURE_TYPE_PIPELINE_SHADER_STAGE_CREATE_INFO, .stage = stage, .module = p->module, .pName = p->entry};
}

static void dispatch(const Job *j) {
    VkCommandBuffer c = begin();
    VkPipelineLayout layout = bindAll(j, c, VK_PIPELINE_BIND_POINT_COMPUTE);
    VkComputePipelineCreateInfo info = {VK_STRUCTURE_TYPE_COMPUTE_PIPELINE_CREATE_INFO, .stage = stageOf(j->programs[0], VK_SHADER_STAGE_COMPUTE_BIT), .layout = layout};
    VkPipeline pipeline;
    must(vkCreateComputePipelines(device, VK_NULL_HANDLE, 1, &info, NULL, &pipeline), j->name);
    vkCmdBindPipeline(c, VK_PIPELINE_BIND_POINT_COMPUTE, pipeline);
    vkCmdDispatch(c, j->groups[0], j->groups[1], j->groups[2]);
    finish(c, j->name);
}

static void draw(const Job *j) {
    VkCommandBuffer c = begin();
    VkPipelineLayout layout = bindAll(j, c, VK_PIPELINE_BIND_POINT_GRAPHICS);
    VkPipelineShaderStageCreateInfo stages[2] = {stageOf(j->programs[0], VK_SHADER_STAGE_VERTEX_BIT)};
    if (j->programs[1]) stages[1] = stageOf(j->programs[1], VK_SHADER_STAGE_FRAGMENT_BIT);
    VkVertexInputBindingDescription bindings[INPUTS];
    VkVertexInputAttributeDescription attributes[INPUTS];
    for (uint32_t i = 0; i < j->inputCount; i++) {
        bindings[i] = (VkVertexInputBindingDescription){i, j->inputs[i].stride, VK_VERTEX_INPUT_RATE_VERTEX};
        attributes[i] = (VkVertexInputAttributeDescription){j->inputs[i].location, i, j->inputs[i].format, j->inputs[i].offset};
    }
    VkPipelineVertexInputStateCreateInfo input = {VK_STRUCTURE_TYPE_PIPELINE_VERTEX_INPUT_STATE_CREATE_INFO, .vertexBindingDescriptionCount = j->inputCount, .pVertexBindingDescriptions = bindings,
        .vertexAttributeDescriptionCount = j->inputCount, .pVertexAttributeDescriptions = attributes};
    VkPipelineInputAssemblyStateCreateInfo assembly = {VK_STRUCTURE_TYPE_PIPELINE_INPUT_ASSEMBLY_STATE_CREATE_INFO, .topology = j->primitive};
    const Resource *some = j->depth;
    VkFormat formats[TARGETS];
    VkRenderingAttachmentInfo colours[TARGETS];
    VkPipelineColorBlendAttachmentState blend[TARGETS];
    uint32_t count = 0;
    for (uint32_t i = 0; i < TARGETS; i++) {
        const Resource *t = j->targets[i];
        formats[i] = t ? t->format->format : VK_FORMAT_UNDEFINED;
        colours[i] = (VkRenderingAttachmentInfo){VK_STRUCTURE_TYPE_RENDERING_ATTACHMENT_INFO, .imageView = t ? t->view : VK_NULL_HANDLE, .imageLayout = VK_IMAGE_LAYOUT_GENERAL,
            .loadOp = VK_ATTACHMENT_LOAD_OP_CLEAR, .storeOp = VK_ATTACHMENT_STORE_OP_STORE};
        blend[i] = (VkPipelineColorBlendAttachmentState){.colorWriteMask = 15};
        if (t) { count = i + 1; some = t; }
    }
    VkExtent2D size = some ? (VkExtent2D){some->width, some->height} : (VkExtent2D){1, 1};
    // The other languages have a y axis that points up, so the picture is turned over here and not in the shaders.
    VkViewport view = {0, (float)size.height, (float)size.width, -(float)size.height, 0, 1};
    VkRect2D whole = {{0, 0}, size};
    VkPipelineViewportStateCreateInfo viewport = {VK_STRUCTURE_TYPE_PIPELINE_VIEWPORT_STATE_CREATE_INFO, .viewportCount = 1, .pViewports = &view, .scissorCount = 1, .pScissors = &whole};
    VkPipelineRasterizationStateCreateInfo raster = {VK_STRUCTURE_TYPE_PIPELINE_RASTERIZATION_STATE_CREATE_INFO, .rasterizerDiscardEnable = !j->programs[1], .cullMode = VK_CULL_MODE_NONE,
        .frontFace = VK_FRONT_FACE_CLOCKWISE, .lineWidth = 1};
    VkPipelineMultisampleStateCreateInfo samples = {VK_STRUCTURE_TYPE_PIPELINE_MULTISAMPLE_STATE_CREATE_INFO, .rasterizationSamples = VK_SAMPLE_COUNT_1_BIT};
    VkPipelineDepthStencilStateCreateInfo depth = {VK_STRUCTURE_TYPE_PIPELINE_DEPTH_STENCIL_STATE_CREATE_INFO, .depthTestEnable = VK_TRUE, .depthWriteEnable = VK_TRUE, .depthCompareOp = VK_COMPARE_OP_ALWAYS};
    VkPipelineColorBlendStateCreateInfo colour = {VK_STRUCTURE_TYPE_PIPELINE_COLOR_BLEND_STATE_CREATE_INFO, .attachmentCount = count, .pAttachments = blend};
    VkPipelineRenderingCreateInfo rendering = {VK_STRUCTURE_TYPE_PIPELINE_RENDERING_CREATE_INFO, .colorAttachmentCount = count, .pColorAttachmentFormats = formats,
        .depthAttachmentFormat = j->depth ? j->depth->format->format : VK_FORMAT_UNDEFINED};
    VkGraphicsPipelineCreateInfo info = {VK_STRUCTURE_TYPE_GRAPHICS_PIPELINE_CREATE_INFO, .pNext = &rendering, .stageCount = j->programs[1] ? 2 : 1, .pStages = stages, .pVertexInputState = &input,
        .pInputAssemblyState = &assembly, .pViewportState = &viewport, .pRasterizationState = &raster, .pMultisampleState = &samples, .pDepthStencilState = &depth, .pColorBlendState = &colour, .layout = layout};
    VkPipeline pipeline;
    must(vkCreateGraphicsPipelines(device, VK_NULL_HANDLE, 1, &info, NULL, &pipeline), j->name);
    VkRenderingAttachmentInfo deep = {VK_STRUCTURE_TYPE_RENDERING_ATTACHMENT_INFO, .imageView = j->depth ? j->depth->view : VK_NULL_HANDLE, .imageLayout = VK_IMAGE_LAYOUT_GENERAL,
        .loadOp = VK_ATTACHMENT_LOAD_OP_CLEAR, .storeOp = VK_ATTACHMENT_STORE_OP_STORE, .clearValue = {.depthStencil = {1, 0}}};
    VkRenderingInfo pass = {VK_STRUCTURE_TYPE_RENDERING_INFO, .renderArea = whole, .layerCount = 1, .colorAttachmentCount = count, .pColorAttachments = colours, .pDepthAttachment = j->depth ? &deep : NULL};
    vkCmdBeginRendering(c, &pass);
    vkCmdBindPipeline(c, VK_PIPELINE_BIND_POINT_GRAPHICS, pipeline);
    for (uint32_t i = 0; i < j->inputCount; i++) {
        VkDeviceSize start = 0;
        vkCmdBindVertexBuffers(c, i, 1, &j->inputs[i].buffer->buffer, &start);
    }
    vkCmdDraw(c, j->vertices, j->instances, 0, 0);
    vkCmdEndRendering(c);
    finish(c, j->name);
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

int main(int argc, char **argv) {
    if (argc < 2 || argc > 3) fail(WRONG, "usage: vulkan-run <plan or --name> [<library>]");
    const char *library = argc > 2 ? argv[2] : NULL;
    // MoltenVK also tells what is no mistake, unless somebody asks for less.
    setenv("MVK_CONFIG_LOG_LEVEL", "1", 0);
    // It also lets Metal's compiler change calculations as if there were no NaN, although no shader has allowed that.
    setenv("MVK_CONFIG_FAST_MATH_ENABLED", "0", 0);
    if (!strcmp(argv[1], "--name")) {
        start(library);
        printf("%s %s on %s\n", limits12.driverName, limits12.driverInfo, properties.properties.deviceName);
        return 0;
    }
    size_t size;
    char *plan = (char *)readFile(argv[1], &size);
    start(library);
    Names resources = {0}, programs = {0}, jobs = {0};
    static const struct { const char *kind; int words; } COMMANDS[] = {
        {"buffer", 3}, {"texture", 11}, {"texels", 5}, {"view", 4}, {"sampler", 2}, {"address", 4}, {"program", 3}, {"compute", 6}, {"draw", 7}, {"attribute", 7},
        {"target", 4}, {"set", 6}, {"push", 3}, {"run", 2}, {"show", 2},
    };
    static const char *STAGE_OF[] = {"vertex", "", "", "", "fragment", "compute"};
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
        if (!strcmp(kind, "buffer")) {
            r = newBuffer(number(w[2]));
            if (count > 3) fill(r.mapped, r.size, w[3]);
            made = &r;
        } else if (!strcmp(kind, "texture")) { r = newTexture(w); made = &r; }
        else if (!strcmp(kind, "view")) { r = newView(find(&resources, "resource", w[2]), formatOf(w[3])); made = &r; }
        else if (!strcmp(kind, "sampler")) { r = newSampler(w, count); made = &r; }
        else if (!strcmp(kind, "texels")) {
            Resource *t = find(&resources, "resource", w[1]);
            if (!t->image) fail(WRONG, "%s is not a texture", w[1]);
            putTexels(t, (uint32_t)number(w[2]), (uint32_t)number(w[3]), w[4]);
        } else if (!strcmp(kind, "address")) {
            Resource *b = find(&resources, "resource", w[1]), *to = find(&resources, "resource", w[3]);
            size_t at = number(w[2]), distance = count > 4 ? number(w[4]) : 0;
            if (!b->buffer || at + 8 > b->size || !to->buffer) fail(WRONG, "'%s' has no place for the address of '%s'", w[1], w[3]);
            if (distance >= to->size) fail(WRONG, "'%s' has no byte %s", w[3], w[4]);
            if (!f12.bufferDeviceAddress) fail(LACKING, "the device has no addresses of buffers");
            VkBufferDeviceAddressInfo info = {VK_STRUCTURE_TYPE_BUFFER_DEVICE_ADDRESS_INFO, .buffer = to->buffer};
            uint64_t address = vkGetBufferDeviceAddress(device, &info) + distance;
            memcpy(b->mapped + at, &address, 8);
        } else if (!strcmp(kind, "program")) {
            Program p = newProgram(w[1], w[2]);
            keep(&programs, w[1], &p, sizeof p);
        } else if (!strcmp(kind, "compute") || !strcmp(kind, "draw")) {
            static const char *PRIMITIVES[] = {"point", "line", "linestrip", "triangle", "trianglestrip"};
            bool isDraw = !strcmp(kind, "draw");
            Job *j = room(1, sizeof *j);
            j->name = w[1];
            j->programs[0] = find(&programs, "program", w[2]);
            if (isDraw) {
                if (strcmp(w[3], "-")) j->programs[1] = find(&programs, "program", w[3]);
                j->vertices = (uint32_t)number(w[4]);
                j->instances = (uint32_t)number(w[5]);
                int primitive = position(w[6], PRIMITIVES, 5);
                if (primitive < 0) fail(WRONG, "no primitive '%s'", w[6]);
                j->primitive = (VkPrimitiveTopology)primitive;
            } else for (int i = 0; i < 3; i++) j->groups[i] = (uint32_t)number(w[3 + i]);
            uint32_t wanted[2] = {isDraw ? ModelVertex : ModelGLCompute, ModelFragment};
            for (int i = 0; i < 2; i++) if (j->programs[i] && j->programs[i]->stage != wanted[i]) fail(WRONG, "%s: '%s' is no %s shader", w[1], j->programs[i]->name, STAGE_OF[wanted[i]]);
            keep(&jobs, w[1], &j, sizeof j);
        } else if (!strcmp(kind, "attribute")) {
            static const struct { const char *name; VkFormat format; } KNOWN[] = {
                {"float", VK_FORMAT_R32_SFLOAT}, {"float2", VK_FORMAT_R32G32_SFLOAT}, {"float3", VK_FORMAT_R32G32B32_SFLOAT}, {"float4", VK_FORMAT_R32G32B32A32_SFLOAT},
                {"int", VK_FORMAT_R32_SINT}, {"int2", VK_FORMAT_R32G32_SINT}, {"int3", VK_FORMAT_R32G32B32_SINT}, {"int4", VK_FORMAT_R32G32B32A32_SINT},
                {"uint", VK_FORMAT_R32_UINT}, {"uint2", VK_FORMAT_R32G32_UINT}, {"uint3", VK_FORMAT_R32G32B32_UINT}, {"uint4", VK_FORMAT_R32G32B32A32_UINT}};
            Job *j = *(Job **)find(&jobs, "job", w[1]);
            Input i = {.location = (uint32_t)number(w[2]), .offset = (uint32_t)number(w[5]), .stride = (uint32_t)number(w[6]), .buffer = find(&resources, "resource", w[4])};
            for (int k = 0; k < 12; k++) if (!strcmp(KNOWN[k].name, w[3])) i.format = KNOWN[k].format;
            if (!i.format) fail(WRONG, "no vertex format '%s'", w[3]);
            if (j->inputCount == INPUTS) fail(WRONG, "%s: too many attributes", w[1]);
            j->inputs[j->inputCount++] = i;
        } else if (!strcmp(kind, "target")) {
            Job *j = *(Job **)find(&jobs, "job", w[1]);
            Resource *t = find(&resources, "resource", w[3]);
            if (!t->view) fail(WRONG, "%s is not a texture", w[3]);
            if (!strcmp(w[2], "depth")) j->depth = t;
            else if (number(w[2]) >= TARGETS) fail(WRONG, "no target %s", w[2]);
            else j->targets[number(w[2])] = t;
        } else if (!strcmp(kind, "set")) {
            Job *j = *(Job **)find(&jobs, "job", w[1]);
            if (j->settingCount == MOST) fail(WRONG, "%s: too many bindings", w[1]);
            Setting s = {(uint32_t)number(w[2]), (uint32_t)number(w[3]), (uint32_t)number(w[4]), find(&resources, "resource", w[5])};
            // A texture with its own sampler is one descriptor, and two lines set its parts.
            Resource *known_ = (Resource *)setting(j, s.set, s.binding, s.element);
            if (known_ && known_->view && !known_->sampler && s.resource->sampler) {
                Resource both = *known_;
                both.sampler = s.resource->sampler;
                s.resource = keep(&resources, "both", &both, sizeof both);
                for (uint32_t i = 0; i < j->settingCount; i++) if (j->settings[i].resource == known_ && j->settings[i].set == s.set && j->settings[i].binding == s.binding && j->settings[i].element == s.element) j->settings[i] = s;
            } else j->settings[j->settingCount++] = s;
        } else if (!strcmp(kind, "push")) {
            Job *j = *(Job **)find(&jobs, "job", w[1]);
            j->constants = find(&resources, "resource", w[2]);
            if (!j->constants->buffer) fail(WRONG, "%s is not a buffer", w[2]);
        } else if (!strcmp(kind, "run")) {
            const Job *j = *(Job **)find(&jobs, "job", w[1]);
            if (j->programs[0]->stage == ModelGLCompute) dispatch(j); else draw(j);
        } else {
            Resource *b = find(&resources, "resource", w[1]);
            if (!b->buffer) fail(WRONG, "%s is not a buffer", w[1]);
            printf("%s ", w[1]);
            for (size_t i = 0; i < b->size; i++) printf("%02x", b->mapped[i]);
            printf("\n");
        }
        if (made) { made->name = w[1]; keep(&resources, w[1], made, sizeof *made); }
    }
    fflush(stdout);
    // The operating system takes everything back. Some drivers are slow or fail when they end on their own.
    _Exit(0);
}
