#import <AppKit/AppKit.h>
#import <ApplicationServices/ApplicationServices.h>
#import <objc/runtime.h>

@interface ACAKeyboardInvalidation : NSObject
@property(atomic) BOOL invalidated;
@end
@implementation ACAKeyboardInvalidation
@end

typedef struct {
    pid_t pid;
    AXUIElementRef window;
    AXUIElementRef element;
    AXObserverRef observer;
    CFTypeRef activationObserver;
    CFTypeRef sleepObserver;
    CFTypeRef sessionObserver;
    CFTypeRef invalidation;
} ACATarget;

static CFTypeRef attribute(AXUIElementRef element, CFStringRef name) {
    CFTypeRef value = NULL;
    if (AXUIElementCopyAttributeValue(element, name, &value) != kAXErrorSuccess) return NULL;
    return value;
}

void aca_keyboard_target_free(void *raw) {
    ACATarget *target = raw;
    if (!target) return;
    if (target->observer) {
        CFRunLoopRemoveSource(CFRunLoopGetMain(), AXObserverGetRunLoopSource(target->observer), kCFRunLoopCommonModes);
        CFRelease(target->observer);
    }
    for (id token in @[target->activationObserver ? (__bridge id)target->activationObserver : NSNull.null,
                       target->sleepObserver ? (__bridge id)target->sleepObserver : NSNull.null,
                       target->sessionObserver ? (__bridge id)target->sessionObserver : NSNull.null]) {
        if (token != NSNull.null) [NSWorkspace.sharedWorkspace.notificationCenter removeObserver:token];
    }
    if (target->invalidation) CFRelease(target->invalidation);
    if (target->activationObserver) CFRelease(target->activationObserver);
    if (target->sleepObserver) CFRelease(target->sleepObserver);
    if (target->sessionObserver) CFRelease(target->sessionObserver);
    if (target->window) CFRelease(target->window);
    if (target->element) CFRelease(target->element);
    free(target);
}

static pid_t previous_app = 0;
static id activation_token = nil;

// Remember the last app other than ACA, so the keyboard can be opened from
// ACA's own window and still type where the person was working.
void aca_keyboard_track_apps(void) {
    if (activation_token) return;
    NSRunningApplication *front = NSWorkspace.sharedWorkspace.frontmostApplication;
    if (front && front.processIdentifier != getpid()) previous_app = front.processIdentifier;
    activation_token = [NSWorkspace.sharedWorkspace.notificationCenter
        addObserverForName:NSWorkspaceDidActivateApplicationNotification object:nil queue:nil
                usingBlock:^(NSNotification *note) {
        NSRunningApplication *app = note.userInfo[NSWorkspaceApplicationKey];
        if (app.processIdentifier != getpid()) previous_app = app.processIdentifier;
    }];
}

/// Bring back the app used before ACA. False when there is none.
bool aca_keyboard_activate_previous(void) {
    NSRunningApplication *app = previous_app ? [NSRunningApplication runningApplicationWithProcessIdentifier:previous_app] : nil;
    if (!app || app.terminated) return false;
    return [app activateWithOptions:0];
}

// The destination is the app in front, whatever has focus inside it: many
// apps (browsers, Electron) expose no text field to Accessibility, which
// used to stop the keyboard from opening at all. Password fields are refused.
static ACATarget *capture_identity(void) {
    if (!AXIsProcessTrusted()) return NULL;
    NSRunningApplication *front = NSWorkspace.sharedWorkspace.frontmostApplication;
    if (!front || front.processIdentifier == getpid()) return NULL;
    ACATarget *target = calloc(1, sizeof(ACATarget));
    target->pid = front.processIdentifier;
    AXUIElementRef app = AXUIElementCreateApplication(front.processIdentifier);
    AXUIElementSetMessagingTimeout(app, 0.08);
    target->element = (AXUIElementRef)attribute(app, kAXFocusedUIElementAttribute);
    CFRelease(app);
    if (target->element) {
        AXUIElementSetMessagingTimeout(target->element, 0.08);
        CFTypeRef subrole = attribute(target->element, kAXSubroleAttribute);
        bool secure = subrole && CFEqual(subrole, CFSTR("AXSecureTextField"));
        if (subrole) CFRelease(subrole);
        if (secure) {
            aca_keyboard_target_free(target);
            return NULL;
        }
    }
    return target;
}

void *aca_keyboard_target_capture(void) {
    ACATarget *target = capture_identity();
    if (!target) return NULL;
    ACAKeyboardInvalidation *status = [ACAKeyboardInvalidation new];
    target->invalidation = CFBridgingRetain(status);
    NSNotificationCenter *center = NSWorkspace.sharedWorkspace.notificationCenter;
    pid_t pid = target->pid;
    target->activationObserver = CFBridgingRetain([center addObserverForName:NSWorkspaceDidActivateApplicationNotification object:nil queue:nil usingBlock:^(NSNotification *note) {
        NSRunningApplication *app = note.userInfo[NSWorkspaceApplicationKey];
        if (app.processIdentifier != pid) status.invalidated = YES;
    }]);
    target->sleepObserver = CFBridgingRetain([center addObserverForName:NSWorkspaceWillSleepNotification object:nil queue:nil usingBlock:^(NSNotification *note) {
        (void)note; status.invalidated = YES;
    }]);
    target->sessionObserver = CFBridgingRetain([center addObserverForName:NSWorkspaceSessionDidResignActiveNotification object:nil queue:nil usingBlock:^(NSNotification *note) {
        (void)note; status.invalidated = YES;
    }]);
    return target;
}

// Valid while the same app stays in front. Checked every poll, so it makes
// no Accessibility calls (those can take up to 80 ms each).
bool aca_keyboard_target_valid(void *raw) {
    ACATarget *target = raw;
    if (!target || ((__bridge ACAKeyboardInvalidation *)target->invalidation).invalidated) return false;
    NSRunningApplication *front = NSWorkspace.sharedWorkspace.frontmostApplication;
    return front && front.processIdentifier == target->pid;
}

bool aca_keyboard_target_send(void *raw, const uint16_t *text, size_t length, uint16_t key) {
    ACATarget *target = raw;
    if (!aca_keyboard_target_valid(target)) return false;
    CGEventRef down = CGEventCreateKeyboardEvent(NULL, key, true);
    CGEventRef up = CGEventCreateKeyboardEvent(NULL, key, false);
    if (!down || !up) {
        if (down) CFRelease(down);
        if (up) CFRelease(up);
        return false;
    }
    CGEventSetFlags(down, 0);
    CGEventSetFlags(up, 0);
    if (length) {
        CGEventKeyboardSetUnicodeString(down, length, text);
        CGEventKeyboardSetUnicodeString(up, length, text);
    }
    // Posting has no delivery acknowledgment. Never retry an ambiguous result.
    CGEventPostToPid(target->pid, down);
    CGEventPostToPid(target->pid, up);
    CFRelease(down);
    CFRelease(up);
    return true;
}

static IMP originalCanBecomeKey;
static IMP originalCanBecomeMain;
static BOOL is_keyboard_panel(NSWindow *window) {
    return [window.title isEqualToString:@"ACA keyboard"] || [window.title isEqualToString:@"ACA keyboard experiment"];
}
static BOOL keyboard_can_become_key(id window, SEL selector) {
    return is_keyboard_panel(window) ? NO : ((BOOL (*)(id, SEL))originalCanBecomeKey)(window, selector);
}
static BOOL keyboard_can_become_main(id window, SEL selector) {
    return is_keyboard_panel(window) ? NO : ((BOOL (*)(id, SEL))originalCanBecomeMain)(window, selector);
}
bool aca_keyboard_panel_prepare(const char *title) {
    NSString *name = [NSString stringWithUTF8String:title];
    for (NSWindow *window in NSApp.windows) {
        if (![window.title isEqualToString:name] || ![window isKindOfClass:NSPanel.class]) continue;
        if (!originalCanBecomeKey) {
            Class panel = object_getClass(window);
            originalCanBecomeKey = class_getMethodImplementation(panel, @selector(canBecomeKeyWindow));
            originalCanBecomeMain = class_getMethodImplementation(panel, @selector(canBecomeMainWindow));
            class_replaceMethod(panel, @selector(canBecomeKeyWindow), (IMP)keyboard_can_become_key, "c@:");
            class_replaceMethod(panel, @selector(canBecomeMainWindow), (IMP)keyboard_can_become_main, "c@:");
        }
        ((NSPanel *)window).becomesKeyOnlyIfNeeded = YES;
        ((NSPanel *)window).hidesOnDeactivate = NO;
        return YES;
    }
    return NO;
}

const char *aca_keyboard_qa_data_root(void) {
    NSBundle *bundle = NSBundle.mainBundle;
    if (![bundle.bundleIdentifier containsString:@".verification."]) return NULL;
    NSString *root = [bundle objectForInfoDictionaryKey:@"ACAIsolatedDataRoot"];
    return root.length ? root.UTF8String : "";
}

void aca_keyboard_pointer(double *x, double *y) {
    CGEventRef event = CGEventCreate(NULL);
    CGPoint point = event ? CGEventGetLocation(event) : CGPointZero;
    if (event) CFRelease(event);
    *x = point.x;
    *y = point.y;
}

void aca_keyboard_panel_move(const char *title, double x, double y) {
    NSString *name = [NSString stringWithUTF8String:title];
    for (NSWindow *window in NSApp.windows) {
        if ([window.title isEqualToString:name] && [window isKindOfClass:NSPanel.class]) {
            CGFloat top = NSScreen.screens.firstObject.frame.size.height;
            [window setFrameTopLeftPoint:NSMakePoint(x, top - y)];
            return;
        }
    }
}

// While ACA's keyboard is open it has the keyboard focus: the physical
// arrows, Return/Enter and Esc drive it instead of the app behind it, and a
// click outside closes it. Other keys pass through untouched.
static CFMachPortRef key_tap = NULL;
static bool capturing = false;
static int key_queue[64];
static int key_head = 0, key_tail = 0;
static id click_monitor = nil;
static bool clicked_outside = false;

static CGEventRef key_tap_callback(CGEventTapProxy proxy, CGEventType type, CGEventRef event, void *context) {
    (void)proxy; (void)context;
    if (type == kCGEventTapDisabledByTimeout || type == kCGEventTapDisabledByUserInput) {
        if (key_tap && capturing) CGEventTapEnable(key_tap, true);
        return event;
    }
    if (!capturing || (type != kCGEventKeyDown && type != kCGEventKeyUp)) return event;
    if (CGEventGetIntegerValueField(event, kCGEventSourceUnixProcessID) == getpid()) return event;
    if (CGEventGetFlags(event) & (kCGEventFlagMaskCommand | kCGEventFlagMaskControl | kCGEventFlagMaskAlternate)) return event;
    int code = (int)CGEventGetIntegerValueField(event, kCGKeyboardEventKeycode);
    switch (code) {
        case 123: case 124: case 125: case 126: case 36: case 76: case 53: break;
        default: return event;
    }
    if (type == kCGEventKeyDown && (key_tail + 1) % 64 != key_head) {
        key_queue[key_tail] = code;
        key_tail = (key_tail + 1) % 64;
    }
    return NULL;
}

bool aca_keyboard_capture_keys(bool on) {
    if (!on) {
        capturing = false;
        if (key_tap) CGEventTapEnable(key_tap, false);
        if (click_monitor) { [NSEvent removeMonitor:click_monitor]; click_monitor = nil; }
        key_head = key_tail = 0;
        clicked_outside = false;
        return true;
    }
    if (!key_tap) {
        CGEventMask mask = CGEventMaskBit(kCGEventKeyDown) | CGEventMaskBit(kCGEventKeyUp);
        key_tap = CGEventTapCreate(kCGSessionEventTap, kCGHeadInsertEventTap, kCGEventTapOptionDefault, mask, key_tap_callback, NULL);
        if (!key_tap) return false;
        CFRunLoopSourceRef source = CFMachPortCreateRunLoopSource(NULL, key_tap, 0);
        CFRunLoopAddSource(CFRunLoopGetMain(), source, kCFRunLoopCommonModes);
        CFRelease(source);
    }
    key_head = key_tail = 0;
    clicked_outside = false;
    capturing = true;
    CGEventTapEnable(key_tap, true);
    if (!click_monitor) {
        // Global monitors only see clicks that go to other apps.
        click_monitor = [NSEvent addGlobalMonitorForEventsMatchingMask:NSEventMaskLeftMouseDown | NSEventMaskRightMouseDown
                                                               handler:^(NSEvent *event) { (void)event; clicked_outside = true; }];
    }
    return true;
}

/// Next captured key code, or -1.
int aca_keyboard_next_key(void) {
    if (key_head == key_tail) return -1;
    int code = key_queue[key_head];
    key_head = (key_head + 1) % 64;
    return code;
}

bool aca_keyboard_take_outside_click(void) {
    bool clicked = clicked_outside;
    clicked_outside = false;
    return clicked;
}

bool aca_keyboard_self_active(void) {
    return NSRunningApplication.currentApplication.active;
}

// The frontmost app's front window, in global display coordinates. Window
// bounds need no extra permission; titles are never read.
bool aca_keyboard_front_window(double *x, double *y, double *w, double *h) {
    @autoreleasepool {
        NSRunningApplication *front = NSWorkspace.sharedWorkspace.frontmostApplication;
        if (!front) return false;
        pid_t pid = front.processIdentifier;
        CFArrayRef list = CGWindowListCopyWindowInfo(kCGWindowListOptionOnScreenOnly | kCGWindowListExcludeDesktopElements, kCGNullWindowID);
        if (!list) return false;
        bool found = false;
        for (NSDictionary *info in (__bridge NSArray *)list) {
            if ([info[(id)kCGWindowOwnerPID] intValue] != pid || [info[(id)kCGWindowLayer] intValue] != 0) continue;
            CGRect bounds;
            if (!CGRectMakeWithDictionaryRepresentation((__bridge CFDictionaryRef)info[(id)kCGWindowBounds], &bounds)) continue;
            if (bounds.size.width < 50 || bounds.size.height < 50) continue;
            *x = bounds.origin.x; *y = bounds.origin.y; *w = bounds.size.width; *h = bounds.size.height;
            found = true;
            break; // front to back: the first is the focused one
        }
        CFRelease(list);
        return found;
    }
}

// Global display coordinates have their origin at the primary screen's top
// left with y down, like CGEvent and CGWindowList. AppKit's are bottom-left.
static CGFloat primary_height(void) { return NSScreen.screens.firstObject.frame.size.height; }

// Each screen's display ID, full frame and usable frame (no menu bar, no
// Dock), as 8 doubles per screen in global coordinates. Returns the count.
int aca_keyboard_screens(uint32_t *ids, double *frames, int cap) {
    @autoreleasepool {
        CGFloat top = primary_height();
        int n = 0;
        for (NSScreen *screen in NSScreen.screens) {
            if (n >= cap) break;
            NSNumber *number = screen.deviceDescription[@"NSScreenNumber"];
            if (!number) continue;
            NSRect f = screen.frame, v = screen.visibleFrame;
            ids[n] = number.unsignedIntValue;
            double *o = frames + n * 8;
            o[0] = f.origin.x; o[1] = top - f.origin.y - f.size.height; o[2] = f.size.width; o[3] = f.size.height;
            o[4] = v.origin.x; o[5] = top - v.origin.y - v.size.height; o[6] = v.size.width; o[7] = v.size.height;
            n++;
        }
        return n;
    }
}

// The keyboard panel's frame in global coordinates, on whichever screen.
bool aca_keyboard_panel_frame(const char *title, double *x, double *y, double *w, double *h) {
    NSString *name = [NSString stringWithUTF8String:title];
    for (NSWindow *window in NSApp.windows) {
        if ([window.title isEqualToString:name] && [window isKindOfClass:NSPanel.class]) {
            NSRect f = window.frame;
            *x = f.origin.x; *y = primary_height() - f.origin.y - f.size.height;
            *w = f.size.width; *h = f.size.height;
            return true;
        }
    }
    return false;
}
