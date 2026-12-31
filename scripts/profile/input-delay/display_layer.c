/* A Vulkan layer that stands in for a display: every swapchain is the layer's
 * own images, shown one per refresh, first in first out, once the graphics card
 * has finished them. For measuring frame order and pacing where the display
 * server has no refresh of its own (Xvfb).
 *
 *   FAKE_DISPLAY_HZ          refreshes a second (60)
 *   FAKE_DISPLAY_MIN_IMAGES  the fewest images a swapchain gets (2)
 *   FAKE_DISPLAY_GPU_MS      work added to the graphics card with every frame (0),
 *                            ahead of the submission that draws into the picture
 *   FAKE_DISPLAY_GPU_FROM    seconds from the first swapchain until that work starts (0)
 *   FAKE_DISPLAY_LOG         where the lines go (stderr):
 *                            acquire <from> <to> | present <t> <n> | flip <t> <n> |
 *                            swapchain <t> <what>
 *                            times are CLOCK_MONOTONIC nanoseconds
 */
#include <pthread.h>
#include <stdint.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <time.h>
#include <vulkan/vk_layer.h>
#include <vulkan/vulkan.h>

#define MAX_IMAGES 8
#define EXPORT __attribute__((visibility("default")))

static PFN_vkGetInstanceProcAddr next_gipa;
static PFN_vkGetDeviceProcAddr next_gdpa;
static VkInstance instance;
static VkPhysicalDevice physical;
static VkDevice device;
static VkQueue queue;
static PFN_vkGetDeviceQueue next_get_queue;
static PFN_vkGetDeviceQueue2 next_get_queue2;
static PFN_vkQueueSubmit submit;
static PFN_vkGetFenceStatus fence_status;
static PFN_vkResetFences reset_fences;
static PFN_vkWaitForFences wait_fences;

enum state { FREE, HELD, QUEUED, SHOWN };
struct chain {
    uint32_t n;
    VkImage image[MAX_IMAGES];
    VkDeviceMemory memory[MAX_IMAGES];
    VkFence fence[MAX_IMAGES];
    enum state state[MAX_IMAGES];
    uint64_t serial[MAX_IMAGES];
    int stop;
    pthread_t thread;
};
static pthread_mutex_t lock = PTHREAD_MUTEX_INITIALIZER;
static pthread_cond_t freed;
static uint64_t next_serial = 1;
static FILE *out;

static VkCommandBuffer load;
static uint64_t load_from;
static uint32_t queue_family;

/* The semaphores a present has waited on: the submission that signals one is
 * the frame's own, and the added work goes ahead of it, once a frame. */
#define MAX_KNOWN 64
static VkSemaphore known[MAX_KNOWN];
static uint32_t known_count;
static int loaded;

static int is_known(VkSemaphore s) {
    for (uint32_t i = 0; i < known_count; i++)
        if (known[i] == s)
            return 1;
    return 0;
}

static uint64_t now(void) {
    struct timespec t;
    clock_gettime(CLOCK_MONOTONIC, &t);
    return (uint64_t)t.tv_sec * 1000000000ull + (uint64_t)t.tv_nsec;
}

static double number(const char *name, double other) {
    const char *v = getenv(name);
    return v && *v ? atof(v) : other;
}

#define NEXT(name) ((PFN_##name)next_gdpa(device, #name))

/* A command buffer that keeps the graphics card busy for about `ms`. */
static void make_load(double ms, uint32_t type) {
    VkBufferCreateInfo bi = {.sType = VK_STRUCTURE_TYPE_BUFFER_CREATE_INFO,
                             .size = 64u << 20,
                             .usage = VK_BUFFER_USAGE_TRANSFER_DST_BIT};
    VkBuffer b;
    NEXT(vkCreateBuffer)(device, &bi, NULL, &b);
    VkMemoryRequirements need;
    NEXT(vkGetBufferMemoryRequirements)(device, b, &need);
    VkMemoryAllocateInfo ai = {.sType = VK_STRUCTURE_TYPE_MEMORY_ALLOCATE_INFO,
                               .allocationSize = need.size,
                               .memoryTypeIndex = type};
    VkDeviceMemory m;
    NEXT(vkAllocateMemory)(device, &ai, NULL, &m);
    NEXT(vkBindBufferMemory)(device, b, m, 0);
    VkCommandPoolCreateInfo pi = {.sType = VK_STRUCTURE_TYPE_COMMAND_POOL_CREATE_INFO,
                                  .flags = VK_COMMAND_POOL_CREATE_RESET_COMMAND_BUFFER_BIT,
                                  .queueFamilyIndex = queue_family};
    VkCommandPool pool;
    NEXT(vkCreateCommandPool)(device, &pi, NULL, &pool);
    VkCommandBufferAllocateInfo ci = {.sType = VK_STRUCTURE_TYPE_COMMAND_BUFFER_ALLOCATE_INFO,
                                      .commandPool = pool,
                                      .commandBufferCount = 1};
    VkCommandBuffer cb;
    NEXT(vkAllocateCommandBuffers)(device, &ci, &cb);
    *(void **)cb = *(void **)device;
    VkFenceCreateInfo fc = {.sType = VK_STRUCTURE_TYPE_FENCE_CREATE_INFO};
    VkFence f;
    NEXT(vkCreateFence)(device, &fc, NULL, &f);
    int passes = 20;
    for (int round = 0; round < 5; round++) {
        VkCommandBufferBeginInfo be = {.sType = VK_STRUCTURE_TYPE_COMMAND_BUFFER_BEGIN_INFO,
                                       .flags = VK_COMMAND_BUFFER_USAGE_SIMULTANEOUS_USE_BIT};
        NEXT(vkBeginCommandBuffer)(cb, &be);
        for (int i = 0; i < passes; i++) {
            NEXT(vkCmdFillBuffer)(cb, b, 0, VK_WHOLE_SIZE, (uint32_t)i);
            VkMemoryBarrier mb = {.sType = VK_STRUCTURE_TYPE_MEMORY_BARRIER,
                                  .srcAccessMask = VK_ACCESS_TRANSFER_WRITE_BIT,
                                  .dstAccessMask = VK_ACCESS_TRANSFER_WRITE_BIT};
            NEXT(vkCmdPipelineBarrier)(cb, VK_PIPELINE_STAGE_TRANSFER_BIT,
                                       VK_PIPELINE_STAGE_TRANSFER_BIT, 0, 1, &mb, 0, NULL, 0, NULL);
        }
        NEXT(vkEndCommandBuffer)(cb);
        VkSubmitInfo si = {.sType = VK_STRUCTURE_TYPE_SUBMIT_INFO,
                           .commandBufferCount = 1,
                           .pCommandBuffers = &cb};
        NEXT(vkQueueWaitIdle)(queue);
        double took = 1e9;
        for (int k = 0; k < 4; k++) {
            uint64_t from = now();
            submit(queue, 1, &si, f);
            wait_fences(device, 1, &f, VK_TRUE, UINT64_MAX);
            reset_fences(device, 1, &f);
            double t = (double)(now() - from) / 1e6;
            if (t < took)
                took = t;
        }
        fprintf(out, "load %d passes %.2f ms\n", passes, took);
        if (round == 4)
            break;
        passes = (int)((double)passes * ms / took);
        if (passes < 1)
            passes = 1;
        NEXT(vkResetCommandBuffer)(cb, 0);
    }
    load_from = now() + (uint64_t)(number("FAKE_DISPLAY_GPU_FROM", 0) * 1e9);
    load = cb;
}

static void *refresh(void *p) {
    struct chain *c = p;
    double period = 1e9 / number("FAKE_DISPLAY_HZ", 60.0);
    uint64_t start = now();
    for (uint64_t k = 1;; k++) {
        uint64_t due = start + (uint64_t)(period * (double)k);
        struct timespec t = {(time_t)(due / 1000000000ull), (long)(due % 1000000000ull)};
        while (clock_nanosleep(CLOCK_MONOTONIC, TIMER_ABSTIME, &t, NULL)) {
        }
        pthread_mutex_lock(&lock);
        if (c->stop) {
            pthread_mutex_unlock(&lock);
            return NULL;
        }
        int head = -1;
        for (uint32_t i = 0; i < c->n; i++)
            if (c->state[i] == QUEUED && (head < 0 || c->serial[i] < c->serial[head]))
                head = (int)i;
        if (head >= 0 && fence_status(device, c->fence[head]) == VK_SUCCESS) {
            for (uint32_t i = 0; i < c->n; i++)
                if (c->state[i] == SHOWN)
                    c->state[i] = FREE;
            c->state[head] = SHOWN;
            fprintf(out, "flip %llu %llu\n", (unsigned long long)now(),
                    (unsigned long long)c->serial[head]);
            pthread_cond_broadcast(&freed);
        }
        pthread_mutex_unlock(&lock);
    }
}

static VKAPI_ATTR void VKAPI_CALL destroy_chain(VkDevice d, VkSwapchainKHR s,
                                                const VkAllocationCallbacks *a) {
    (void)a;
    struct chain *c = (struct chain *)(uintptr_t)s;
    if (!c)
        return;
    pthread_mutex_lock(&lock);
    c->stop = 1;
    pthread_mutex_unlock(&lock);
    pthread_join(c->thread, NULL);
    NEXT(vkDeviceWaitIdle)(d);
    for (uint32_t i = 0; i < c->n; i++) {
        NEXT(vkDestroyImage)(d, c->image[i], NULL);
        NEXT(vkFreeMemory)(d, c->memory[i], NULL);
        NEXT(vkDestroyFence)(d, c->fence[i], NULL);
    }
    free(c);
}

static VKAPI_ATTR VkResult VKAPI_CALL create_chain(VkDevice d, const VkSwapchainCreateInfoKHR *info,
                                                   const VkAllocationCallbacks *a,
                                                   VkSwapchainKHR *made) {
    (void)a;
    struct chain *c = calloc(1, sizeof *c);
    c->n = info->minImageCount;
    uint32_t least = (uint32_t)number("FAKE_DISPLAY_MIN_IMAGES", 2);
    if (c->n < least)
        c->n = least;
    if (c->n > MAX_IMAGES)
        c->n = MAX_IMAGES;
    VkImageFormatListCreateInfo formats = {0};
    for (const VkBaseInStructure *p = info->pNext; p; p = p->pNext)
        if (p->sType == VK_STRUCTURE_TYPE_IMAGE_FORMAT_LIST_CREATE_INFO)
            formats = *(const VkImageFormatListCreateInfo *)p;
    formats.pNext = NULL;
    PFN_vkGetPhysicalDeviceMemoryProperties props =
        (PFN_vkGetPhysicalDeviceMemoryProperties)next_gipa(instance,
                                                           "vkGetPhysicalDeviceMemoryProperties");
    VkPhysicalDeviceMemoryProperties mem;
    props(physical, &mem);
    for (uint32_t i = 0; i < c->n; i++) {
        VkImageCreateInfo ic = {
            .sType = VK_STRUCTURE_TYPE_IMAGE_CREATE_INFO,
            .pNext = formats.viewFormatCount ? &formats : NULL,
            .flags = (info->flags & VK_SWAPCHAIN_CREATE_MUTABLE_FORMAT_BIT_KHR)
                         ? VK_IMAGE_CREATE_MUTABLE_FORMAT_BIT | VK_IMAGE_CREATE_EXTENDED_USAGE_BIT
                         : 0,
            .imageType = VK_IMAGE_TYPE_2D,
            .format = info->imageFormat,
            .extent = {info->imageExtent.width, info->imageExtent.height, 1},
            .mipLevels = 1,
            .arrayLayers = info->imageArrayLayers,
            .samples = VK_SAMPLE_COUNT_1_BIT,
            .tiling = VK_IMAGE_TILING_OPTIMAL,
            .usage = info->imageUsage,
        };
        VkResult r = NEXT(vkCreateImage)(d, &ic, NULL, &c->image[i]);
        if (r)
            return r;
        VkMemoryRequirements need;
        NEXT(vkGetImageMemoryRequirements)(d, c->image[i], &need);
        VkMemoryAllocateInfo ai = {.sType = VK_STRUCTURE_TYPE_MEMORY_ALLOCATE_INFO,
                                   .allocationSize = need.size};
        for (uint32_t t = 0; t < mem.memoryTypeCount; t++)
            if ((need.memoryTypeBits >> t & 1) &&
                (mem.memoryTypes[t].propertyFlags & VK_MEMORY_PROPERTY_DEVICE_LOCAL_BIT)) {
                ai.memoryTypeIndex = t;
                break;
            }
        r = NEXT(vkAllocateMemory)(d, &ai, NULL, &c->memory[i]);
        if (r)
            return r;
        NEXT(vkBindImageMemory)(d, c->image[i], c->memory[i], 0);
        VkFenceCreateInfo fc = {.sType = VK_STRUCTURE_TYPE_FENCE_CREATE_INFO};
        NEXT(vkCreateFence)(d, &fc, NULL, &c->fence[i]);
    }
    double ms = number("FAKE_DISPLAY_GPU_MS", 0);
    if (ms > 0 && !load)
        for (uint32_t t = 0; t < mem.memoryTypeCount; t++)
            if (mem.memoryTypes[t].propertyFlags & VK_MEMORY_PROPERTY_DEVICE_LOCAL_BIT) {
                make_load(ms, t);
                break;
            }
    known_count = 0;
    fprintf(out, "swapchain %llu %u images, asked for %u, %ux%u\n", (unsigned long long)now(), c->n, info->minImageCount,
            info->imageExtent.width, info->imageExtent.height);
    pthread_create(&c->thread, NULL, refresh, c);
    *made = (VkSwapchainKHR)(uintptr_t)c;
    return VK_SUCCESS;
}

static VKAPI_ATTR VkResult VKAPI_CALL chain_images(VkDevice d, VkSwapchainKHR s, uint32_t *n,
                                                   VkImage *images) {
    (void)d;
    struct chain *c = (struct chain *)(uintptr_t)s;
    if (images)
        for (uint32_t i = 0; i < *n && i < c->n; i++)
            images[i] = c->image[i];
    *n = c->n;
    return VK_SUCCESS;
}

static VKAPI_ATTR VkResult VKAPI_CALL acquire(VkDevice d, VkSwapchainKHR s, uint64_t timeout,
                                              VkSemaphore sem, VkFence fence, uint32_t *index) {
    struct chain *c = (struct chain *)(uintptr_t)s;
    uint64_t from = now();
    if (timeout > 5000000000ull)
        timeout = 5000000000ull;
    uint64_t end = from + timeout;
    struct timespec t = {(time_t)(end / 1000000000ull), (long)(end % 1000000000ull)};
    pthread_mutex_lock(&lock);
    int got = -1;
    while (got < 0) {
        for (uint32_t i = 0; i < c->n && got < 0; i++)
            if (c->state[i] == FREE)
                got = (int)i;
        if (got < 0 && pthread_cond_timedwait(&freed, &lock, &t)) {
            fprintf(out, "acquire-timeout %llu\n", (unsigned long long)now());
            pthread_mutex_unlock(&lock);
            return VK_TIMEOUT;
        }
    }
    c->state[got] = HELD;
    uint64_t to = now();
    fprintf(out, "acquire %llu %llu\n", (unsigned long long)from, (unsigned long long)to);
    pthread_mutex_unlock(&lock);
    if (c->serial[got]) {
        wait_fences(d, 1, &c->fence[got], VK_TRUE, UINT64_MAX);
        reset_fences(d, 1, &c->fence[got]);
    }
    VkSubmitInfo si = {.sType = VK_STRUCTURE_TYPE_SUBMIT_INFO,
                       .signalSemaphoreCount = sem ? 1 : 0,
                       .pSignalSemaphores = &sem};
    submit(queue, 1, &si, fence);
    *index = (uint32_t)got;
    return VK_SUCCESS;
}

static VKAPI_ATTR VkResult VKAPI_CALL queue_submit(VkQueue q, uint32_t n, const VkSubmitInfo *s,
                                                   VkFence fence) {
    for (uint32_t i = 0; load && !loaded && now() >= load_from && i < n; i++)
        for (uint32_t k = 0; !loaded && k < s[i].signalSemaphoreCount; k++)
            if (is_known(s[i].pSignalSemaphores[k])) {
                VkSubmitInfo si = {.sType = VK_STRUCTURE_TYPE_SUBMIT_INFO,
                                   .commandBufferCount = 1,
                                   .pCommandBuffers = &load};
                submit(q, 1, &si, VK_NULL_HANDLE);
                loaded = 1;
            }
    return submit(q, n, s, fence);
}

static VKAPI_ATTR VkResult VKAPI_CALL present(VkQueue q, const VkPresentInfoKHR *p) {
    struct chain *c = (struct chain *)(uintptr_t)p->pSwapchains[0];
    uint32_t i = p->pImageIndices[0];
    VkPipelineStageFlags stages[8];
    for (int k = 0; k < 8; k++)
        stages[k] = VK_PIPELINE_STAGE_ALL_COMMANDS_BIT;
    VkSubmitInfo si = {.sType = VK_STRUCTURE_TYPE_SUBMIT_INFO,
                       .waitSemaphoreCount = p->waitSemaphoreCount,
                       .pWaitSemaphores = p->pWaitSemaphores,
                       .pWaitDstStageMask = stages};
    for (uint32_t k = 0; k < p->waitSemaphoreCount && known_count < MAX_KNOWN; k++)
        if (!is_known(p->pWaitSemaphores[k]))
            known[known_count++] = p->pWaitSemaphores[k];
    loaded = 0;
    VkResult r = submit(q, 1, &si, c->fence[i]);
    pthread_mutex_lock(&lock);
    c->serial[i] = next_serial++;
    c->state[i] = QUEUED;
    fprintf(out, "present %llu %llu\n", (unsigned long long)now(), (unsigned long long)c->serial[i]);
    pthread_mutex_unlock(&lock);
    return r;
}

static VKAPI_ATTR void VKAPI_CALL get_queue(VkDevice d, uint32_t f, uint32_t i, VkQueue *q) {
    next_get_queue(d, f, i, q);
    queue_family = f;
    queue = *q;
}
static VKAPI_ATTR void VKAPI_CALL get_queue2(VkDevice d, const VkDeviceQueueInfo2 *i, VkQueue *q) {
    next_get_queue2(d, i, q);
    queue_family = i->queueFamilyIndex;
    queue = *q;
}

static VKAPI_ATTR VkResult VKAPI_CALL create_device(VkPhysicalDevice pd,
                                                    const VkDeviceCreateInfo *info,
                                                    const VkAllocationCallbacks *a, VkDevice *d) {
    VkLayerDeviceCreateInfo *l = (VkLayerDeviceCreateInfo *)info->pNext;
    while (l && !(l->sType == VK_STRUCTURE_TYPE_LOADER_DEVICE_CREATE_INFO &&
                  l->function == VK_LAYER_LINK_INFO))
        l = (VkLayerDeviceCreateInfo *)l->pNext;
    if (!l)
        return VK_ERROR_INITIALIZATION_FAILED;
    PFN_vkGetInstanceProcAddr gipa = l->u.pLayerInfo->pfnNextGetInstanceProcAddr;
    next_gdpa = l->u.pLayerInfo->pfnNextGetDeviceProcAddr;
    l->u.pLayerInfo = l->u.pLayerInfo->pNext;
    VkResult r = ((PFN_vkCreateDevice)gipa(instance, "vkCreateDevice"))(pd, info, a, d);
    if (r)
        return r;
    physical = pd;
    device = *d;
    next_get_queue = NEXT(vkGetDeviceQueue);
    next_get_queue2 = NEXT(vkGetDeviceQueue2);
    submit = NEXT(vkQueueSubmit);
    fence_status = NEXT(vkGetFenceStatus);
    reset_fences = NEXT(vkResetFences);
    wait_fences = NEXT(vkWaitForFences);
    return VK_SUCCESS;
}

static VKAPI_ATTR VkResult VKAPI_CALL create_instance(const VkInstanceCreateInfo *info,
                                                      const VkAllocationCallbacks *a,
                                                      VkInstance *i) {
    VkLayerInstanceCreateInfo *l = (VkLayerInstanceCreateInfo *)info->pNext;
    while (l && !(l->sType == VK_STRUCTURE_TYPE_LOADER_INSTANCE_CREATE_INFO &&
                  l->function == VK_LAYER_LINK_INFO))
        l = (VkLayerInstanceCreateInfo *)l->pNext;
    if (!l)
        return VK_ERROR_INITIALIZATION_FAILED;
    next_gipa = l->u.pLayerInfo->pfnNextGetInstanceProcAddr;
    l->u.pLayerInfo = l->u.pLayerInfo->pNext;
    VkResult r = ((PFN_vkCreateInstance)next_gipa(NULL, "vkCreateInstance"))(info, a, i);
    if (r)
        return r;
    instance = *i;
    const char *path = getenv("FAKE_DISPLAY_LOG");
    if (!out)
        out = path ? fopen(path, "w") : stderr;
    if (!out)
        out = stderr;
    setvbuf(out, NULL, _IOLBF, 0);
    pthread_condattr_t ca;
    pthread_condattr_init(&ca);
    pthread_condattr_setclock(&ca, CLOCK_MONOTONIC);
    pthread_cond_init(&freed, &ca);
    return VK_SUCCESS;
}

EXPORT VKAPI_ATTR PFN_vkVoidFunction VKAPI_CALL layer_gdpa(VkDevice d, const char *n);
EXPORT VKAPI_ATTR PFN_vkVoidFunction VKAPI_CALL layer_gipa(VkInstance i, const char *n);

static PFN_vkVoidFunction ours(const char *n) {
#define IS(name, f) if (!strcmp(n, #name)) return (PFN_vkVoidFunction)f
    IS(vkGetDeviceProcAddr, layer_gdpa);
    IS(vkCreateDevice, create_device);
    IS(vkCreateSwapchainKHR, create_chain);
    IS(vkDestroySwapchainKHR, destroy_chain);
    IS(vkGetSwapchainImagesKHR, chain_images);
    IS(vkAcquireNextImageKHR, acquire);
    IS(vkQueuePresentKHR, present);
    IS(vkQueueSubmit, queue_submit);
    IS(vkGetDeviceQueue, get_queue);
    IS(vkGetDeviceQueue2, get_queue2);
    return NULL;
}
EXPORT VKAPI_ATTR PFN_vkVoidFunction VKAPI_CALL layer_gdpa(VkDevice d, const char *n) {
    PFN_vkVoidFunction f = ours(n);
    return f ? f : next_gdpa(d, n);
}
EXPORT VKAPI_ATTR PFN_vkVoidFunction VKAPI_CALL layer_gipa(VkInstance i, const char *n) {
    if (!strcmp(n, "vkGetInstanceProcAddr"))
        return (PFN_vkVoidFunction)layer_gipa;
    if (!strcmp(n, "vkCreateInstance"))
        return (PFN_vkVoidFunction)create_instance;
    PFN_vkVoidFunction f = ours(n);
    return f ? f : (next_gipa ? next_gipa(i, n) : NULL);
}
EXPORT VKAPI_ATTR VkResult VKAPI_CALL
vkNegotiateLoaderLayerInterfaceVersion(VkNegotiateLayerInterface *v) {
    if (v->loaderLayerInterfaceVersion > 2)
        v->loaderLayerInterfaceVersion = 2;
    v->pfnGetInstanceProcAddr = layer_gipa;
    v->pfnGetDeviceProcAddr = layer_gdpa;
    v->pfnGetPhysicalDeviceProcAddr = NULL;
    return VK_SUCCESS;
}
