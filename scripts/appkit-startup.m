#import <AppKit/AppKit.h>
#include <time.h>
#include <stdio.h>

static double milliseconds(void) {
    return clock_gettime_nsec_np(CLOCK_UPTIME_RAW) / 1e6;
}

int main(void) {
    @autoreleasepool {
        double start = milliseconds();
        [NSApplication sharedApplication];
        double application = milliseconds();
        NSWindow *window = [[NSWindow alloc]
            initWithContentRect:NSMakeRect(0, 0, 480, 300)
                      styleMask:NSWindowStyleMaskTitled | NSWindowStyleMaskClosable |
                                NSWindowStyleMaskResizable | NSWindowStyleMaskMiniaturizable
                        backing:NSBackingStoreBuffered defer:NO];
        double created = milliseconds();
        if (!window) return 1;
        printf("shared_application_ms=%.3f window_init_ms=%.3f\n", application - start, created - application);
    }
    return 0;
}
