/*
 * A Vulkan layer that logs every shader module and pipeline the process creates, one line each on
 * stderr: the SPIR-V's hash and size, and for each pipeline the hashes of the modules it was built
 * from, the wall time and the calling thread's CPU time inside the driver, and whether a pipeline
 * cache was passed. The thread's name is on every line, so a run's race-build thread is separable.
 * What the layer sees is what the driver gets: after wgpu's naga has resolved the override
 * constants, so two pipelines built from different constants are two modules here.
 *
 *     gcc -shared -fPIC -O1 -o libvk_census.so vk_census.c -lpthread
 *     VK_ADD_LAYER_PATH=<this directory> VK_INSTANCE_LAYERS=VK_LAYER_OAG_census \
 *         DISABLE_MANGOHUD=1 DISABLE_VKBASALT=1 oag-game ...
 *
 * `census.py steps` reads the output; `run.sh` wraps a headless `--drive` run.
 * Single device and single instance only.
 */
#define _GNU_SOURCE
#include <vulkan/vulkan.h>
#include <vulkan/vk_layer.h>
#include <pthread.h>
#include <stdint.h>
#include <stdio.h>
#include <string.h>
#include <time.h>
#include <unistd.h>
#include <sys/prctl.h>

static PFN_vkGetInstanceProcAddr next_gipa;
static PFN_vkGetDeviceProcAddr next_gdpa;
static VkInstance g_instance;
static PFN_vkCreateShaderModule next_csm;
static PFN_vkCreateGraphicsPipelines next_cgp;
static PFN_vkCreateComputePipelines next_ccp;
static PFN_vkDestroyShaderModule next_dsm;
static pthread_mutex_t lock = PTHREAD_MUTEX_INITIALIZER;

#define MAXM 8192
static struct { uint64_t handle, hash; } mods[MAXM];
static int nmods;

static int64_t cpu_us(void) {
    struct timespec ts;
    clock_gettime(CLOCK_THREAD_CPUTIME_ID, &ts);
    return (int64_t)ts.tv_sec * 1000000 + ts.tv_nsec / 1000;
}

static int64_t now_us(void) {
    struct timespec ts;
    clock_gettime(CLOCK_MONOTONIC, &ts);
    return (int64_t)ts.tv_sec * 1000000 + ts.tv_nsec / 1000;
}

static void emit(const char *fmt, ...) __attribute__((format(printf, 1, 2)));
#include <stdarg.h>
static void emit(const char *fmt, ...) {
    char buf[1024];
    char name[32] = "?";
    prctl(PR_GET_NAME, name);
    int n = snprintf(buf, sizeof buf, "VKC %lld %s ", (long long)now_us(), name);
    va_list ap;
    va_start(ap, fmt);
    n += vsnprintf(buf + n, sizeof buf - n, fmt, ap);
    va_end(ap);
    if (n > (int)sizeof buf - 2) n = sizeof buf - 2;
    buf[n++] = '\n';
    (void)!write(2, buf, n);
}

static uint64_t fnv(const void *p, size_t len) {
    const uint8_t *b = p;
    uint64_t h = 1469598103934665603ull;
    for (size_t i = 0; i < len; i++) { h ^= b[i]; h *= 1099511628211ull; }
    return h;
}

static uint64_t hash_of(uint64_t handle) {
    uint64_t h = 0;
    pthread_mutex_lock(&lock);
    for (int i = 0; i < nmods; i++) if (mods[i].handle == handle) { h = mods[i].hash; break; }
    pthread_mutex_unlock(&lock);
    return h;
}

static VKAPI_ATTR VkResult VKAPI_CALL c_CreateShaderModule(VkDevice d, const VkShaderModuleCreateInfo *ci,
        const VkAllocationCallbacks *a, VkShaderModule *out) {
    int64_t t0 = now_us();
    VkResult r = next_csm(d, ci, a, out);
    int64_t t1 = now_us();
    uint64_t h = fnv(ci->pCode, ci->codeSize);
    if (r == VK_SUCCESS) {
        pthread_mutex_lock(&lock);
        int slot = -1;
        for (int i = 0; i < nmods; i++) if (mods[i].handle == 0) { slot = i; break; }
        if (slot < 0 && nmods < MAXM) slot = nmods++;
        if (slot >= 0) { mods[slot].handle = (uint64_t)*out; mods[slot].hash = h; }
        pthread_mutex_unlock(&lock);
    }
    emit("mod hash=%016llx bytes=%zu us=%lld", (unsigned long long)h, (size_t)ci->codeSize, (long long)(t1 - t0));
    return r;
}

static VKAPI_ATTR void VKAPI_CALL c_DestroyShaderModule(VkDevice d, VkShaderModule m, const VkAllocationCallbacks *a) {
    pthread_mutex_lock(&lock);
    for (int i = 0; i < nmods; i++) if (mods[i].handle == (uint64_t)m) { mods[i].handle = 0; break; }
    pthread_mutex_unlock(&lock);
    next_dsm(d, m, a);
}

static void log_pipes(const char *kind, uint32_t count, const VkGraphicsPipelineCreateInfo *g,
        const VkComputePipelineCreateInfo *c, VkPipelineCache cache, int64_t us, int64_t cpu) {
    for (uint32_t i = 0; i < count; i++) {
        char mb[256] = "";
        int off = 0, spec = 0;
        uint32_t ns = g ? g[i].stageCount : 1;
        for (uint32_t s = 0; s < ns; s++) {
            const VkPipelineShaderStageCreateInfo *st = g ? &g[i].pStages[s] : &c[i].stage;
            if (st->pSpecializationInfo && st->pSpecializationInfo->mapEntryCount) spec += st->pSpecializationInfo->mapEntryCount;
            off += snprintf(mb + off, sizeof mb - off, "%s%016llx", s ? "," : "", (unsigned long long)hash_of((uint64_t)st->module));
        }
        emit("pipe kind=%s mods=%s spec=%d cache=%d us=%lld cpu=%lld batch=%u", kind, mb, spec, cache != VK_NULL_HANDLE, (long long)us, (long long)cpu, count);
    }
}

static VKAPI_ATTR VkResult VKAPI_CALL c_CreateGraphicsPipelines(VkDevice d, VkPipelineCache cache, uint32_t n,
        const VkGraphicsPipelineCreateInfo *ci, const VkAllocationCallbacks *a, VkPipeline *out) {
    int64_t t0 = now_us(), c0 = cpu_us();
    VkResult r = next_cgp(d, cache, n, ci, a, out);
    log_pipes("gfx", n, ci, NULL, cache, now_us() - t0, cpu_us() - c0);
    return r;
}

static VKAPI_ATTR VkResult VKAPI_CALL c_CreateComputePipelines(VkDevice d, VkPipelineCache cache, uint32_t n,
        const VkComputePipelineCreateInfo *ci, const VkAllocationCallbacks *a, VkPipeline *out) {
    int64_t t0 = now_us(), c0 = cpu_us();
    VkResult r = next_ccp(d, cache, n, ci, a, out);
    log_pipes("comp", n, NULL, ci, cache, now_us() - t0, cpu_us() - c0);
    return r;
}

static VKAPI_ATTR VkResult VKAPI_CALL c_CreateInstance(const VkInstanceCreateInfo *ci, const VkAllocationCallbacks *a, VkInstance *out) {
    VkLayerInstanceCreateInfo *li = (VkLayerInstanceCreateInfo *)ci->pNext;
    while (li && !(li->sType == VK_STRUCTURE_TYPE_LOADER_INSTANCE_CREATE_INFO && li->function == VK_LAYER_LINK_INFO))
        li = (VkLayerInstanceCreateInfo *)li->pNext;
    if (!li) return VK_ERROR_INITIALIZATION_FAILED;
    PFN_vkGetInstanceProcAddr gipa = li->u.pLayerInfo->pfnNextGetInstanceProcAddr;
    li->u.pLayerInfo = li->u.pLayerInfo->pNext;
    PFN_vkCreateInstance create = (PFN_vkCreateInstance)gipa(NULL, "vkCreateInstance");
    VkResult r = create(ci, a, out);
    if (r == VK_SUCCESS) { next_gipa = gipa; g_instance = *out; }
    return r;
}

static VKAPI_ATTR PFN_vkVoidFunction VKAPI_CALL c_GetDeviceProcAddr(VkDevice d, const char *name);

static VKAPI_ATTR VkResult VKAPI_CALL c_CreateDevice(VkPhysicalDevice pd, const VkDeviceCreateInfo *ci, const VkAllocationCallbacks *a, VkDevice *out) {
    VkLayerDeviceCreateInfo *li = (VkLayerDeviceCreateInfo *)ci->pNext;
    while (li && !(li->sType == VK_STRUCTURE_TYPE_LOADER_DEVICE_CREATE_INFO && li->function == VK_LAYER_LINK_INFO))
        li = (VkLayerDeviceCreateInfo *)li->pNext;
    if (!li) return VK_ERROR_INITIALIZATION_FAILED;
    PFN_vkGetInstanceProcAddr gipa = li->u.pLayerInfo->pfnNextGetInstanceProcAddr;
    PFN_vkGetDeviceProcAddr gdpa = li->u.pLayerInfo->pfnNextGetDeviceProcAddr;
    li->u.pLayerInfo = li->u.pLayerInfo->pNext;
    PFN_vkCreateDevice create = (PFN_vkCreateDevice)gipa(g_instance, "vkCreateDevice");
    VkResult r = create(pd, ci, a, out);
    if (r == VK_SUCCESS) {
        next_gdpa = gdpa;
        next_csm = (PFN_vkCreateShaderModule)gdpa(*out, "vkCreateShaderModule");
        next_cgp = (PFN_vkCreateGraphicsPipelines)gdpa(*out, "vkCreateGraphicsPipelines");
        next_ccp = (PFN_vkCreateComputePipelines)gdpa(*out, "vkCreateComputePipelines");
        next_dsm = (PFN_vkDestroyShaderModule)gdpa(*out, "vkDestroyShaderModule");
        emit("device created");
    }
    return r;
}

static VKAPI_ATTR PFN_vkVoidFunction VKAPI_CALL c_GetDeviceProcAddr(VkDevice d, const char *name) {
    if (!strcmp(name, "vkGetDeviceProcAddr")) return (PFN_vkVoidFunction)c_GetDeviceProcAddr;
    if (!strcmp(name, "vkCreateShaderModule") && next_csm) return (PFN_vkVoidFunction)c_CreateShaderModule;
    if (!strcmp(name, "vkCreateGraphicsPipelines") && next_cgp) return (PFN_vkVoidFunction)c_CreateGraphicsPipelines;
    if (!strcmp(name, "vkCreateComputePipelines") && next_ccp) return (PFN_vkVoidFunction)c_CreateComputePipelines;
    if (!strcmp(name, "vkDestroyShaderModule") && next_dsm) return (PFN_vkVoidFunction)c_DestroyShaderModule;
    return next_gdpa ? next_gdpa(d, name) : NULL;
}

static VKAPI_ATTR PFN_vkVoidFunction VKAPI_CALL c_GetInstanceProcAddr(VkInstance i, const char *name) {
    if (!strcmp(name, "vkCreateInstance")) return (PFN_vkVoidFunction)c_CreateInstance;
    if (!strcmp(name, "vkCreateDevice")) return (PFN_vkVoidFunction)c_CreateDevice;
    if (!strcmp(name, "vkGetInstanceProcAddr")) return (PFN_vkVoidFunction)c_GetInstanceProcAddr;
    if (!strcmp(name, "vkGetDeviceProcAddr")) return (PFN_vkVoidFunction)c_GetDeviceProcAddr;
    if (!strcmp(name, "vkCreateShaderModule") && next_csm) return (PFN_vkVoidFunction)c_CreateShaderModule;
    if (!strcmp(name, "vkCreateGraphicsPipelines") && next_cgp) return (PFN_vkVoidFunction)c_CreateGraphicsPipelines;
    if (!strcmp(name, "vkCreateComputePipelines") && next_ccp) return (PFN_vkVoidFunction)c_CreateComputePipelines;
    if (!strcmp(name, "vkDestroyShaderModule") && next_dsm) return (PFN_vkVoidFunction)c_DestroyShaderModule;
    return next_gipa ? next_gipa(i, name) : NULL;
}

__attribute__((visibility("default"))) VKAPI_ATTR VkResult VKAPI_CALL
vkNegotiateLoaderLayerInterfaceVersion(VkNegotiateLayerInterface *v) {
    if (v->loaderLayerInterfaceVersion >= 2) {
        v->sType = LAYER_NEGOTIATE_INTERFACE_STRUCT;
        v->pNext = NULL;
        v->pfnGetInstanceProcAddr = c_GetInstanceProcAddr;
        v->pfnGetDeviceProcAddr = c_GetDeviceProcAddr;
        v->pfnGetPhysicalDeviceProcAddr = NULL;
    }
    if (v->loaderLayerInterfaceVersion > 2) v->loaderLayerInterfaceVersion = 2;
    return VK_SUCCESS;
}
