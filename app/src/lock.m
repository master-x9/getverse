#import <Cocoa/Cocoa.h>
#import <dlfcn.h>

// Only the transparent, image-only panel can ever appear at the lock screen.
@interface VerseLyricPanel : NSPanel
@end
@implementation VerseLyricPanel
- (BOOL)canBecomeKeyWindow { return NO; }
- (BOOL)canBecomeMainWindow { return NO; }
@end

static NSMutableDictionary<NSNumber *, VerseLyricPanel *> *panels;
static NSString *displays;
static bool asleep, inactive;
static double nextRead;
static int state;

void verse_hide_lyrics(void) {
    for (VerseLyricPanel *p in panels.allValues) {
        [p orderOut:nil];
        [p close];
    }
    [panels removeAllObjects];
}

static void monitor(void) {
    if (panels) return;
    panels = [NSMutableDictionary dictionary];
    NSOperationQueue *queue = NSOperationQueue.mainQueue;
    NSNotificationCenter *ws = NSWorkspace.sharedWorkspace.notificationCenter;
    for (NSString *event in @[NSWorkspaceScreensDidSleepNotification, NSWorkspaceScreensDidWakeNotification,
                              NSWorkspaceSessionDidResignActiveNotification, NSWorkspaceSessionDidBecomeActiveNotification]) {
        [ws addObserverForName:event object:nil queue:queue usingBlock:^(NSNotification *n) {
            if ([n.name isEqual:NSWorkspaceScreensDidSleepNotification]) asleep = true;
            if ([n.name isEqual:NSWorkspaceScreensDidWakeNotification]) asleep = false;
            if ([n.name isEqual:NSWorkspaceSessionDidResignActiveNotification]) inactive = true;
            if ([n.name isEqual:NSWorkspaceSessionDidBecomeActiveNotification]) inactive = false;
            nextRead = 0;
            if (asleep || inactive) verse_hide_lyrics();
        }];
    }
    [NSNotificationCenter.defaultCenter addObserverForName:NSApplicationDidChangeScreenParametersNotification
        object:nil queue:queue usingBlock:^(NSNotification * _Nonnull __unused n) {
            displays = nil;
            verse_hide_lyrics();
        }];
    for (NSString *event in @[@"com.apple.screenIsLocked", @"com.apple.screenIsUnlocked"]) {
        [NSDistributedNotificationCenter.defaultCenter addObserverForName:event object:nil queue:queue
            usingBlock:^(NSNotification *n) {
                nextRead = 0;
                if ([n.name isEqual:@"com.apple.screenIsUnlocked"]) verse_hide_lyrics();
            }];
    }
}

// A notification only invalidates the sample. Confirm the actual session before displaying.
int verse_session(void) {
    monitor();
    if (asleep || inactive) return -1;
    double now = NSProcessInfo.processInfo.systemUptime;
    if (now >= nextRead) {
        NSDictionary *session = CFBridgingRelease(CGSessionCopyCurrentDictionary());
        state = !session || ![session[(__bridge NSString *)kCGSessionOnConsoleKey] boolValue]
            ? -1 : [session[@"CGSSessionScreenIsLocked"] boolValue];
        nextRead = now + 0.35;
        if (state != 1 && panels.count) verse_hide_lyrics();
    }
    return state;
}

static NSNumber *number(NSScreen *screen) {
    return screen.deviceDescription[@"NSScreenNumber"];
}

const char *verse_displays(void) {
    monitor();
    if (!displays) {
        NSMutableArray *list = [NSMutableArray array];
        for (NSScreen *screen in NSScreen.screens) {
            NSNumber *ident = number(screen);
            CFUUIDRef uuid = CGDisplayCreateUUIDFromDisplayID(ident.unsignedIntValue);
            NSString *key = uuid ? CFBridgingRelease(CFUUIDCreateString(NULL, uuid)) : ident.stringValue;
            if (uuid) CFRelease(uuid);
            NSSize size = screen.frame.size;
            [list addObject:@{@"id":ident, @"key":key, @"name":screen.localizedName,
                              @"w":@(size.width), @"h":@(size.height)}];
        }
        NSData *data = [NSJSONSerialization dataWithJSONObject:list options:0 error:nil];
        displays = [[NSString alloc] initWithData:data encoding:NSUTF8StringEncoding];
    }
    return displays.UTF8String ?: "[]";
}

// macOS puts the lock screen in a separate Space. Only attach our own panel,
// with the ordinary AppKit behavior as a fallback if SkyLight changes.
static void attachPanel(VerseLyricPanel *panel) {
    static int32_t connection;
    static uint64_t space;
    static void (*attach)(int32_t, uint64_t, CFArrayRef, int);
    static dispatch_once_t once;
    dispatch_once(&once, ^{
        void *lib = dlopen("/System/Library/PrivateFrameworks/SkyLight.framework/SkyLight", RTLD_LOCAL | RTLD_LAZY);
        if (!lib) return;
        int32_t (*current)(void) = dlsym(lib, "SLSMainConnectionID");
        uint64_t (*create)(int32_t, int, CFDictionaryRef) = dlsym(lib, "SLSSpaceCreate");
        void (*level)(int32_t, uint64_t, int) = dlsym(lib, "SLSSpaceSetAbsoluteLevel");
        void (*show)(int32_t, CFArrayRef) = dlsym(lib, "SLSShowSpaces");
        attach = dlsym(lib, "SLSSpaceAddWindowsAndRemoveFromSpaces");
        if (!current || !create || !level || !show || !attach) return;
        connection = current();
        if (!connection) return;
        space = create(connection, 1, NULL);
        if (!space) return;
        level(connection, space, 400);
        show(connection, (__bridge CFArrayRef)@[@(space)]);
    });
    if (space && panel.windowNumber > 0)
        attach(connection, space, (__bridge CFArrayRef)@[@(panel.windowNumber)], 7);
}

static VerseLyricPanel *newPanel(NSScreen *screen, CGFloat aspect) {
    NSRect bounds = screen.frame;
    CGFloat height = floor(bounds.size.height * 0.48);
    CGFloat width = MIN(floor(height * aspect), bounds.size.width);
    NSRect frame = NSMakeRect(floor(NSMidX(bounds) - width * 0.5),
                              floor(NSMinY(bounds) + bounds.size.height * 0.22), width, height);
    VerseLyricPanel *p = [[VerseLyricPanel alloc] initWithContentRect:frame
        styleMask:NSWindowStyleMaskBorderless | NSWindowStyleMaskNonactivatingPanel
        backing:NSBackingStoreBuffered defer:NO];
    p.releasedWhenClosed = NO;
    p.opaque = NO;
    p.backgroundColor = NSColor.clearColor;
    p.hasShadow = NO;
    p.ignoresMouseEvents = YES;
    p.hidesOnDeactivate = NO;
    p.canHide = NO;
    p.canBecomeVisibleWithoutLogin = YES;
    p.excludedFromWindowsMenu = YES;
    p.animationBehavior = NSWindowAnimationBehaviorNone;
    p.collectionBehavior = NSWindowCollectionBehaviorCanJoinAllSpaces | NSWindowCollectionBehaviorStationary |
                           NSWindowCollectionBehaviorIgnoresCycle | NSWindowCollectionBehaviorFullScreenAuxiliary;
    p.level = CGWindowLevelForKey(kCGScreenSaverWindowLevelKey);
    NSImageView *image = [[NSImageView alloc] initWithFrame:NSMakeRect(0, 0, width, height)];
    image.imageScaling = NSImageScaleProportionallyUpOrDown;
    p.contentView = image;
    attachPanel(p);
    return p;
}

void verse_lock_frame(uint32_t display, const unsigned char *rgba, uint32_t width, uint32_t height) {
    if (verse_session() != 1 || !rgba || !width || !height || width > 8192 || height > 8192) return;
    VerseLyricPanel *p = panels[@(display)];
    if (!p) {
        for (NSScreen *screen in NSScreen.screens) {
            if (number(screen).unsignedIntValue == display) {
                p = newPanel(screen, (CGFloat)width / height);
                panels[@(display)] = p;
                break;
            }
        }
        if (!p) return;
    }
    CFDataRef data = CFDataCreate(NULL, rgba, (CFIndex)width * height * 4);
    CGDataProviderRef provider = CGDataProviderCreateWithCFData(data);
    CFRelease(data);
    CGColorSpaceRef rgb = CGColorSpaceCreateWithName(kCGColorSpaceSRGB);
    CGImageRef image = CGImageCreate(width, height, 8, 32, width * 4, rgb,
        (CGBitmapInfo)kCGImageAlphaPremultipliedLast, provider, NULL, false, kCGRenderingIntentDefault);
    CGColorSpaceRelease(rgb);
    CGDataProviderRelease(provider);
    if (!image) { [p orderOut:nil]; return; }
    [(NSImageView *)p.contentView setImage:[[NSImage alloc] initWithCGImage:image size:p.frame.size]];
    CGImageRelease(image);
    if (!p.visible) [p orderFrontRegardless];
}
