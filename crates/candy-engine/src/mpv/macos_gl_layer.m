// macOS CAOpenGLLayer render host for `libmpv` (`vo=libmpv` + OpenGL Render API).
// Works identically across media-kit libmpv (0.36+) and Homebrew libmpv (0.38+) on arm64 & x86_64,
// with zero-copy VideoToolbox hardware decoding (`videotoolbox-gl`).

#import <AppKit/AppKit.h>
#import <CoreFoundation/CoreFoundation.h>
#import <OpenGL/OpenGL.h>
#import <OpenGL/gl3.h>
#import <QuartzCore/QuartzCore.h>
#import <dispatch/dispatch.h>

#include <dlfcn.h>
#include <math.h>
#include <stdatomic.h>
#include <stdint.h>

enum {
    CANDY_MPV_RENDER_PARAM_INVALID = 0,
    CANDY_MPV_RENDER_PARAM_API_TYPE = 1,
    CANDY_MPV_RENDER_PARAM_OPENGL_INIT_PARAMS = 2,
    CANDY_MPV_RENDER_PARAM_OPENGL_FBO = 3,
    CANDY_MPV_RENDER_PARAM_FLIP_Y = 4,
    CANDY_MPV_RENDER_PARAM_DEPTH = 5,
    CANDY_MPV_RENDER_PARAM_BLOCK_FOR_TARGET_TIME = 12,
    CANDY_MPV_RENDER_PARAM_SKIP_RENDERING = 13,
};

static const uint64_t CANDY_MPV_RENDER_UPDATE_FRAME = 1ULL << 0;

typedef void *(*candy_mpv_get_proc_address_fn)(void *ctx, const char *name);
typedef void (*candy_mpv_render_update_fn)(void *cb_ctx);

typedef struct {
    candy_mpv_get_proc_address_fn get_proc_address;
    void *get_proc_address_ctx;
} candy_mpv_opengl_init_params;

typedef struct {
    int fbo;
    int w;
    int h;
    int internal_format;
} candy_mpv_opengl_fbo;

typedef struct {
    int type;
    void *data;
} candy_mpv_render_param;

typedef struct {
    int (*create)(void **res, void *mpv, candy_mpv_render_param *params);
    void (*set_update_callback)(void *ctx, candy_mpv_render_update_fn cb, void *cb_ctx);
    uint64_t (*update)(void *ctx);
    int (*render)(void *ctx, candy_mpv_render_param *params);
    void (*report_swap)(void *ctx);
    void (*free_ctx)(void *ctx);
} candy_mpv_render_api;

static void *candy_get_gl_proc_address(void *ctx, const char *name) {
    (void)ctx;
    if (!name) {
        return NULL;
    }
    static void *gl_handle = NULL;
    static dispatch_once_t once;
    dispatch_once(&once, ^{
        gl_handle = dlopen(
            "/System/Library/Frameworks/OpenGL.framework/OpenGL",
            RTLD_LAZY | RTLD_LOCAL
        );
        if (!gl_handle) {
            gl_handle = dlopen(
                "/System/Library/Frameworks/OpenGL.framework/Versions/Current/OpenGL",
                RTLD_LAZY | RTLD_LOCAL
            );
        }
    });
    if (gl_handle) {
        void *sym = dlsym(gl_handle, name);
        if (sym) {
            return sym;
        }
    }
    return dlsym(RTLD_DEFAULT, name);
}

static CGLPixelFormatObj candy_choose_pixel_format(void) {
    const CGLPixelFormatAttribute candidate_0[] = {
        kCGLPFAOpenGLProfile, (CGLPixelFormatAttribute)kCGLOGLPVersion_3_2_Core,
        kCGLPFAAccelerated,
        kCGLPFADoubleBuffer,
        kCGLPFAAllowOfflineRenderers,
        kCGLPFASupportsAutomaticGraphicsSwitching,
        0
    };
    const CGLPixelFormatAttribute candidate_1[] = {
        kCGLPFAOpenGLProfile, (CGLPixelFormatAttribute)kCGLOGLPVersion_3_2_Core,
        kCGLPFAAccelerated,
        kCGLPFADoubleBuffer,
        kCGLPFAAllowOfflineRenderers,
        0
    };
    const CGLPixelFormatAttribute candidate_2[] = {
        kCGLPFAOpenGLProfile, (CGLPixelFormatAttribute)kCGLOGLPVersion_3_2_Core,
        kCGLPFAAccelerated,
        kCGLPFADoubleBuffer,
        0
    };
    const CGLPixelFormatAttribute candidate_3[] = {
        kCGLPFAOpenGLProfile, (CGLPixelFormatAttribute)kCGLOGLPVersion_Legacy,
        kCGLPFAAccelerated,
        kCGLPFADoubleBuffer,
        0
    };
    // Software renderer fallback (allows headless macOS CI VMs without hardware GPU to initialize)
    const CGLPixelFormatAttribute candidate_4[] = {
        kCGLPFAOpenGLProfile, (CGLPixelFormatAttribute)kCGLOGLPVersion_3_2_Core,
        kCGLPFARendererID, (CGLPixelFormatAttribute)kCGLRendererGenericFloatID,
        kCGLPFADoubleBuffer,
        0
    };
    const CGLPixelFormatAttribute candidate_5[] = {
        kCGLPFAOpenGLProfile, (CGLPixelFormatAttribute)kCGLOGLPVersion_Legacy,
        kCGLPFARendererID, (CGLPixelFormatAttribute)kCGLRendererGenericFloatID,
        kCGLPFADoubleBuffer,
        0
    };

    const CGLPixelFormatAttribute *candidates[] = {
        candidate_0,
        candidate_1,
        candidate_2,
        candidate_3,
        candidate_4,
        candidate_5,
    };

    for (size_t i = 0; i < sizeof(candidates) / sizeof(candidates[0]); ++i) {
        CGLPixelFormatObj pix = NULL;
        GLint npix = 0;
        CGLError err = CGLChoosePixelFormat(candidates[i], &pix, &npix);
        if (err == kCGLNoError && pix != NULL) {
            return pix;
        }
        if (pix != NULL) {
            CGLReleasePixelFormat(pix);
        }
    }
    return NULL;
}

@class CandyMpvGLLayer;

@interface CandyMpvGlState : NSObject {
@public
    candy_mpv_render_api api;
    void *render_ctx;
    CGLPixelFormatObj pixel_format;
    CGLContextObj cgl_context;
    int buffer_depth;
    NSRecursiveLock *display_lock;
    dispatch_queue_t render_queue;
    _Atomic int uninited;
    _Atomic int needs_flip;
    _Atomic int force_draw;
    _Atomic int update_scheduled;
    _Atomic int last_draw_w;
    _Atomic int last_draw_h;
    __weak NSView *host_view;
    CandyMpvGLLayer *layer;
}
@end

@implementation CandyMpvGlState

- (instancetype)init {
    self = [super init];
    if (self) {
        buffer_depth = 8;
        display_lock = [[NSRecursiveLock alloc] init];
        dispatch_queue_attr_t attr = dispatch_queue_attr_make_with_qos_class(
            DISPATCH_QUEUE_SERIAL,
            QOS_CLASS_USER_INTERACTIVE,
            0
        );
        render_queue = dispatch_queue_create("com.candyfamily.candyplayer.mpvgl", attr);
        atomic_init(&uninited, 0);
        atomic_init(&needs_flip, 0);
        atomic_init(&force_draw, 0);
        atomic_init(&update_scheduled, 0);
        atomic_init(&last_draw_w, 0);
        atomic_init(&last_draw_h, 0);
    }
    return self;
}

- (void)dealloc {
    if (cgl_context != NULL) {
        CGLReleaseContext(cgl_context);
        cgl_context = NULL;
    }
    if (pixel_format != NULL) {
        CGLReleasePixelFormat(pixel_format);
        pixel_format = NULL;
    }
}

@end

@interface CandyMpvGLLayer : CAOpenGLLayer
@property (nonatomic, strong) CandyMpvGlState *glState;
- (instancetype)initWithGlState:(CandyMpvGlState *)state;
@end

@implementation CandyMpvGLLayer

- (instancetype)initWithGlState:(CandyMpvGlState *)state {
    self = [super init];
    if (self) {
        _glState = state;
        self.autoresizingMask = kCALayerWidthSizable | kCALayerHeightSizable;
        self.asynchronous = NO;
        self.opaque = YES;
        self.contentsGravity = kCAGravityResize;
        CGColorRef black = CGColorCreateGenericRGB(0.0, 0.0, 0.0, 1.0);
        if (black) {
            self.backgroundColor = black;
            CGColorRelease(black);
        }
    }
    return self;
}

- (instancetype)initWithLayer:(id)layer {
    self = [super initWithLayer:layer];
    if (self && [layer isKindOfClass:[CandyMpvGLLayer class]]) {
        CandyMpvGLLayer *prev = (CandyMpvGLLayer *)layer;
        _glState = prev.glState;
        self.autoresizingMask = prev.autoresizingMask;
        self.asynchronous = prev.asynchronous;
        self.opaque = prev.opaque;
        self.contentsGravity = prev.contentsGravity;
        self.backgroundColor = prev.backgroundColor;
    }
    return self;
}

- (CGLPixelFormatObj)copyCGLPixelFormatForDisplayMask:(uint32_t)mask {
    (void)mask;
    CandyMpvGlState *st = self.glState;
    if (st && st->pixel_format) {
        return CGLRetainPixelFormat(st->pixel_format);
    }
    return [super copyCGLPixelFormatForDisplayMask:mask];
}

- (CGLContextObj)copyCGLContextForPixelFormat:(CGLPixelFormatObj)pf {
    CandyMpvGlState *st = self.glState;
    if (st && st->cgl_context) {
        return CGLRetainContext(st->cgl_context);
    }
    return [super copyCGLContextForPixelFormat:pf];
}

- (BOOL)canDrawInCGLContext:(CGLContextObj)ctx
                pixelFormat:(CGLPixelFormatObj)pf
               forLayerTime:(CFTimeInterval)t
                displayTime:(const CVTimeStamp *)ts {
    (void)ctx;
    (void)pf;
    (void)t;
    (void)ts;
    CandyMpvGlState *st = self.glState;
    if (!st || atomic_load(&st->uninited) || !st->render_ctx) {
        return NO;
    }

    if (atomic_load(&st->force_draw) != 0) {
        return YES;
    }

    CGFloat scale = self.contentsScale > 0.0 ? self.contentsScale : 1.0;
    int cur_w = (int)llround(self.bounds.size.width * scale);
    int cur_h = (int)llround(self.bounds.size.height * scale);
    if (cur_w > 0 && cur_h > 0
        && (cur_w != atomic_load(&st->last_draw_w)
            || cur_h != atomic_load(&st->last_draw_h))) {
        return YES;
    }

    uint64_t flags = st->api.update(st->render_ctx);
    return (flags & CANDY_MPV_RENDER_UPDATE_FRAME) != 0;
}

- (void)drawInCGLContext:(CGLContextObj)ctx
             pixelFormat:(CGLPixelFormatObj)pf
            forLayerTime:(CFTimeInterval)t
             displayTime:(const CVTimeStamp *)ts {
    (void)ctx;
    (void)pf;
    (void)t;
    (void)ts;
    CandyMpvGlState *st = self.glState;
    if (!st || atomic_load(&st->uninited) || !st->render_ctx) {
        glClearColor(0.0f, 0.0f, 0.0f, 1.0f);
        glClear(GL_COLOR_BUFFER_BIT);
        glFlush();
        return;
    }

    atomic_store(&st->needs_flip, 0);
    atomic_store(&st->force_draw, 0);

    GLint fbo = 0;
    glGetIntegerv(GL_DRAW_FRAMEBUFFER_BINDING, &fbo);
    GLint dims[4] = {0, 0, 0, 0};
    glGetIntegerv(GL_VIEWPORT, dims);

    int w = (int)dims[2];
    int h = (int)dims[3];
    if (w <= 0 || h <= 0) {
        CGFloat scale = self.contentsScale > 0.0 ? self.contentsScale : 1.0;
        w = (int)llround(self.bounds.size.width * scale);
        h = (int)llround(self.bounds.size.height * scale);
    }

    if (w > 0 && h > 0) {
        atomic_store(&st->last_draw_w, w);
        atomic_store(&st->last_draw_h, h);

        candy_mpv_opengl_fbo fbo_param = {
            .fbo = (int)fbo,
            .w = w,
            .h = h,
            .internal_format = 0,
        };
        int flip_y = 1;
        int depth = st->buffer_depth;
        candy_mpv_render_param params[] = {
            { CANDY_MPV_RENDER_PARAM_OPENGL_FBO, &fbo_param },
            { CANDY_MPV_RENDER_PARAM_FLIP_Y, &flip_y },
            { CANDY_MPV_RENDER_PARAM_DEPTH, &depth },
            { CANDY_MPV_RENDER_PARAM_INVALID, NULL },
        };
        st->api.render(st->render_ctx, params);
        while (glGetError() != GL_NO_ERROR) {}
        glFlush();
        if (st->api.report_swap) {
            st->api.report_swap(st->render_ctx);
        }
        return;
    } else {
        int skip = 1;
        int block = 0;
        candy_mpv_render_param skip_params[] = {
            { CANDY_MPV_RENDER_PARAM_SKIP_RENDERING, &skip },
            { CANDY_MPV_RENDER_PARAM_BLOCK_FOR_TARGET_TIME, &block },
            { CANDY_MPV_RENDER_PARAM_INVALID, NULL },
        };
        st->api.render(st->render_ctx, skip_params);
        glClearColor(0.0f, 0.0f, 0.0f, 1.0f);
        glClear(GL_COLOR_BUFFER_BIT);
    }
    glFlush();
}

- (void)display {
    CandyMpvGlState *st = self.glState;
    if (!st || atomic_load(&st->uninited)) {
        return;
    }

    [st->display_lock lock];
    if (atomic_load(&st->uninited)) {
        [st->display_lock unlock];
        return;
    }

    BOOL is_update = atomic_load(&st->needs_flip) != 0;
    if ([NSThread isMainThread]) {
        [super display];
    } else {
        // Explicit transaction is required off the main thread on modern macOS CoreAnimation.
        [CATransaction begin];
        [super display];
        [CATransaction commit];
    }
    [CATransaction flush];

    // If AppKit/CoreAnimation skipped drawInCGLContext: (hidden underlay, minimized, or other Space),
    // still advance libmpv's frame queue with SKIP_RENDERING so A/V clock and telemetry never stall.
    if (is_update && atomic_load(&st->needs_flip) != 0 && !atomic_load(&st->uninited) && st->render_ctx) {
        atomic_store(&st->needs_flip, 0);
        CGLLockContext(st->cgl_context);
        CGLSetCurrentContext(st->cgl_context);
        if ((st->api.update(st->render_ctx) & CANDY_MPV_RENDER_UPDATE_FRAME) != 0) {
            int skip = 1;
            int block = 0;
            candy_mpv_render_param params[] = {
                { CANDY_MPV_RENDER_PARAM_SKIP_RENDERING, &skip },
                { CANDY_MPV_RENDER_PARAM_BLOCK_FOR_TARGET_TIME, &block },
                { CANDY_MPV_RENDER_PARAM_INVALID, NULL },
            };
            st->api.render(st->render_ctx, params);
        }
        CGLSetCurrentContext(NULL);
        CGLUnlockContext(st->cgl_context);
    }
    [st->display_lock unlock];
}

@end

static void candy_mpv_update_callback(void *cb_ctx) {
    CandyMpvGlState *st = (__bridge CandyMpvGlState *)cb_ctx;
    if (!st || atomic_load(&st->uninited)) {
        return;
    }
    atomic_store(&st->needs_flip, 1);
    if (atomic_exchange(&st->update_scheduled, 1) == 0) {
        CandyMpvGlState *strongState = st;
        dispatch_async(strongState->render_queue, ^{
            @autoreleasepool {
                atomic_store(&strongState->update_scheduled, 0);
                if (atomic_load(&strongState->uninited)) {
                    return;
                }
                [strongState->display_lock lock];
                CandyMpvGLLayer *layer = strongState->layer;
                [strongState->display_lock unlock];
                if (layer && !atomic_load(&strongState->uninited)) {
                    [layer display];
                }
            }
        });
    }
}

static void candy_attach_layer_on_main(CandyMpvGlState *st, NSView *view) {
    if (!st || atomic_load(&st->uninited) || !view) {
        return;
    }
    [st->display_lock lock];
    if (atomic_load(&st->uninited)) {
        [st->display_lock unlock];
        return;
    }
    CandyMpvGLLayer *layer = st->layer;
    if (!layer) {
        [st->display_lock unlock];
        return;
    }
    st->host_view = view;
    [st->display_lock unlock];

    CGFloat scale = view.window ? view.window.backingScaleFactor : 0.0;
    if (scale <= 0.0) {
        NSScreen *mainScreen = [NSScreen mainScreen];
        scale = mainScreen ? mainScreen.backingScaleFactor : 2.0;
    }
    layer.contentsScale = scale;
    layer.frame = view.bounds;

    // AppKit layer-hosting contract: assign layer BEFORE enabling wantsLayer.
    [view setWantsLayer:NO];
    [view setLayer:layer];
    [view setWantsLayer:YES];
    [view setWantsBestResolutionOpenGLSurface:YES];

    atomic_store(&st->force_draw, 1);
    [layer setNeedsDisplay];
}

void *candy_macos_gl_create(
    void *mpv_handle,
    const candy_mpv_render_api *api,
    intptr_t ns_view_raw,
    int *out_error_code
) {
    @autoreleasepool {
        if (out_error_code) {
            *out_error_code = 0;
        }
        if (!mpv_handle || !api || !api->create || !api->set_update_callback
            || !api->update || !api->render || !api->free_ctx) {
            if (out_error_code) {
                *out_error_code = -1000;
            }
            return NULL;
        }

        CGLPixelFormatObj pix = candy_choose_pixel_format();
        if (!pix) {
            if (out_error_code) {
                *out_error_code = -1001;
            }
            return NULL;
        }

        CGLContextObj ctx = NULL;
        CGLError cgl_err = CGLCreateContext(pix, NULL, &ctx);
        if (cgl_err != kCGLNoError || !ctx) {
            CGLReleasePixelFormat(pix);
            if (out_error_code) {
                *out_error_code = -1002;
            }
            return NULL;
        }

        GLint swap_interval = 1;
        CGLSetParameter(ctx, kCGLCPSwapInterval, &swap_interval);

        CGLLockContext(ctx);
        CGLSetCurrentContext(ctx);

        candy_mpv_opengl_init_params gl_init = {
            .get_proc_address = candy_get_gl_proc_address,
            .get_proc_address_ctx = NULL,
        };
        char api_type[] = "opengl";
        candy_mpv_render_param params[] = {
            { CANDY_MPV_RENDER_PARAM_API_TYPE, api_type },
            { CANDY_MPV_RENDER_PARAM_OPENGL_INIT_PARAMS, &gl_init },
            { CANDY_MPV_RENDER_PARAM_INVALID, NULL },
        };
        void *render_ctx = NULL;
        int rc = api->create(&render_ctx, mpv_handle, params);

        CGLSetCurrentContext(NULL);
        CGLUnlockContext(ctx);

        if (rc < 0 || !render_ctx) {
            CGLReleaseContext(ctx);
            CGLReleasePixelFormat(pix);
            if (out_error_code) {
                *out_error_code = rc;
            }
            return NULL;
        }

        CandyMpvGlState *st = [[CandyMpvGlState alloc] init];
        st->api = *api;
        st->render_ctx = render_ctx;
        st->pixel_format = pix;
        st->cgl_context = ctx;
        st->layer = [[CandyMpvGLLayer alloc] initWithGlState:st];

        api->set_update_callback(render_ctx, candy_mpv_update_callback, (__bridge void *)st);

        if (ns_view_raw != 0) {
            NSView *strongView = (__bridge NSView *)(void *)ns_view_raw;
            if ([NSThread isMainThread]) {
                candy_attach_layer_on_main(st, strongView);
            } else {
                CandyMpvGlState *strongState = st;
                dispatch_async(dispatch_get_main_queue(), ^{
                    candy_attach_layer_on_main(strongState, strongView);
                });
            }
        }

        return (void *)CFBridgingRetain(st);
    }
}

void candy_macos_gl_attach_view(void *host, intptr_t ns_view_raw) {
    @autoreleasepool {
        if (!host || ns_view_raw == 0) {
            return;
        }
        CandyMpvGlState *st = (__bridge CandyMpvGlState *)host;
        if (atomic_load(&st->uninited)) {
            return;
        }
        NSView *strongView = (__bridge NSView *)(void *)ns_view_raw;
        if ([NSThread isMainThread]) {
            candy_attach_layer_on_main(st, strongView);
        } else {
            CandyMpvGlState *strongState = st;
            dispatch_async(dispatch_get_main_queue(), ^{
                candy_attach_layer_on_main(strongState, strongView);
            });
        }
    }
}

void candy_macos_gl_destroy(void *host) {
    @autoreleasepool {
        if (!host) {
            return;
        }
        CandyMpvGlState *st = (CandyMpvGlState *)CFBridgingRelease(host);
        atomic_store(&st->uninited, 1);

        if (st->render_ctx && st->api.set_update_callback) {
            st->api.set_update_callback(st->render_ctx, NULL, NULL);
        }

        // Wait for any in-flight render task on render_queue to observe uninited=1 and finish.
        if (st->render_queue) {
            dispatch_sync(st->render_queue, ^{});
        }

        [st->display_lock lock];
        if (st->render_ctx && st->cgl_context) {
            CGLLockContext(st->cgl_context);
            CGLSetCurrentContext(st->cgl_context);
            st->api.free_ctx(st->render_ctx);
            st->render_ctx = NULL;
            CGLSetCurrentContext(NULL);
            CGLUnlockContext(st->cgl_context);
        }
        CandyMpvGLLayer *layer = st->layer;
        st->layer = nil;
        NSView *view = st->host_view;
        st->host_view = nil;
        [st->display_lock unlock];

        if (view && layer) {
            void (^detachBlock)(void) = ^{
                if (view.layer == layer) {
                    [view setLayer:nil];
                }
            };
            if ([NSThread isMainThread]) {
                detachBlock();
            } else {
                dispatch_async(dispatch_get_main_queue(), detachBlock);
            }
        }
    }
}
