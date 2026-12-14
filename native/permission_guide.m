// Floating permission helper shown beside System Settings: one app icon that
// can be dragged into a Privacy & Security list, plus what to switch on.
#import <AppKit/AppKit.h>
#import <ApplicationServices/ApplicationServices.h>

@interface ACADragIcon : NSView <NSDraggingSource>
@property(strong) NSURL *url;
@property(strong) NSImage *icon;
@property(copy) NSString *name;
@end

@implementation ACADragIcon
- (BOOL)acceptsFirstMouse:(NSEvent *)event { return YES; }
- (void)resetCursorRects { [self addCursorRect:self.bounds cursor:NSCursor.openHandCursor]; }
- (void)drawRect:(NSRect)dirty {
    NSRect box = NSInsetRect(self.bounds, 1, 1);
    NSBezierPath *frame = [NSBezierPath bezierPathWithRoundedRect:box xRadius:10 yRadius:10];
    [[NSColor.controlAccentColor colorWithAlphaComponent:0.10] setFill];
    [frame fill];
    CGFloat dash[] = {5, 4};
    [frame setLineDash:dash count:2 phase:0];
    [[NSColor.controlAccentColor colorWithAlphaComponent:0.7] setStroke];
    [frame stroke];
    NSRect iconRect = NSMakeRect(NSMidX(self.bounds) - 32, NSMaxY(self.bounds) - 76, 64, 64);
    [self.icon drawInRect:iconRect];
    NSMutableParagraphStyle *centered = [NSMutableParagraphStyle new];
    centered.alignment = NSTextAlignmentCenter;
    NSDictionary *attributes = @{
        NSFontAttributeName: [NSFont systemFontOfSize:12 weight:NSFontWeightSemibold],
        NSForegroundColorAttributeName: NSColor.labelColor,
        NSParagraphStyleAttributeName: centered,
    };
    [self.name drawInRect:NSMakeRect(4, 6, NSWidth(self.bounds) - 8, 18) withAttributes:attributes];
}
- (void)mouseDown:(NSEvent *)event {
    NSDraggingItem *item = [[NSDraggingItem alloc] initWithPasteboardWriter:self.url];
    NSRect iconRect = NSMakeRect(NSMidX(self.bounds) - 32, NSMaxY(self.bounds) - 76, 64, 64);
    [item setDraggingFrame:iconRect contents:self.icon];
    [self beginDraggingSessionWithItems:@[item] event:event source:self];
}
- (NSDragOperation)draggingSession:(NSDraggingSession *)session
    sourceOperationMaskForDraggingContext:(NSDraggingContext)context {
    return context == NSDraggingContextOutsideApplication ? NSDragOperationCopy | NSDragOperationLink | NSDragOperationGeneric : NSDragOperationNone;
}
@end

@interface ACAGuideTarget : NSObject
- (void)close:(id)sender;
@end

static NSPanel *guide = nil;
static ACAGuideTarget *guideTarget = nil;
static NSUInteger guideGeneration = 0;

@implementation ACAGuideTarget
- (void)close:(id)sender { [guide orderOut:nil]; }
@end

static NSTextField *label(NSString *text, NSFont *font, NSColor *color) {
    NSTextField *field = [NSTextField wrappingLabelWithString:text];
    field.font = font;
    field.textColor = color;
    field.selectable = NO;
    return field;
}

// System Settings opens asynchronously; sit beside its window once it exists.
static void place_beside_settings(NSUInteger generation, int attempt) {
    if (generation != guideGeneration || !guide.visible) return;
    // Owner names are localized ("Configuración del Sistema"), so match the pid.
    NSMutableSet<NSNumber *> *pids = [NSMutableSet set];
    for (NSRunningApplication *app in [NSRunningApplication runningApplicationsWithBundleIdentifier:@"com.apple.systempreferences"])
        [pids addObject:@(app.processIdentifier)];
    NSSize size = guide.frame.size;
    NSRect settings = NSZeroRect;
    CFArrayRef list = CGWindowListCopyWindowInfo(kCGWindowListOptionOnScreenOnly | kCGWindowListExcludeDesktopElements, kCGNullWindowID);
    for (NSDictionary *info in (__bridge NSArray *)list) {
        if (![pids containsObject:info[(__bridge NSString *)kCGWindowOwnerPID]]) continue;
        if ([info[(__bridge NSString *)kCGWindowLayer] intValue] != 0) continue;
        CGRect bounds;
        if (!CGRectMakeWithDictionaryRepresentation((__bridge CFDictionaryRef)info[(__bridge NSString *)kCGWindowBounds], &bounds)) continue;
        if (bounds.size.width < 200) continue;
        // Quartz window bounds are top-left based on the primary display.
        CGFloat primaryHeight = NSMaxY(NSScreen.screens.firstObject.frame);
        settings = NSMakeRect(bounds.origin.x, primaryHeight - bounds.origin.y - bounds.size.height, bounds.size.width, bounds.size.height);
        break;
    }
    if (list) CFRelease(list);
    // Clamp to the display that shows Settings, or ACA's own display.
    NSScreen *screen = NSScreen.mainScreen ?: NSScreen.screens.firstObject;
    for (NSScreen *candidate in NSScreen.screens) {
        if (!NSIsEmptyRect(settings) && NSPointInRect(NSMakePoint(NSMidX(settings), NSMidY(settings)), candidate.frame)) screen = candidate;
    }
    NSRect visible = screen.visibleFrame;
    NSPoint origin;
    if (NSIsEmptyRect(settings)) {
        if (attempt < 12) {
            dispatch_after(dispatch_time(DISPATCH_TIME_NOW, 250 * NSEC_PER_MSEC), dispatch_get_main_queue(), ^{
                place_beside_settings(generation, attempt + 1);
            });
        }
        origin = NSMakePoint(NSMaxX(visible) - size.width - 24, NSMaxY(visible) - size.height - 24);
    } else {
        CGFloat top = MIN(NSMaxY(settings), NSMaxY(visible)) - size.height;
        if (NSMaxX(settings) + 12 + size.width <= NSMaxX(visible)) {
            origin = NSMakePoint(NSMaxX(settings) + 12, top);
        } else if (NSMinX(settings) - 12 - size.width >= NSMinX(visible)) {
            origin = NSMakePoint(NSMinX(settings) - 12 - size.width, top);
        } else {
            origin = NSMakePoint(NSMaxX(visible) - size.width - 12, NSMinY(visible) + 12);
        }
    }
    [guide setFrameOrigin:origin];
}

static ACADragIcon *drag_icon(NSString *path, CGFloat width) {
    NSURL *url = [NSURL fileURLWithPath:path isDirectory:YES];
    ACADragIcon *icon = [[ACADragIcon alloc] initWithFrame:NSMakeRect(0, 0, width, 104)];
    icon.url = url;
    icon.icon = [NSWorkspace.sharedWorkspace iconForFile:path];
    icon.name = [url.lastPathComponent stringByDeletingPathExtension];
    icon.toolTip = path;
    [icon.widthAnchor constraintEqualToConstant:width].active = YES;
    [icon.heightAnchor constraintEqualToConstant:104].active = YES;
    return icon;
}

// `paths` holds one app per line. Apps that belong in the same list are
// shown side by side so they are dragged in together, never one by one.
static void show_guide(NSString *title, NSString *detail, NSString *paths) {
    guideGeneration++;
    if (!guide) {
        guide = [[NSPanel alloc] initWithContentRect:NSMakeRect(0, 0, 280, 300)
                                           styleMask:NSWindowStyleMaskTitled | NSWindowStyleMaskClosable | NSWindowStyleMaskUtilityWindow | NSWindowStyleMaskNonactivatingPanel
                                             backing:NSBackingStoreBuffered
                                               defer:NO];
        guide.releasedWhenClosed = NO;
        guide.floatingPanel = YES;
        // Never take typing from the password prompt macOS shows after a switch.
        guide.becomesKeyOnlyIfNeeded = YES;
        guide.hidesOnDeactivate = NO;
        guide.level = NSFloatingWindowLevel;
        guide.collectionBehavior = NSWindowCollectionBehaviorCanJoinAllSpaces | NSWindowCollectionBehaviorFullScreenAuxiliary;
        guide.title = @"ACA permissions";
        guideTarget = [ACAGuideTarget new];
    }
    NSMutableArray<NSString *> *apps = [NSMutableArray array];
    for (NSString *line in [paths componentsSeparatedByString:@"\n"])
        if (line.length) [apps addObject:line];
    CGFloat width = apps.count > 1 ? 120 : 248;
    NSMutableArray<NSView *> *icons = [NSMutableArray array];
    for (NSString *path in apps) [icons addObject:drag_icon(path, width)];
    NSStackView *row = [NSStackView stackViewWithViews:icons];
    row.orientation = NSUserInterfaceLayoutOrientationHorizontal;
    row.spacing = 8;

    NSButton *done = [NSButton buttonWithTitle:@"Done" target:guideTarget action:@selector(close:)];
    NSTextField *heading = label(title, [NSFont systemFontOfSize:13 weight:NSFontWeightSemibold], NSColor.labelColor);
    NSTextField *body = label(detail, [NSFont systemFontOfSize:12], NSColor.secondaryLabelColor);
    NSString *hintText = apps.count > 1
        ? [NSString stringWithFormat:@"Drag these %lu into the list if they are missing, then switch them all on.", (unsigned long)apps.count]
        : @"Drag this icon into the list if it is missing, then switch it on.";
    if (apps.count == 2) hintText = @"Drag these two into the list if they are missing, then switch both on.";
    NSTextField *hint = label(hintText, [NSFont systemFontOfSize:11], NSColor.secondaryLabelColor);
    for (NSTextField *field in @[heading, body, hint]) field.preferredMaxLayoutWidth = 248;

    NSStackView *stack = [NSStackView stackViewWithViews:@[heading, body, row, hint, done]];
    stack.orientation = NSUserInterfaceLayoutOrientationVertical;
    stack.alignment = NSLayoutAttributeLeading;
    stack.spacing = 10;
    stack.edgeInsets = NSEdgeInsetsMake(14, 16, 14, 16);
    [stack setCustomSpacing:6 afterView:heading];
    guide.contentView = stack;
    [guide setContentSize:stack.fittingSize];
    [guide orderFrontRegardless];
    place_beside_settings(guideGeneration, 0);
}

/// `app_paths`: one app bundle path per line.
void aca_permission_guide_show(const char *title, const char *detail, const char *app_path) {
    NSString *t = @(title ?: ""), *d = @(detail ?: ""), *p = @(app_path ?: "");
    if (NSThread.isMainThread) { @autoreleasepool { show_guide(t, d, p); } }
    else dispatch_async(dispatch_get_main_queue(), ^{ @autoreleasepool { show_guide(t, d, p); } });
}

void aca_permission_guide_close(void) {
    dispatch_block_t close = ^{ guideGeneration++; [guide orderOut:nil]; };
    if (NSThread.isMainThread) close(); else dispatch_async(dispatch_get_main_queue(), close);
}

bool aca_permission_guide_visible(void) {
    return guide != nil && guide.visible;
}

/// macOS's own Accessibility prompt, which also adds ACA (switched off) to the list.
bool aca_request_accessibility(void) {
    @autoreleasepool {
        NSDictionary *options = @{(__bridge NSString *)kAXTrustedCheckOptionPrompt: @YES};
        return AXIsProcessTrustedWithOptions((__bridge CFDictionaryRef)options);
    }
}
