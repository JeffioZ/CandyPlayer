// Native macOS Metal (`CAMetalLayer` + `RGBA16Float` EDR) + zero-copy `IOSurface` (`GL_RGBA16F` -> `MTLTexture`)
// + `NSAppleEventManager` (`kAEOpenDocuments` / `kAEGetURL`) bridge for CandyPlayer.
//
// Targets macOS 13.0+ on both Apple Silicon (arm64) and Intel (x86_64) with zero third-party patches.

#import <AppKit/AppKit.h>
#import <CoreGraphics/CoreGraphics.h>
#import <CoreVideo/CoreVideo.h>
#import <Foundation/Foundation.h>
#import <IOSurface/IOSurface.h>
#import <Metal/Metal.h>
#import <OpenGL/CGLIOSurface.h>
#import <OpenGL/OpenGL.h>
#import <OpenGL/gl3.h>
#import <QuartzCore/CAMetalLayer.h>
#include <dlfcn.h>
#include <math.h>
#include <stdint.h>
#include <stdlib.h>
#include <string.h>

typedef struct {
    float x, y;
    float u, v;
    uint8_t r, g, b, a;
} CandyEguiVertex;

typedef struct {
    float clip_min_x, clip_min_y, clip_max_x, clip_max_y;
    uint64_t texture_id;
    uint32_t index_offset;
    uint32_t index_count;
} CandyDrawCall;

typedef struct {
    float screen_w;
    float screen_h;
    float luminance_scale;
    float _pad;
} CandyUiUniforms;

typedef struct {
    uint32_t mode; // 0 = SDR sRGB/P3, 1 = HDR ST.2084 PQ -> Extended Linear P3
    float sdr_ref_nits;
    float edr_headroom;
    float _pad;
} CandyVideoUniforms;

static NSString *const kCandyMetalShadersMSL =
    @"#include <metal_stdlib>\n"
    @"using namespace metal;\n"
    @"struct VideoUniforms {\n"
    @"    uint mode;\n"
    @"    float sdr_ref_nits;\n"
    @"    float edr_headroom;\n"
    @"    float _pad;\n"
    @"};\n"
    @"struct VideoOut {\n"
    @"    float4 pos [[position]];\n"
    @"    float2 uv;\n"
    @"};\n"
    @"vertex VideoOut candy_video_vs(uint vid [[vertex_id]]) {\n"
    @"    float2 positions[3] = {\n"
    @"        float2(-1.0, -1.0),\n"
    @"        float2( 3.0, -1.0),\n"
    @"        float2(-1.0,  3.0)\n"
    @"    };\n"
    @"    float2 uvs[3] = {\n"
    @"        float2(0.0, 1.0),\n"
    @"        float2(2.0, 1.0),\n"
    @"        float2(0.0, -1.0)\n"
    @"    };\n"
    @"    VideoOut out;\n"
    @"    out.pos = float4(positions[vid], 0.0, 1.0);\n"
    @"    out.uv = uvs[vid];\n"
    @"    return out;\n"
    @"}\n"
    @"static inline float3 srgb_to_linear3(float3 c) {\n"
    @"    float3 lo = c / 12.92;\n"
    @"    float3 hi = pow(max((c + 0.055) / 1.055, float3(0.0)), float3(2.4));\n"
    @"    return select(hi, lo, c <= 0.04045);\n"
    @"}\n"
    @"static inline float3 pq_to_linear_nits(float3 pq) {\n"
    @"    constexpr float m1 = 2610.0 / 16384.0;\n"
    @"    constexpr float m2 = (2523.0 / 4096.0) * 128.0;\n"
    @"    constexpr float c1 = 3424.0 / 4096.0;\n"
    @"    constexpr float c2 = (2413.0 / 4096.0) * 32.0;\n"
    @"    constexpr float c3 = (2392.0 / 4096.0) * 32.0;\n"
    @"    float3 p = pow(clamp(pq, 0.0, 1.0), float3(1.0 / m2));\n"
    @"    float3 num = max(p - c1, float3(0.0));\n"
    @"    float3 den = max(c2 - c3 * p, float3(1e-6));\n"
    @"    return pow(num / den, float3(1.0 / m1)) * 10000.0;\n"
    @"}\n"
    @"static inline float3 linear_srgb_to_p3(float3 c) {\n"
    @"    return float3(\n"
    @"        0.822462 * c.r + 0.177538 * c.g,\n"
    @"        0.033194 * c.r + 0.966806 * c.g,\n"
    @"        0.017083 * c.r + 0.072397 * c.g + 0.910520 * c.b\n"
    @"    );\n"
    @"}\n"
    @"fragment float4 candy_video_fs(\n"
    @"    VideoOut in [[stage_in]],\n"
    @"    texture2d<float> video_tex [[texture(0)]],\n"
    @"    sampler samp [[sampler(0)]],\n"
    @"    constant VideoUniforms &u [[buffer(0)]]\n"
    @") {\n"
    @"    float4 sample = video_tex.sample(samp, in.uv);\n"
    @"    if (u.mode == 1u) {\n"
    @"        float3 nits = pq_to_linear_nits(sample.rgb);\n"
    @"        float3 edr = nits / max(u.sdr_ref_nits, 80.0);\n"
    @"        edr = min(edr, float3(max(u.edr_headroom, 1.0)));\n"
    @"        return float4(edr, 1.0);\n"
    @"    } else {\n"
    @"        float3 lin = srgb_to_linear3(clamp(sample.rgb, 0.0, 1.0));\n"
    @"        return float4(lin, 1.0);\n"
    @"    }\n"
    @"}\n"
    @"struct UiUniforms {\n"
    @"    float screen_w;\n"
    @"    float screen_h;\n"
    @"    float luminance_scale;\n"
    @"    float _pad;\n"
    @"};\n"
    @"struct EguiVertexIn {\n"
    @"    packed_float2 pos;\n"
    @"    packed_float2 uv;\n"
    @"    uchar4 color;\n"
    @"};\n"
    @"struct EguiVertexOut {\n"
    @"    float4 pos [[position]];\n"
    @"    float2 uv;\n"
    @"    float4 color;\n"
    @"};\n"
    @"vertex EguiVertexOut candy_egui_vs(\n"
    @"    uint vid [[vertex_id]],\n"
    @"    const device EguiVertexIn *verts [[buffer(0)]],\n"
    @"    constant UiUniforms &u [[buffer(1)]]\n"
    @") {\n"
    @"    EguiVertexIn v = verts[vid];\n"
    @"    float x = (2.0 * v.pos.x / max(u.screen_w, 1.0)) - 1.0;\n"
    @"    float y = 1.0 - (2.0 * v.pos.y / max(u.screen_h, 1.0));\n"
    @"    EguiVertexOut out;\n"
    @"    out.pos = float4(x, y, 0.0, 1.0);\n"
    @"    out.uv = v.uv;\n"
    @"    out.color = float4(v.color) / 255.0;\n"
    @"    return out;\n"
    @"}\n"
    @"fragment float4 candy_egui_fs(\n"
    @"    EguiVertexOut in [[stage_in]],\n"
    @"    texture2d<float> tex [[texture(0)]],\n"
    @"    sampler samp [[sampler(0)]],\n"
    @"    constant UiUniforms &u [[buffer(0)]]\n"
    @") {\n"
    @"    float4 t = tex.sample(samp, in.uv);\n"
    @"    float4 srgb_premul = in.color * t;\n"
    @"    float a = clamp(srgb_premul.a, 0.0, 1.0);\n"
    @"    float3 unpremul = (a > 1e-5) ? clamp(srgb_premul.rgb / a, 0.0, 1.0) : float3(0.0);\n"
    @"    float3 lin_p3 = linear_srgb_to_p3(srgb_to_linear3(unpremul)) * u.luminance_scale;\n"
    @"    return float4(lin_p3 * a, a);\n"
    @"}\n";

// ============================================================================
// macOS AppleEvent Open URL / Finder Double-Click / Dock Drop Handler
// ============================================================================

typedef void (*CandyOpenUrlCallback)(const char *utf8_url);
static CandyOpenUrlCallback g_open_url_cb = NULL;

@interface CandyAppleEventHandler : NSObject
- (void)handleOpenDocuments:(NSAppleEventDescriptor *)event
             withReplyEvent:(NSAppleEventDescriptor *)replyEvent;
- (void)handleGetURL:(NSAppleEventDescriptor *)event
      withReplyEvent:(NSAppleEventDescriptor *)replyEvent;
@end

@implementation CandyAppleEventHandler
- (void)handleOpenDocuments:(NSAppleEventDescriptor *)event
             withReplyEvent:(NSAppleEventDescriptor *)replyEvent {
    (void)replyEvent;
    if (!g_open_url_cb) return;
    NSAppleEventDescriptor *list = [event paramDescriptorForKeyword:keyDirectObject];
    if (!list) return;
    NSInteger count = [list numberOfItems];
    if (count == 0) {
        NSString *s = [list stringValue];
        if (s.length > 0) g_open_url_cb([s UTF8String]);
        return;
    }
    for (NSInteger i = 1; i <= count; i++) {
        NSAppleEventDescriptor *item = [list descriptorAtIndex:i];
        NSAppleEventDescriptor *fileUrlDesc = [item coerceToDescriptorType:typeFileURL];
        NSString *urlStr = nil;
        if (fileUrlDesc && fileUrlDesc.data) {
            urlStr = [[NSString alloc] initWithData:fileUrlDesc.data encoding:NSUTF8StringEncoding];
        } else {
            urlStr = [item stringValue];
        }
        if (urlStr.length > 0) {
            g_open_url_cb([urlStr UTF8String]);
        }
    }
}

- (void)handleGetURL:(NSAppleEventDescriptor *)event
      withReplyEvent:(NSAppleEventDescriptor *)replyEvent {
    (void)replyEvent;
    if (!g_open_url_cb) return;
    NSString *urlStr = [[event paramDescriptorForKeyword:keyDirectObject] stringValue];
    if (urlStr.length > 0) {
        g_open_url_cb([urlStr UTF8String]);
    }
}

- (void)handleReopenApplication:(NSAppleEventDescriptor *)event
                 withReplyEvent:(NSAppleEventDescriptor *)replyEvent {
    (void)event;
    (void)replyEvent;
    [NSApp activateIgnoringOtherApps:YES];
    for (NSWindow *win in [NSApp windows]) {
        if ([win isMiniaturized]) {
            [win deminiaturize:nil];
        }
        if ([win alphaValue] < 0.05) {
            [win setAlphaValue:1.0];
            [win setHasShadow:YES];
        }
        [win makeKeyAndOrderFront:nil];
    }
}
@end

static CandyAppleEventHandler *g_ae_handler = nil;

void candy_macos_install_open_url_handler(CandyOpenUrlCallback cb) {
    @autoreleasepool {
        g_open_url_cb = cb;
        if (g_ae_handler != nil) return;
        g_ae_handler = [[CandyAppleEventHandler alloc] init];
        NSAppleEventManager *mgr = [NSAppleEventManager sharedAppleEventManager];
        [mgr setEventHandler:g_ae_handler
                 andSelector:@selector(handleOpenDocuments:withReplyEvent:)
               forEventClass:kCoreEventClass
                  andEventID:kAEOpenDocuments];
        [mgr setEventHandler:g_ae_handler
                 andSelector:@selector(handleGetURL:withReplyEvent:)
               forEventClass:kInternetEventClass
                  andEventID:kAEGetURL];
        [mgr setEventHandler:g_ae_handler
                 andSelector:@selector(handleReopenApplication:withReplyEvent:)
               forEventClass:kCoreEventClass
                  andEventID:kAEReopenApplication];
    }
}

// ============================================================================
// Native Metal + Offscreen CGL Zero-Copy IOSurface Bridge
// ============================================================================

@interface CandyMetalTextureEntry : NSObject
@property(nonatomic, strong) id<MTLTexture> texture;
@property(nonatomic, assign) uint32_t width;
@property(nonatomic, assign) uint32_t height;
@end

@implementation CandyMetalTextureEntry
@end

@interface CandyMetalBridge : NSObject
@property(nonatomic, strong) id<MTLDevice> device;
@property(nonatomic, strong) id<MTLCommandQueue> queue;
@property(nonatomic, strong) CAMetalLayer *metalLayer;
@property(nonatomic, strong) id<MTLRenderPipelineState> videoPipeline;
@property(nonatomic, strong) id<MTLRenderPipelineState> eguiPipeline;
@property(nonatomic, strong) id<MTLSamplerState> linearSampler;
@property(nonatomic, strong) NSMutableDictionary<NSNumber *, CandyMetalTextureEntry *> *textures;
@property(nonatomic, assign) uint32_t width;
@property(nonatomic, assign) uint32_t height;
@property(nonatomic, assign) BOOL edrEnabled;
@property(nonatomic, assign) BOOL videoHasFrame;
@property(nonatomic, weak) NSView *hostView;
@property(nonatomic, assign) BOOL transparentMode;

// Offscreen CGL 3.2 Core + zero-copy IOSurface (GL_RGBA16F <-> MTLPixelFormatRGBA16Float)
@property(nonatomic, assign) CGLContextObj cglCtx;
@property(nonatomic, assign) void *glLib;
@property(nonatomic, assign) IOSurfaceRef videoSurface;
@property(nonatomic, assign) GLuint videoGlTex;
@property(nonatomic, assign) GLuint videoGlFbo;
@property(nonatomic, assign) uint32_t videoW;
@property(nonatomic, assign) uint32_t videoH;
@property(nonatomic, strong) id<MTLTexture> videoMtlTex;
@end

@implementation CandyMetalBridge

- (BOOL)ensureVideoSurfaceWidth:(uint32_t)w height:(uint32_t)h {
    if (w == 0 || h == 0 || !self.cglCtx) return NO;
    if (self.videoSurface && self.videoW == w && self.videoH == h && self.videoMtlTex != nil) {
        return YES;
    }

    CGLSetCurrentContext(self.cglCtx);
    if (self.videoGlFbo) {
        glDeleteFramebuffers(1, &_videoGlFbo);
        _videoGlFbo = 0;
    }
    if (self.videoGlTex) {
        glDeleteTextures(1, &_videoGlTex);
        _videoGlTex = 0;
    }
    self.videoMtlTex = nil;
    if (self.videoSurface) {
        CFRelease(self.videoSurface);
        self.videoSurface = NULL;
    }

    size_t bpe = 8; // 4 x float16 (RGBA16F)
    size_t bytesPerRow = ((size_t)w * bpe + 63u) & ~63u;
    size_t allocSize = bytesPerRow * (size_t)h;
    NSDictionary *props = @{
        (__bridge NSString *)kIOSurfaceWidth : @(w),
        (__bridge NSString *)kIOSurfaceHeight : @(h),
        (__bridge NSString *)kIOSurfaceBytesPerElement : @(bpe),
        (__bridge NSString *)kIOSurfaceBytesPerRow : @(bytesPerRow),
        (__bridge NSString *)kIOSurfaceAllocSize : @(allocSize),
        (__bridge NSString *)kIOSurfacePixelFormat : @(kCVPixelFormatType_64RGBAHalf),
    };
    IOSurfaceRef surf = IOSurfaceCreate((__bridge CFDictionaryRef)props);
    if (!surf) return NO;

    GLuint tex = 0;
    glGenTextures(1, &tex);
    glBindTexture(GL_TEXTURE_RECTANGLE, tex);
    glTexParameteri(GL_TEXTURE_RECTANGLE, GL_TEXTURE_MIN_FILTER, GL_LINEAR);
    glTexParameteri(GL_TEXTURE_RECTANGLE, GL_TEXTURE_MAG_FILTER, GL_LINEAR);
    glTexParameteri(GL_TEXTURE_RECTANGLE, GL_TEXTURE_WRAP_S, GL_CLAMP_TO_EDGE);
    glTexParameteri(GL_TEXTURE_RECTANGLE, GL_TEXTURE_WRAP_T, GL_CLAMP_TO_EDGE);
    CGLError cglErr = CGLTexImageIOSurface2D(
        self.cglCtx,
        GL_TEXTURE_RECTANGLE,
        GL_RGBA16F,
        (GLsizei)w,
        (GLsizei)h,
        GL_RGBA,
        GL_HALF_FLOAT,
        surf,
        0
    );
    glBindTexture(GL_TEXTURE_RECTANGLE, 0);
    if (cglErr != kCGLNoError) {
        glDeleteTextures(1, &tex);
        CFRelease(surf);
        return NO;
    }

    GLuint fbo = 0;
    glGenFramebuffers(1, &fbo);
    glBindFramebuffer(GL_FRAMEBUFFER, fbo);
    glFramebufferTexture2D(GL_FRAMEBUFFER, GL_COLOR_ATTACHMENT0, GL_TEXTURE_RECTANGLE, tex, 0);
    GLenum status = glCheckFramebufferStatus(GL_FRAMEBUFFER);
    glBindFramebuffer(GL_FRAMEBUFFER, 0);
    if (status != GL_FRAMEBUFFER_COMPLETE) {
        glDeleteFramebuffers(1, &fbo);
        glDeleteTextures(1, &tex);
        CFRelease(surf);
        return NO;
    }

    MTLTextureDescriptor *desc =
        [MTLTextureDescriptor texture2DDescriptorWithPixelFormat:MTLPixelFormatRGBA16Float
                                                           width:w
                                                          height:h
                                                       mipmapped:NO];
    desc.usage = MTLTextureUsageShaderRead;
    desc.storageMode = self.device.hasUnifiedMemory ? MTLStorageModeShared : MTLStorageModeManaged;
    id<MTLTexture> mtlTex = [self.device newTextureWithDescriptor:desc iosurface:surf plane:0];
    if (!mtlTex) {
        glDeleteFramebuffers(1, &fbo);
        glDeleteTextures(1, &tex);
        CFRelease(surf);
        return NO;
    }

    self.videoSurface = surf;
    self.videoGlTex = tex;
    self.videoGlFbo = fbo;
    self.videoW = w;
    self.videoH = h;
    self.videoMtlTex = mtlTex;
    self.videoHasFrame = NO;
    return YES;
}

- (void)destroyResources {
    if (self.cglCtx) {
        CGLSetCurrentContext(self.cglCtx);
        if (self.videoGlFbo) {
            glDeleteFramebuffers(1, &_videoGlFbo);
            _videoGlFbo = 0;
        }
        if (self.videoGlTex) {
            glDeleteTextures(1, &_videoGlTex);
            _videoGlTex = 0;
        }
        CGLSetCurrentContext(NULL);
        CGLDestroyContext(self.cglCtx);
        self.cglCtx = NULL;
    }
    self.videoMtlTex = nil;
    if (self.videoSurface) {
        CFRelease(self.videoSurface);
        self.videoSurface = NULL;
    }
    if (self.glLib) {
        dlclose(self.glLib);
        self.glLib = NULL;
    }
    [self.textures removeAllObjects];
}

@end

void *candy_macos_metal_create(void *ns_view_ptr, uint32_t width, uint32_t height, float scale) {
    @autoreleasepool {
        NSView *view = (__bridge NSView *)ns_view_ptr;
        if (!view) return NULL;

        id<MTLDevice> device = MTLCreateSystemDefaultDevice();
        if (!device) return NULL;
        id<MTLCommandQueue> queue = [device newCommandQueue];
        if (!queue) return NULL;

        NSError *err = nil;
        id<MTLLibrary> lib = [device newLibraryWithSource:kCandyMetalShadersMSL
                                                  options:nil
                                                    error:&err];
        if (!lib) {
            NSLog(@"CandyPlayer Metal shader compile error: %@", err);
            return NULL;
        }

        // 1. Video quad pipeline (opaque write into RGBA16Float EDR layer)
        MTLRenderPipelineDescriptor *vidDesc = [[MTLRenderPipelineDescriptor alloc] init];
        vidDesc.vertexFunction = [lib newFunctionWithName:@"candy_video_vs"];
        vidDesc.fragmentFunction = [lib newFunctionWithName:@"candy_video_fs"];
        vidDesc.colorAttachments[0].pixelFormat = MTLPixelFormatRGBA16Float;
        id<MTLRenderPipelineState> videoPipeline =
            [device newRenderPipelineStateWithDescriptor:vidDesc error:&err];
        if (!videoPipeline) {
            NSLog(@"CandyPlayer Metal video pipeline error: %@", err);
            return NULL;
        }

        // 2. egui UI overlay pipeline (premultiplied alpha blend directly in linear Display P3)
        MTLRenderPipelineDescriptor *uiDesc = [[MTLRenderPipelineDescriptor alloc] init];
        uiDesc.vertexFunction = [lib newFunctionWithName:@"candy_egui_vs"];
        uiDesc.fragmentFunction = [lib newFunctionWithName:@"candy_egui_fs"];
        MTLRenderPipelineColorAttachmentDescriptor *att = uiDesc.colorAttachments[0];
        att.pixelFormat = MTLPixelFormatRGBA16Float;
        att.blendingEnabled = YES;
        att.rgbBlendOperation = MTLBlendOperationAdd;
        att.alphaBlendOperation = MTLBlendOperationAdd;
        att.sourceRGBBlendFactor = MTLBlendFactorOne;
        att.destinationRGBBlendFactor = MTLBlendFactorOneMinusSourceAlpha;
        att.sourceAlphaBlendFactor = MTLBlendFactorOne;
        att.destinationAlphaBlendFactor = MTLBlendFactorOneMinusSourceAlpha;
        id<MTLRenderPipelineState> eguiPipeline =
            [device newRenderPipelineStateWithDescriptor:uiDesc error:&err];
        if (!eguiPipeline) {
            NSLog(@"CandyPlayer Metal egui pipeline error: %@", err);
            return NULL;
        }

        MTLSamplerDescriptor *sampDesc = [[MTLSamplerDescriptor alloc] init];
        sampDesc.minFilter = MTLSamplerMinMagFilterLinear;
        sampDesc.magFilter = MTLSamplerMinMagFilterLinear;
        sampDesc.sAddressMode = MTLSamplerAddressModeClampToEdge;
        sampDesc.tAddressMode = MTLSamplerAddressModeClampToEdge;
        id<MTLSamplerState> sampler = [device newSamplerStateWithDescriptor:sampDesc];
        if (!sampler) return NULL;

        // 3. Configure native CAMetalLayer directly on winit's NSView (single-window, zero child NSWindow!)
        CAMetalLayer *layer = [CAMetalLayer layer];
        layer.device = device;
        layer.pixelFormat = MTLPixelFormatRGBA16Float;
        CGColorSpaceRef cs = CGColorSpaceCreateWithName(kCGColorSpaceExtendedLinearDisplayP3);
        if (!cs) cs = CGColorSpaceCreateWithName(kCGColorSpaceExtendedLinearSRGB);
        if (cs) {
            layer.colorspace = cs;
            CGColorSpaceRelease(cs);
        }
        layer.wantsExtendedDynamicRangeContent = NO;
        layer.framebufferOnly = YES;
        layer.opaque = YES;
        layer.displaySyncEnabled = YES;
        layer.maximumDrawableCount = 3;
        layer.contentsScale = (scale >= 1.0f) ? scale : 2.0f;
        layer.drawableSize = CGSizeMake(width > 0 ? width : 1, height > 0 ? height : 1);
        layer.frame = view.bounds;
        layer.autoresizingMask = kCALayerWidthSizable | kCALayerHeightSizable;

        [view setLayer:layer];
        [view setWantsLayer:YES];

        // 4. Create offscreen CGL 3.2 Core context for libmpv zero-copy IOSurface rendering
        CGLPixelFormatAttribute hwAttribs[] = {
            kCGLPFAOpenGLProfile, (CGLPixelFormatAttribute)kCGLOGLPVersion_3_2_Core,
            kCGLPFAAccelerated,
            kCGLPFAAllowOfflineRenderers,
            (CGLPixelFormatAttribute)0
        };
        CGLPixelFormatAttribute swAttribs[] = {
            kCGLPFAOpenGLProfile, (CGLPixelFormatAttribute)kCGLOGLPVersion_3_2_Core,
            kCGLPFARendererID, (CGLPixelFormatAttribute)kCGLRendererGenericFloatID,
            (CGLPixelFormatAttribute)0
        };
        CGLPixelFormatObj pix = NULL;
        GLint npix = 0;
        if (CGLChoosePixelFormat(hwAttribs, &pix, &npix) != kCGLNoError || !pix) {
            CGLChoosePixelFormat(swAttribs, &pix, &npix);
        }
        CGLContextObj cglCtx = NULL;
        if (pix) {
            CGLCreateContext(pix, NULL, &cglCtx);
            CGLDestroyPixelFormat(pix);
        }
        void *glLib = dlopen("/System/Library/Frameworks/OpenGL.framework/OpenGL", RTLD_LAZY);

        CandyMetalBridge *bridge = [[CandyMetalBridge alloc] init];
        bridge.device = device;
        bridge.queue = queue;
        bridge.metalLayer = layer;
        bridge.hostView = view;
        bridge.transparentMode = NO;
        bridge.videoPipeline = videoPipeline;
        bridge.eguiPipeline = eguiPipeline;
        bridge.linearSampler = sampler;
        bridge.textures = [NSMutableDictionary dictionary];
        bridge.width = width > 0 ? width : 1;
        bridge.height = height > 0 ? height : 1;
        bridge.cglCtx = cglCtx;
        bridge.glLib = glLib;

        return (__bridge_retained void *)bridge;
    }
}

void candy_macos_metal_destroy(void *bridge_ptr) {
    if (!bridge_ptr) return;
    @autoreleasepool {
        CandyMetalBridge *bridge = (__bridge_transfer CandyMetalBridge *)bridge_ptr;
        [bridge destroyResources];
    }
}

void candy_macos_metal_device_name(void *bridge_ptr, char *buf, size_t buf_len) {
    if (!bridge_ptr || !buf || buf_len == 0) return;
    @autoreleasepool {
        CandyMetalBridge *bridge = (__bridge CandyMetalBridge *)bridge_ptr;
        const char *name = bridge.device.name.UTF8String;
        if (!name) name = "Apple Metal GPU";
        strlcpy(buf, name, buf_len);
    }
}

void candy_macos_metal_resize(void *bridge_ptr, uint32_t width, uint32_t height, float scale) {
    if (!bridge_ptr) return;
    @autoreleasepool {
        CandyMetalBridge *bridge = (__bridge CandyMetalBridge *)bridge_ptr;
        uint32_t w = width > 0 ? width : 1;
        uint32_t h = height > 0 ? height : 1;
        bridge.width = w;
        bridge.height = h;
        bridge.metalLayer.contentsScale = (scale >= 1.0f) ? scale : 2.0f;
        bridge.metalLayer.drawableSize = CGSizeMake(w, h);
    }
}

void candy_macos_metal_set_transparent(void *bridge_ptr, int enabled) {
    if (!bridge_ptr) return;
    @autoreleasepool {
        CandyMetalBridge *bridge = (__bridge CandyMetalBridge *)bridge_ptr;
        BOOL want = enabled ? YES : NO;
        if (bridge.transparentMode == want) return;
        bridge.transparentMode = want;
        bridge.metalLayer.opaque = !want;
        NSWindow *win = bridge.hostView.window;
        if (win) {
            [win setOpaque:!want];
            [win setHasShadow:!want];
            if (want) {
                [win setBackgroundColor:[NSColor clearColor]];
            } else {
                [win setBackgroundColor:[NSColor colorWithSRGBRed:10.0 / 255.0
                                                            green:12.0 / 255.0
                                                             blue:16.0 / 255.0
                                                            alpha:1.0]];
            }
            [[win standardWindowButton:NSWindowCloseButton] setHidden:want];
            [[win standardWindowButton:NSWindowMiniaturizeButton] setHidden:want];
            [[win standardWindowButton:NSWindowZoomButton] setHidden:want];
            [win invalidateShadow];
        }
    }
}

void candy_macos_metal_set_edr(void *bridge_ptr, int enabled) {
    if (!bridge_ptr) return;
    @autoreleasepool {
        CandyMetalBridge *bridge = (__bridge CandyMetalBridge *)bridge_ptr;
        BOOL want = enabled ? YES : NO;
        if (bridge.edrEnabled != want) {
            bridge.edrEnabled = want;
            bridge.metalLayer.wantsExtendedDynamicRangeContent = want;
        }
    }
}

void *candy_macos_metal_get_gl_proc(void *bridge_ptr, const char *name) {
    if (!bridge_ptr || !name) return NULL;
    CandyMetalBridge *bridge = (__bridge CandyMetalBridge *)bridge_ptr;
    if (!bridge.glLib) return NULL;
    return dlsym(bridge.glLib, name);
}

int candy_macos_metal_make_gl_current(void *bridge_ptr) {
    if (!bridge_ptr) return 0;
    CandyMetalBridge *bridge = (__bridge CandyMetalBridge *)bridge_ptr;
    if (!bridge.cglCtx) return 0;
    return CGLSetCurrentContext(bridge.cglCtx) == kCGLNoError ? 1 : 0;
}

int candy_macos_metal_begin_gl_video(void *bridge_ptr, int32_t *out_fbo, int32_t *out_w, int32_t *out_h) {
    if (!bridge_ptr || !out_fbo || !out_w || !out_h) return 0;
    @autoreleasepool {
        CandyMetalBridge *bridge = (__bridge CandyMetalBridge *)bridge_ptr;
        if (![bridge ensureVideoSurfaceWidth:bridge.width height:bridge.height]) {
            return 0;
        }
        CGLSetCurrentContext(bridge.cglCtx);
        glBindFramebuffer(GL_FRAMEBUFFER, bridge.videoGlFbo);
        *out_fbo = (int32_t)bridge.videoGlFbo;
        *out_w = (int32_t)bridge.videoW;
        *out_h = (int32_t)bridge.videoH;
        return 1;
    }
}

void candy_macos_metal_end_gl_video(void *bridge_ptr, int drew_frame) {
    if (!bridge_ptr) return;
    CandyMetalBridge *bridge = (__bridge CandyMetalBridge *)bridge_ptr;
    if (bridge.cglCtx) {
        CGLSetCurrentContext(bridge.cglCtx);
        glBindFramebuffer(GL_FRAMEBUFFER, 0);
        glFlush();
    }
    if (drew_frame) {
        bridge.videoHasFrame = YES;
    }
}

void candy_macos_metal_clear_video_flag(void *bridge_ptr) {
    if (!bridge_ptr) return;
    CandyMetalBridge *bridge = (__bridge CandyMetalBridge *)bridge_ptr;
    bridge.videoHasFrame = NO;
}

void candy_macos_metal_upload_texture(
    void *bridge_ptr,
    uint64_t tex_id,
    uint32_t full_w,
    uint32_t full_h,
    uint32_t sub_x,
    uint32_t sub_y,
    uint32_t sub_w,
    uint32_t sub_h,
    const uint8_t *rgba_bytes
) {
    if (!bridge_ptr || !rgba_bytes || sub_w == 0 || sub_h == 0) return;
    @autoreleasepool {
        CandyMetalBridge *bridge = (__bridge CandyMetalBridge *)bridge_ptr;
        NSNumber *key = @(tex_id);
        CandyMetalTextureEntry *entry = bridge.textures[key];
        BOOL need_new = (entry == nil) ||
                        (sub_x == 0 && sub_y == 0 && full_w == sub_w && full_h == sub_h &&
                         (entry.width != full_w || entry.height != full_h));
        if (need_new) {
            uint32_t w = full_w > 0 ? full_w : sub_w;
            uint32_t h = full_h > 0 ? full_h : sub_h;
            MTLTextureDescriptor *desc =
                [MTLTextureDescriptor texture2DDescriptorWithPixelFormat:MTLPixelFormatRGBA8Unorm
                                                                   width:w
                                                                  height:h
                                                               mipmapped:NO];
            desc.usage = MTLTextureUsageShaderRead;
            desc.storageMode =
                bridge.device.hasUnifiedMemory ? MTLStorageModeShared : MTLStorageModeManaged;
            id<MTLTexture> tex = [bridge.device newTextureWithDescriptor:desc];
            if (!tex) return;
            entry = [[CandyMetalTextureEntry alloc] init];
            entry.texture = tex;
            entry.width = w;
            entry.height = h;
            bridge.textures[key] = entry;
        }
        if (sub_x + sub_w > entry.width || sub_y + sub_h > entry.height) return;
        MTLRegion region = MTLRegionMake2D(sub_x, sub_y, sub_w, sub_h);
        [entry.texture replaceRegion:region
                         mipmapLevel:0
                           withBytes:rgba_bytes
                         bytesPerRow:(NSUInteger)sub_w * 4u];
    }
}

void candy_macos_metal_free_texture(void *bridge_ptr, uint64_t tex_id) {
    if (!bridge_ptr) return;
    @autoreleasepool {
        CandyMetalBridge *bridge = (__bridge CandyMetalBridge *)bridge_ptr;
        [bridge.textures removeObjectForKey:@(tex_id)];
    }
}

int candy_macos_metal_present(
    void *bridge_ptr,
    float clear_r,
    float clear_g,
    float clear_b,
    float clear_a,
    float pixels_per_point,
    int draw_video,
    int video_is_hdr_pq,
    float edr_headroom,
    float ui_luminance_scale,
    const CandyEguiVertex *vertices,
    uint32_t vertex_count,
    const uint32_t *indices,
    uint32_t index_count,
    const CandyDrawCall *draws,
    uint32_t draw_count
) {
    if (!bridge_ptr) return 0;
    @autoreleasepool {
        CandyMetalBridge *bridge = (__bridge CandyMetalBridge *)bridge_ptr;
        id<CAMetalDrawable> drawable = [bridge.metalLayer nextDrawable];
        if (!drawable) return 1; // minimized / occluded — skip frame cleanly

        id<MTLCommandBuffer> cmdBuf = [bridge.queue commandBuffer];
        if (!cmdBuf) return 0;

        MTLRenderPassDescriptor *rpd = [MTLRenderPassDescriptor renderPassDescriptor];
        rpd.colorAttachments[0].texture = drawable.texture;
        rpd.colorAttachments[0].loadAction = MTLLoadActionClear;
        rpd.colorAttachments[0].storeAction = MTLStoreActionStore;
        // `CAMetalLayer` uses `kCGColorSpaceExtendedLinearDisplayP3` (`RGBA16Float`), so sRGB clear
        // bytes (`l0_stage` `#090b0f`) MUST be converted to linear Display P3 (premultiplied by alpha)
        // to avoid flashing bright slate-gray `#353A44` during track switches and initial frames.
        double ca = clear_a < 0.0f ? 0.0 : (clear_a > 1.0f ? 1.0 : (double)clear_a);
        double cr = clear_r < 0.0f ? 0.0 : (double)clear_r;
        double cg = clear_g < 0.0f ? 0.0 : (double)clear_g;
        double cb = clear_b < 0.0f ? 0.0 : (double)clear_b;
        double lr = cr <= 0.04045 ? (cr / 12.92) : pow((cr + 0.055) / 1.055, 2.4);
        double lg = cg <= 0.04045 ? (cg / 12.92) : pow((cg + 0.055) / 1.055, 2.4);
        double lb = cb <= 0.04045 ? (cb / 12.92) : pow((cb + 0.055) / 1.055, 2.4);
        double p3_r = (0.822462 * lr + 0.177538 * lg) * ca;
        double p3_g = (0.033194 * lr + 0.966806 * lg) * ca;
        double p3_b = (0.017083 * lr + 0.072397 * lg + 0.910520 * lb) * ca;
        rpd.colorAttachments[0].clearColor = MTLClearColorMake(p3_r, p3_g, p3_b, ca);

        id<MTLRenderCommandEncoder> enc = [cmdBuf renderCommandEncoderWithDescriptor:rpd];
        if (!enc) return 0;

        NSUInteger fbW = drawable.texture.width;
        NSUInteger fbH = drawable.texture.height;
        MTLViewport vp = {0.0, 0.0, (double)fbW, (double)fbH, 0.0, 1.0};
        [enc setViewport:vp];

        // Pass 1: Zero-copy IOSurface video quad (HDR PQ -> Extended Linear P3 or SDR P3)
        if (draw_video && bridge.videoHasFrame && bridge.videoMtlTex != nil) {
            CandyVideoUniforms vu;
            vu.mode = video_is_hdr_pq ? 1u : 0u;
            vu.sdr_ref_nits = 203.0f;
            vu.edr_headroom = edr_headroom > 1.0f ? edr_headroom : 1.0f;
            vu._pad = 0.0f;
            [enc setRenderPipelineState:bridge.videoPipeline];
            [enc setFragmentTexture:bridge.videoMtlTex atIndex:0];
            [enc setFragmentSamplerState:bridge.linearSampler atIndex:0];
            [enc setFragmentBytes:&vu length:sizeof(vu) atIndex:0];
            [enc drawPrimitives:MTLPrimitiveTypeTriangle vertexStart:0 vertexCount:3];
        }

        // Pass 2: egui UI overlay in the exact same Metal render pass
        if (draw_count > 0 && vertex_count > 0 && index_count > 0 && vertices && indices && draws) {
            MTLResourceOptions bufOpts = bridge.device.hasUnifiedMemory
                                             ? MTLResourceStorageModeShared
                                             : MTLResourceStorageModeManaged;
            id<MTLBuffer> vbuf = [bridge.device newBufferWithBytes:vertices
                                                            length:(NSUInteger)vertex_count * sizeof(CandyEguiVertex)
                                                           options:bufOpts];
            id<MTLBuffer> ibuf = [bridge.device newBufferWithBytes:indices
                                                            length:(NSUInteger)index_count * sizeof(uint32_t)
                                                           options:bufOpts];
            if (vbuf && ibuf) {
                float ppp = pixels_per_point > 0.0f ? pixels_per_point : 1.0f;
                CandyUiUniforms uu;
                uu.screen_w = (float)fbW / ppp;
                uu.screen_h = (float)fbH / ppp;
                uu.luminance_scale = ui_luminance_scale > 0.1f ? ui_luminance_scale : 1.0f;
                uu._pad = 0.0f;

                [enc setRenderPipelineState:bridge.eguiPipeline];
                [enc setVertexBuffer:vbuf offset:0 atIndex:0];
                [enc setVertexBytes:&uu length:sizeof(uu) atIndex:1];
                [enc setFragmentSamplerState:bridge.linearSampler atIndex:0];
                [enc setFragmentBytes:&uu length:sizeof(uu) atIndex:0];

                for (uint32_t i = 0; i < draw_count; i++) {
                    CandyDrawCall dc = draws[i];
                    if (dc.index_count == 0) continue;
                    CandyMetalTextureEntry *texEntry = bridge.textures[@(dc.texture_id)];
                    if (!texEntry || !texEntry.texture) continue;

                    float fmin_x = fminf(fmaxf(floorf(dc.clip_min_x * ppp), 0.0f), (float)fbW);
                    float fmin_y = fminf(fmaxf(floorf(dc.clip_min_y * ppp), 0.0f), (float)fbH);
                    float fmax_x = fminf(fmaxf(ceilf(dc.clip_max_x * ppp), 0.0f), (float)fbW);
                    float fmax_y = fminf(fmaxf(ceilf(dc.clip_max_y * ppp), 0.0f), (float)fbH);
                    if (!(fmax_x > fmin_x && fmax_y > fmin_y)) continue;

                    MTLScissorRect sc = {
                        (NSUInteger)fmin_x,
                        (NSUInteger)fmin_y,
                        (NSUInteger)(fmax_x - fmin_x),
                        (NSUInteger)(fmax_y - fmin_y)
                    };
                    [enc setScissorRect:sc];
                    [enc setFragmentTexture:texEntry.texture atIndex:0];
                    [enc drawIndexedPrimitives:MTLPrimitiveTypeTriangle
                                    indexCount:dc.index_count
                                     indexType:MTLIndexTypeUInt32
                                   indexBuffer:ibuf
                             indexBufferOffset:(NSUInteger)dc.index_offset * sizeof(uint32_t)];
                }
            }
        }

        [enc endEncoding];
        [cmdBuf presentDrawable:drawable];
        [cmdBuf commit];
        return 1;
    }
}
