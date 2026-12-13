#import <Foundation/Foundation.h>
#import <Metal/Metal.h>
#include <errno.h>
#include <limits.h>
#include <math.h>
#include <string.h>
#include <mach/mach_time.h>
#include <unistd.h>
#include <sys/stat.h>
#include <sys/socket.h>
#include <time.h>

// Slots alternate by admitted draw, not by window event. A primed encoder
// has no ticket or application inputs; it can be discarded without a draw.
typedef enum { Available, Primed, Encoding, Submitted, Completed, Copied } FramePhase;
typedef struct {
    NSUInteger width, height, uniformSlot, storageSlot, storageLength;
} FrameLayout;

typedef struct {
    id<MTLBuffer> uniform;
    id<MTLBuffer> storage;
    id<MTLTexture> target;
    id<MTLCommandBuffer> command;
    id<MTLRenderCommandEncoder> encoder;
    FrameLayout layout;
    FramePhase phase;
    uint64_t ticket, issued, returns;
    BOOL reuseUniform, reuseStorage, reuseTarget;
} FrameSlot;

typedef struct {
    id<MTLDevice> device;
    id<MTLCommandQueue> queue;
    FrameSlot slots[2];
    uint64_t generation, copied;
    BOOL resident;
} FramePool;

static BOOL compatible(FrameLayout a, FrameLayout b) {
    return a.width == b.width && a.height == b.height &&
        a.uniformSlot == b.uniformSlot && a.storageSlot == b.storageSlot &&
        a.storageLength == b.storageLength;
}

static void discardPreparation(FrameSlot *slot) {
    if (slot->phase != Primed) return;
    [slot->encoder endEncoding];
    slot->encoder = nil;
    slot->command = nil;
    slot->phase = Available;
}

// Only layout-dependent work may run ahead of the previous receipt. The
// verified pipeline, upload contents and draw counts belong to the next request.
static BOOL prepareFrame(FramePool *pool, FrameSlot *slot, FrameLayout layout) {
    if (slot->phase != Available || slot->issued != slot->returns) return NO;
    id<MTLDevice> device = pool->device;
    BOOL hasUniform = layout.uniformSlot != NSNotFound;
    BOOL hasStorage = layout.storageLength != 0;
    slot->reuseUniform = hasUniform && slot->uniform != nil;
    slot->reuseStorage = hasStorage && slot->storage.length == layout.storageLength;
    slot->reuseTarget = slot->target.width == layout.width && slot->target.height == layout.height;
    if (hasUniform && !slot->reuseUniform) {
        slot->uniform = [device newBufferWithLength:16 options:MTLResourceStorageModeShared];
    }
    if (hasStorage && !slot->reuseStorage) {
        slot->storage = [device newBufferWithLength:layout.storageLength
                                           options:MTLResourceStorageModeShared];
    }
    if (!slot->reuseTarget) {
        MTLTextureDescriptor *desc = [MTLTextureDescriptor
            texture2DDescriptorWithPixelFormat:MTLPixelFormatRGBA8Unorm
                                         width:layout.width height:layout.height mipmapped:NO];
        desc.storageMode = MTLStorageModeShared;
        desc.usage = MTLTextureUsageRenderTarget | MTLTextureUsageShaderRead;
        slot->target = [device newTextureWithDescriptor:desc];
    }
    if (!slot->target || (hasUniform && !slot->uniform) || (hasStorage && !slot->storage))
        return NO;

    MTLRenderPassDescriptor *pass = [MTLRenderPassDescriptor renderPassDescriptor];
    pass.colorAttachments[0].texture = slot->target;
    pass.colorAttachments[0].loadAction = MTLLoadActionClear;
    pass.colorAttachments[0].storeAction = MTLStoreActionStore;
    pass.colorAttachments[0].clearColor = MTLClearColorMake(0, 0, 0, 1);
    id<MTLCommandBuffer> command = [pool->queue commandBuffer];
    id<MTLRenderCommandEncoder> encoder = [command renderCommandEncoderWithDescriptor:pass];
    if (!encoder) return NO;
    if (hasUniform) [encoder setFragmentBuffer:slot->uniform offset:0 atIndex:layout.uniformSlot];
    if (hasStorage) [encoder setFragmentBuffer:slot->storage offset:0 atIndex:layout.storageSlot];
    slot->command = command;
    slot->encoder = encoder;
    slot->layout = layout;
    slot->phase = Primed;
    return YES;
}

static uint64_t reserveFrame(FramePool *pool, FrameSlot *slot) {
    if (slot->phase != Primed || pool->generation == UINT64_MAX ||
        slot != &pool->slots[pool->generation % 2]) return 0;
    slot->phase = Encoding;
    ++slot->issued;
    slot->ticket = ++pool->generation;
    return slot->ticket;
}

static BOOL returnFrame(FramePool *pool, FrameSlot *slot, uint64_t ticket) {
    if (slot->phase != Copied || ticket != slot->ticket || ticket != pool->copied + 1 ||
        slot->issued != slot->returns + 1) return NO;
    slot->phase = Available;
    ++slot->returns;
    ++pool->copied;
    return YES;
}

static BOOL drainPool(FramePool *pool) {
    BOOL drained = pool->copied == pool->generation;
    for (unsigned i = 0; i < 2; ++i) {
        FrameSlot *slot = &pool->slots[i];
        discardPreparation(slot);
        if (slot->phase != Available || slot->issued != slot->returns) drained = NO;
    }
    return drained;
}

static FILE *receipt;

static int fail(NSString *message) {
    fprintf(receipt == stdout ? stderr : receipt, "%s\n", message.UTF8String);
    return 1;
}

static uint64_t fnv1a64(const uint8_t *bytes, NSUInteger length) {
    uint64_t hash = 0xcbf29ce484222325ULL;
    for (NSUInteger index = 0; index < length; index++) {
        hash ^= bytes[index];
        hash *= 0x100000001b3ULL;
    }
    return hash;
}

static BOOL emitOutput(const uint8_t *bytes, NSUInteger length, const char *descriptorText) {
    if (descriptorText != NULL) {
        NSArray<NSString *> *parts = [@(descriptorText) componentsSeparatedByString:@":"];
        if (parts.count != 5 || ![parts[0] isEqualToString:@"fd"]) return NO;
        unsigned long long values[4] = {0};
        for (NSUInteger index = 0; index < 4; index++) {
            NSScanner *scanner = [NSScanner scannerWithString:parts[index + 1]];
            if (![scanner scanUnsignedLongLong:&values[index]] || !scanner.isAtEnd) return NO;
        }
        if (values[0] > INT_MAX || values[2] != length) return NO;
        NSUInteger written = 0;
        while (written < length) {
            ssize_t count = pwrite((int)values[0], bytes + written, length - written,
                                   (off_t)(values[1] + written));
            if (count <= 0) return NO;
            written += (NSUInteger)count;
        }
        uint64_t hash = fnv1a64(bytes, length);
        uint8_t littleHash[8];
        for (NSUInteger index = 0; index < 8; index++) littleHash[index] = hash >> (index * 8);
        int sealFd = (int)values[0];
#ifdef NUIS_PROBE_FAIL_OUTPUT_SEAL
        // Verify the actual carrier before losing just the adapter's descriptor.
        uint64_t seal = 0;
        NSMutableData *stored = [NSMutableData dataWithLength:length];
        if (pread(sealFd, &seal, sizeof(seal), (off_t)values[3]) != sizeof(seal) || seal != 0
            || pread(sealFd, stored.mutableBytes, length, (off_t)values[1]) != (ssize_t)length
            || memcmp(stored.bytes, bytes, length) != 0 || close(sealFd) != 0) return NO;
        sealFd = -1; // Never write to a descriptor number recycled by another thread.
#endif
        ssize_t sealed = pwrite(sealFd, littleHash, 8, (off_t)values[3]);
        if (sealed != 8) {
#ifdef NUIS_PROBE_FAIL_OUTPUT_SEAL
            if (sealed < 0 && errno == EBADF) {
                fprintf(receipt, "probe_output_unsealed=%llu\n", (unsigned long long)hash);
            }
#endif
            return NO;
        }
        fprintf(receipt, "output_channel=inherited-fd\noutput_hash=%llu\nstatus=ready\n", hash);
#ifdef NUIS_PROBE_CHANGE_SEALED_PIXEL
        // Flush the successful receipt first. Change only the last pixel's
        // red channel, keeping both the receipt and the stored seal intact.
        uint8_t storedHash[8];
        if (length < 4 || fflush(receipt) != 0
            || pread(sealFd, storedHash, 8, (off_t)values[3]) != 8
            || memcmp(storedHash, littleHash, 8) != 0) return NO;
        uint8_t changed = bytes[length - 4] ^ 1;
        if (pwrite(sealFd, &changed, 1, (off_t)(values[1] + length - 4)) != 1) return NO;
#endif
        return YES;
    }

    NSMutableString *hex = [NSMutableString stringWithCapacity:length * 2];
    for (NSUInteger index = 0; index < length; index++) {
        [hex appendFormat:@"%02x", bytes[index]];
    }
    fprintf(receipt, "output_channel=hex-stdout\noutput_hex=%s\nstatus=ready\n", hex.UTF8String);
    return YES;
}

static BOOL parseDimension(const char *raw, NSUInteger *value) {
    char *end = NULL;
    unsigned long long parsed = strtoull(raw, &end, 10);
    if (end == raw || *end != '\0' || parsed == 0 || parsed > NSUIntegerMax) return NO;
    *value = (NSUInteger)parsed;
    return YES;
}

static BOOL parseUniform(const char *raw, BOOL *present, NSUInteger *slot, float values[4]) {
    *present = strcmp(raw, "none") != 0;
    if (!*present) return YES;
    char *end = NULL;
    unsigned long parsed = strtoul(raw, &end, 10);
    if (end == raw || *end != ':' || parsed > 30 || strlen(end + 1) != 32) return NO;
    *slot = parsed;
    const char *hex = end + 1;
    uint8_t bytes[16];
    for (NSUInteger i = 0; i < 16; i++) {
        unsigned int value = 0;
        for (NSUInteger j = 0; j < 2; j++) {
            char c = hex[i * 2 + j];
            if (c >= '0' && c <= '9') value = value * 16 + c - '0';
            else if (c >= 'a' && c <= 'f') value = value * 16 + c - 'a' + 10;
            else return NO;
        }
        bytes[i] = value;
    }
    for (NSUInteger i = 0; i < 4; i++) {
        uint32_t bits = (uint32_t)bytes[i * 4] | ((uint32_t)bytes[i * 4 + 1] << 8) |
                        ((uint32_t)bytes[i * 4 + 2] << 16) | ((uint32_t)bytes[i * 4 + 3] << 24);
        memcpy(&values[i], &bits, sizeof(bits));
        if (!isfinite(values[i])) return NO;
    }
    return YES;
}

static uint64_t readLittle(const uint8_t *bytes, NSUInteger width) {
    uint64_t value = 0;
    for (NSUInteger i = 0; i < width; i++) value |= (uint64_t)bytes[i] << (i * 8);
    return value;
}

// This descriptor is supplied by the registered worker, never by application path input.
static NSData *readStorage(const char *metadata, const char *carrier,
                           NSUInteger *slot, NSUInteger *elements) {
    NSArray<NSString *> *parts = [@(metadata) componentsSeparatedByString:@":"];
    if (parts.count != 3) return nil;
    unsigned long long slotValue = 0, countValue = 0, hashValue = 0;
    NSScanner *slotScanner = [NSScanner scannerWithString:parts[0]];
    NSScanner *countScanner = [NSScanner scannerWithString:parts[1]];
    NSScanner *hashScanner = [NSScanner scannerWithString:parts[2]];
    if (![slotScanner scanUnsignedLongLong:&slotValue] || !slotScanner.isAtEnd || slotValue > 30 ||
        ![countScanner scanUnsignedLongLong:&countValue] || !countScanner.isAtEnd ||
        countValue == 0 || countValue > (16 * 1024 * 1024) / 4 ||
        ![hashScanner scanHexLongLong:&hashValue] || !hashScanner.isAtEnd) return nil;
    NSArray<NSString *> *fdParts = [@(carrier) componentsSeparatedByString:@":"];
    if (fdParts.count != 5 || ![fdParts[0] isEqualToString:@"fd"]) return nil;
    unsigned long long fdValues[4] = {0};
    for (NSUInteger i = 0; i < 4; i++) {
        NSScanner *scanner = [NSScanner scannerWithString:fdParts[i + 1]];
        if (![scanner scanUnsignedLongLong:&fdValues[i]] || !scanner.isAtEnd) return nil;
    }
    if (fdValues[0] > INT_MAX || fdValues[1] != 0 || fdValues[2] < 56 ||
        fdValues[2] > 16 * 1024 * 1024 + 2 * (uint64_t)getpagesize()) return nil;
    int fd = (int)fdValues[0];
    struct stat info;
    if (fstat(fd, &info) != 0 || info.st_size < 0 || (uint64_t)info.st_size != fdValues[2]) return nil;
    NSMutableData *packet = [NSMutableData dataWithLength:(NSUInteger)fdValues[2]];
    NSUInteger offset = 0;
    while (offset < packet.length) {
        ssize_t count = pread(fd, (uint8_t *)packet.mutableBytes + offset, packet.length - offset, (off_t)offset);
        if (count <= 0) return nil;
        offset += (NSUInteger)count;
    }
    const uint8_t *bytes = packet.bytes;
    if (fnv1a64(bytes, packet.length) != fdValues[3] || memcmp(bytes, "NUISPFD1", 8) != 0 ||
        readLittle(bytes + 8, 4) != 1 || readLittle(bytes + 16, 4) != 0) return nil;
    uint64_t page = readLittle(bytes + 12, 4);
    uint64_t start = readLittle(bytes + 24, 8);
    uint64_t length = readLittle(bytes + 32, 8);
    uint64_t mapped = readLittle(bytes + 40, 8);
    if (page != (uint64_t)getpagesize() || start != ((56 + page - 1) & ~(page - 1)) ||
        length != countValue * 4 || mapped < length || mapped % page != 0 ||
        start > packet.length || mapped != packet.length - start ||
        readLittle(bytes + 48, 8) != hashValue || fnv1a64(bytes + start, (NSUInteger)length) != hashValue) return nil;
    *slot = (NSUInteger)slotValue;
    *elements = (NSUInteger)countValue;
    return [packet subdataWithRange:NSMakeRange((NSUInteger)start, (NSUInteger)length)];
}

static int render(FramePool *pool, int argc, const char *argv[], const char *outputDescriptor) {
    @autoreleasepool {
        if (argc != 11) {
            return fail(@"usage: metal_rgba8_render <msl-source> <vertex> <fragment> <width> <height> <vertices> <instances> <uniform|none> <storage-metadata|none> <storage-carrier|none>");
        }
        NSUInteger width = 0;
        NSUInteger height = 0;
        NSUInteger vertexCount = 0;
        NSUInteger instanceCount = 0;
        if (!parseDimension(argv[4], &width) || !parseDimension(argv[5], &height) ||
            width > NSUIntegerMax / 4 || height > NSUIntegerMax / (width * 4)) {
            return fail(@"invalid Metal RGBA8 render dimensions");
        }
        if (!parseDimension(argv[6], &vertexCount) || vertexCount > 4 ||
            !parseDimension(argv[7], &instanceCount) || instanceCount > 256) {
            return fail(@"invalid Metal unbound draw counts");
        }
        BOOL hasUniform = NO;
        NSUInteger uniformSlot = 0;
        float uniformValues[4] = {0};
        if (!parseUniform(argv[8], &hasUniform, &uniformSlot, uniformValues)) {
            return fail(@"invalid immutable fragment f32x4 uniform");
        }
        BOOL hasStorage = strcmp(argv[9], "none") != 0;
        NSUInteger storageSlot = 0, storageElements = 0;
        NSData *storage = hasStorage ? readStorage(argv[9], argv[10], &storageSlot, &storageElements) : nil;
        if ((hasStorage && (storage == nil || (hasUniform && storageSlot == uniformSlot))) ||
            (!hasStorage && strcmp(argv[10], "none") != 0)) {
            return fail(@"invalid immutable fragment storage carrier");
        }

        NSError *error = nil;
        NSString *sourcePath = [NSString stringWithUTF8String:argv[1]];
        NSString *source = [NSString stringWithContentsOfFile:sourcePath
                                                     encoding:NSUTF8StringEncoding
                                                        error:&error];
        if (source == nil) {
            return fail([NSString stringWithFormat:@"Metal render source unavailable: %@", error]);
        }

        if (!pool->device) pool->device = MTLCreateSystemDefaultDevice();
        id<MTLDevice> device = pool->device;
        if (device == nil) return fail(@"Metal device unavailable");
        id<MTLLibrary> library = [device newLibraryWithSource:source options:nil error:&error];
        if (library == nil) {
            return fail([NSString stringWithFormat:@"Metal render library unavailable: %@", error]);
        }
        id<MTLFunction> vertex =
            [library newFunctionWithName:[NSString stringWithUTF8String:argv[2]]];
        id<MTLFunction> fragment =
            [library newFunctionWithName:[NSString stringWithUTF8String:argv[3]]];
        if (vertex == nil || fragment == nil) {
            return fail(@"Metal render stage entry unavailable");
        }

        MTLRenderPipelineDescriptor *pipelineDescriptor = [MTLRenderPipelineDescriptor new];
        pipelineDescriptor.vertexFunction = vertex;
        pipelineDescriptor.fragmentFunction = fragment;
        pipelineDescriptor.colorAttachments[0].pixelFormat = MTLPixelFormatRGBA8Unorm;
        MTLRenderPipelineReflection *reflection = nil;
        id<MTLRenderPipelineState> pipeline =
            [device newRenderPipelineStateWithDescriptor:pipelineDescriptor
                options:MTLPipelineOptionArgumentInfo | MTLPipelineOptionBufferTypeInfo
                reflection:&reflection error:&error];
        if (pipeline == nil) {
            return fail([NSString stringWithFormat:@"Metal render pipeline unavailable: %@", error]);
        }
        if (reflection == nil || reflection.vertexArguments.count != 0 ||
            reflection.fragmentArguments.count != (NSUInteger)(hasUniform + hasStorage)) {
            return fail(@"Metal render resource reflection differs from admitted binding count");
        }
        if (hasUniform) {
            MTLArgument *argument = nil;
            for (MTLArgument *candidate in reflection.fragmentArguments)
                if (candidate.index == uniformSlot) argument = candidate;
            if (argument == nil || argument.type != MTLArgumentTypeBuffer ||
                argument.access != MTLArgumentAccessReadOnly || argument.bufferDataSize != 16 ||
                argument.bufferDataType != MTLDataTypeFloat4) {
                return fail(@"Metal render uniform reflection differs from f32x4 capability");
            }
        }
        if (hasStorage) {
            MTLArgument *argument = nil;
            for (MTLArgument *candidate in reflection.fragmentArguments)
                if (candidate.index == storageSlot) argument = candidate;
            if (argument == nil) return fail(@"missing reflected storage binding");
            MTLStructType *structure = argument.bufferStructType;
            MTLStructMember *member = structure.members.count == 1 ? structure.members[0] : nil;
            if (argument.type != MTLArgumentTypeBuffer || argument.index != storageSlot ||
                argument.access != MTLArgumentAccessReadOnly || argument.bufferDataSize != storage.length ||
                argument.bufferDataType != MTLDataTypeStruct || member == nil ||
                ![member.name isEqualToString:@"values"] || member.offset != 0 ||
                member.dataType != MTLDataTypeArray || member.arrayType.elementType != MTLDataTypeUInt ||
                member.arrayType.arrayLength != storageElements || member.arrayType.stride != 4) {
                return fail(@"Metal render storage reflection differs from fixed u32 array capability");
            }
        }

        if (!pool->queue) pool->queue = [device newCommandQueue];
        FrameLayout layout = {width, height, hasUniform ? uniformSlot : NSNotFound,
                              hasStorage ? storageSlot : NSNotFound, storage.length};
        unsigned index = (unsigned)(pool->generation % 2);
        FrameSlot *slot = &pool->slots[index];
        FrameSlot *next = &pool->slots[1 - index];
        if (slot->phase == Primed && !compatible(slot->layout, layout)) discardPreparation(slot);
        BOOL prepared = slot->phase == Primed;
        if (!prepared && !prepareFrame(pool, slot, layout))
            return fail(@"Metal frame preparation unavailable");
        uint64_t ticket = reserveFrame(pool, slot);
        if (!ticket) return fail(@"Metal frame still in use");

        // Late binding: never infer new pixels or parameters from an old frame.
        if (hasUniform) memcpy(slot->uniform.contents, uniformValues, sizeof(uniformValues));
        if (hasStorage) memcpy(slot->storage.contents, storage.bytes, storage.length);
        id<MTLTexture> texture = slot->target;
        id<MTLCommandBuffer> command = slot->command;
        id<MTLRenderCommandEncoder> encoder = slot->encoder;
        [encoder setRenderPipelineState:pipeline];
        [encoder drawPrimitives:MTLPrimitiveTypeTriangleStrip vertexStart:0
                   vertexCount:vertexCount instanceCount:instanceCount];
        [encoder endEncoding];
        slot->encoder = nil;
        slot->command = nil;
        slot->phase = Submitted;
        const char *trace = getenv("NUIS_TRACE_WINDOW_POOL");
        BOOL probe = trace && strcmp(trace, "1") == 0;
        if (probe) {
            [command enqueue];
            if (reserveFrame(pool, slot) || returnFrame(pool, slot, ticket))
                return fail(@"early Metal reuse");
        }
        [command commit];

        // Wait for scheduling, not completion. Prime B without requesting
        // another callback or committing a speculative draw.
        if (pool->resident) [command waitUntilScheduled];
        uint64_t begin = probe ? clock_gettime_nsec_np(CLOCK_UPTIME_RAW) : 0;
        BOOL primed = pool->resident && prepareFrame(pool, next, layout);
        uint64_t end = probe ? clock_gettime_nsec_np(CLOCK_UPTIME_RAW) : 0;
        BOOL isolated = !primed || (slot->target != next->target &&
            (!hasUniform || slot->uniform != next->uniform) &&
            (!hasStorage || slot->storage != next->storage));
        if (probe && primed && isolated) {
            // Every byte must be replaced before the next draw. Poisoning
            // this slot must not change the submitted frame or its readback.
            if (hasUniform) memset(next->uniform.contents, 0xa5, sizeof(uniformValues));
            if (hasStorage) memset(next->storage.contents, 0x5a, storage.length);
        }
        BOOL held = !probe || (!reserveFrame(pool, slot) && !returnFrame(pool, slot, ticket));
        [command waitUntilCompleted];
        if (command.status != MTLCommandBufferStatusCompleted) {
            return fail([NSString stringWithFormat:@"Metal render command failed: %@", command.error]);
        }
        if (!isolated || !held) return fail(@"Metal frame slot isolation failed");
        slot->phase = Completed;
        if (probe && (reserveFrame(pool, slot) || returnFrame(pool, slot, ticket)))
            return fail(@"Metal slot released before readback");
        NSUInteger byteCount = width * height * 4;
        NSMutableData *output = [NSMutableData dataWithLength:byteCount];
        [texture getBytes:output.mutableBytes
              bytesPerRow:width * 4
               fromRegion:MTLRegionMake2D(0, 0, width, height)
              mipmapLevel:0];
        uint64_t completionClock = mach_continuous_time();
        slot->phase = Copied;
        if (probe && (returnFrame(pool, next, ticket) || returnFrame(pool, slot, ticket - 1) ||
                      (ticket > 2 && returnFrame(pool, slot, ticket - 2))))
            return fail(@"wrong Metal slot or stale generation");
        if (!returnFrame(pool, slot, ticket) || (probe && returnFrame(pool, slot, ticket)))
            return fail(@"invalid Metal frame return");

        fprintf(receipt, "protocol=nuis-metal-rgba8-render-provider-runner-v4\n");
        if (probe) {
            fprintf(receipt, "metal_pool=%d:%llu:%u:%d:%d:%d:%llu:%llu:%llu:%d:%d:%llu:%llu:%llu:%llu\n",
                    getpid(), (unsigned long long)ticket, index,
                    slot->reuseUniform, slot->reuseStorage, slot->reuseTarget,
                    (unsigned long long)completionClock, (unsigned long long)pool->slots[0].returns,
                    (unsigned long long)pool->slots[1].returns, prepared, primed,
                    (unsigned long long)begin, (unsigned long long)end,
                    (unsigned long long)(command.GPUStartTime * 1e9),
                    (unsigned long long)(command.GPUEndTime * 1e9));
        }
        fprintf(receipt, "fragment_uniform_bytes=%u\n", hasUniform ? 16 : 0);
        fprintf(receipt, "fragment_storage_bytes=%lu\n", (unsigned long)(hasStorage ? storage.length : 0));
        fprintf(receipt, "vertex_count=%lu\ninstance_count=%lu\n",
               (unsigned long)vertexCount, (unsigned long)instanceCount);
        fprintf(receipt, "device=%s\noutput_bytes=%lu\n",
               device.name.UTF8String, (unsigned long)byteCount);
        fprintf(receipt, "completion_contract=nuis-yir-provider-physical-completion-v1\n");
        fprintf(receipt, "completion_status=fence-observed\n");
        fprintf(receipt, "completion_target_clock_domain=shader.clock.frame.v1\n");
        fprintf(receipt, "completion_source_clock_domain=apple.mach-continuous.v1\n");
        fprintf(receipt, "completion_fence_source=metal.command-buffer.completed\n");
        fprintf(receipt, "completion_source_clock=%llu\n", (unsigned long long)completionClock);
        if (!emitOutput(output.bytes, output.length, outputDescriptor)) {
            fflush(receipt);
            return fail(@"Metal RGBA8 output carrier write failed");
        }
        return 0;
    }
}

// fd-session-v1 passes one private request/receipt file, one output, and
// the inputs in binding order. Descriptor numbers are local to this process.
static int renderRequest(FramePool *pool, int fds[], unsigned count) {
    char request[64 * 1024 + 1];
    struct stat info;
    if (fstat(fds[0], &info) != 0 || info.st_size <= 0 || (uint64_t)info.st_size >= sizeof(request) ||
        pread(fds[0], request, (size_t)info.st_size, 0) != info.st_size ||
        ftruncate(fds[0], 0) != 0) return 1;
    request[info.st_size] = 0;
    char *cursor = request;
    char *layout = strsep(&cursor, "\n");
    char output[128], source[64], carrier[160];
    int written = snprintf(output, sizeof(output), "fd:%d:%s", fds[1], layout);
    if (written < 0 || (size_t)written >= sizeof(output)) return 1;
    char *path = strsep(&cursor, "\n");
    if (!path || strcmp(path, "descriptor-path:0")) return 1;
    snprintf(source, sizeof(source), "/dev/fd/%d", fds[2]);
    const char *args[11] = {"render", source};
    for (size_t i = 2; i <= 9; ++i) {
        char *field = strsep(&cursor, "\n");
        if (!field || strncmp(field, "literal:", 8) || !field[8]) return 1;
        args[i] = field + 8;
    }
    char *upload = strsep(&cursor, "\n");
    if (!upload || !cursor || *cursor) return 1;
    if (count == 4) {
        if (strncmp(upload, "descriptor-carrier:1:", 21)) return 1;
        written = snprintf(carrier, sizeof(carrier), "fd:%d:%s", fds[3], upload + 21);
        if (written < 0 || (size_t)written >= sizeof(carrier)) return 1;
        args[10] = carrier;
    } else {
        if (strcmp(upload, "literal:none")) return 1;
        args[10] = "none";
    }
    receipt = fdopen(fds[0], "w");
    if (!receipt) return 1;
    int result = render(pool, 11, args, output);
    int closed = fclose(receipt);
    receipt = NULL;
    if (closed != 0) return 1;
    return result == 0 ? 0 : -1;
}

static int runSession(FramePool *pool) {
    for (;;) {
        @autoreleasepool {
            int fds[4];
            unsigned char count = 0;
            union { struct cmsghdr align; char raw[CMSG_SPACE(sizeof(fds))]; } control = {0};
            struct iovec io = { .iov_base = &count, .iov_len = 1 };
            struct msghdr message = {0};
            message.msg_iov = &io;
            message.msg_iovlen = 1;
            message.msg_control = control.raw;
            message.msg_controllen = sizeof(control.raw);
            ssize_t got = recvmsg(STDIN_FILENO, &message, 0);
            if (got < 0 && errno == EINTR) continue;
            if (got == 0) return 0;
            if (got != 1 || (count != 3 && count != 4) ||
                (message.msg_flags & (MSG_TRUNC | MSG_CTRUNC))) return 1;
            struct cmsghdr *rights = CMSG_FIRSTHDR(&message);
            if (!rights || rights->cmsg_level != SOL_SOCKET || rights->cmsg_type != SCM_RIGHTS ||
                rights->cmsg_len != CMSG_LEN(count * sizeof(int)) ||
                CMSG_NXTHDR(&message, rights)) return 1;
            memcpy(fds, CMSG_DATA(rights), count * sizeof(int));
            // Failure is terminal. Exit closes remaining descriptors and
            // retires the slot, including a failed or unconfirmed command.
            int outcome = renderRequest(pool, fds, count);
            if (outcome != 0) {
                // A negative outcome has replaced the launch text with a
                // complete diagnostic. All other failures are just EOF.
                unsigned char rejected = 1;
                if (outcome < 0) send(STDIN_FILENO, &rejected, 1, 0);
                return 1;
            }
            for (unsigned i = 1; i < count; ++i)
                if (close(fds[i]) != 0) return 1;
            unsigned char accepted = 0;
            if (send(STDIN_FILENO, &accepted, 1, 0) != 1) return 1;
        }
    }
}

int main(int argc, const char *argv[]) {
    @autoreleasepool {
        FramePool pool = {0};
        if (argc == 2 && !strcmp(argv[1], "--nuis-fd-session-v1")) {
            pool.resident = YES;
            int result = runSession(&pool);
            return drainPool(&pool) ? result : 1;
        }
        receipt = stdout;
        return render(&pool, argc, argv, getenv("NUIS_PROVIDER_OUTPUT_FD"));
    }
}
