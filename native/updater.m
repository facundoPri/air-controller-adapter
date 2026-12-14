// Sparkle 2, only when the user picks "Check for Updates…". Nothing loads at
// launch: the bundled Sparkle.framework is loaded and its updater started on
// the first check, and Info.plist turns automatic checks, automatic installs
// and system profiling off (script/build_unified.sh). Sparkle owns the whole
// session: checking, errors, download, install and relaunch.
#import <AppKit/AppKit.h>

// The two Sparkle selectors ACA uses; the class is looked up at run time, so
// nothing links against Sparkle.
@interface SPUStandardUpdaterController : NSObject
- (instancetype)initWithStartingUpdater:(BOOL)startUpdater updaterDelegate:(id)updaterDelegate userDriverDelegate:(id)userDriverDelegate;
- (void)checkForUpdates:(id)sender;
@end

static SPUStandardUpdaterController *Controller;

static NSString *framework_path(void) {
    NSString *frameworks = NSBundle.mainBundle.privateFrameworksPath;
    return frameworks ? [frameworks stringByAppendingPathComponent:@"Sparkle.framework"] : nil;
}

// A packaged ACA with a feed and the framework, not `cargo run`. Loads nothing.
bool aca_updater_available(void) {
    @autoreleasepool {
        NSString *path = framework_path();
        return [NSBundle.mainBundle objectForInfoDictionaryKey:@"SUFeedURL"] != nil && path
            && [NSFileManager.defaultManager fileExistsAtPath:[path stringByAppendingPathComponent:@"Sparkle"]];
    }
}

// Main thread only (menu actions arrive there). Sparkle ignores a check while
// one is in flight and brings its window forward instead.
void aca_updater_check(void) {
    @autoreleasepool {
        if (!Controller) {
            NSError *error = nil;
            NSBundle *sparkle = [NSBundle bundleWithPath:framework_path()];
            Class controller = [sparkle loadAndReturnError:&error] ? NSClassFromString(@"SPUStandardUpdaterController") : Nil;
            if (!controller) {
                NSLog(@"ACA: cannot load Sparkle: %@", error);
                NSAlert *alert = [NSAlert new];
                alert.messageText = @"ACA cannot check for updates";
                alert.informativeText = @"Its update component did not load. Download the latest ACA from GitHub releases.";
                [alert runModal];
                return;
            }
            Controller = [[controller alloc] initWithStartingUpdater:YES updaterDelegate:nil userDriverDelegate:nil];
        }
        [Controller checkForUpdates:nil];
    }
}
