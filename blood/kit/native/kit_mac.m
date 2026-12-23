// The native side of `kit` on the Mac: the menu bar, opened files, the system's appearance and the
// marks on the window. All of it runs on the main thread, except what it posts.
#import <AppKit/AppKit.h>
#import <objc/runtime.h>
#include <mach-o/dyld.h>

#include "kit_native.h"

// Blood's `ui`, linked into the same program.
extern uint64_t blood_ui_post_event(uint64_t host, uint64_t kind, uint64_t mods, int64_t a, int64_t b);
extern void *blood_mac_nswindow(uint64_t host);

static uint64_t g_host = 0;
static NSMutableArray<NSString *> *g_files = nil;

static void post(uint32_t kind, int64_t a) {
    if (g_host != 0) (void)blood_ui_post_event(g_host, kind, 0, a, 0);
}

static NSWindow *window_of(uint64_t host) { return host ? (__bridge NSWindow *)blood_mac_nswindow(host) : nil; }

// MARK: Menus

@interface TSMenuItem : NSMenuItem
@property (nonatomic) BOOL keysFirst;
// What the item does in another window than ours, such as a panel for files.
@property (nonatomic) SEL inPanels;
@end
@implementation TSMenuItem
@end

@interface TSMenuTarget : NSObject <NSMenuItemValidation>
- (void)pick:(TSMenuItem *)item;
@end
@implementation TSMenuTarget
- (void)pick:(TSMenuItem *)item {
    NSWindow *key = NSApp.keyWindow;
    if (key && key != window_of(g_host)) {
        if (item.inPanels) [NSApp sendAction:item.inPanels to:nil from:item];
        return;
    }
    post(TS_EV_MENU, item.tag);
}
- (BOOL)validateMenuItem:(NSMenuItem *)item { return item.enabled; }
@end

static const NSEventModifierFlags kModifiers = NSEventModifierFlagCommand | NSEventModifierFlagShift
    | NSEventModifierFlagOption | NSEventModifierFlagControl;

static BOOL key_matches(NSMenuItem *item, NSEvent *event) {
    if (item.keyEquivalent.length == 0) return NO;
    if ((event.modifierFlags & kModifiers) != (item.keyEquivalentModifierMask & kModifiers)) return NO;
    NSString *base = [event charactersByApplyingModifiers:0] ?: event.charactersIgnoringModifiers;
    return [base.lowercaseString isEqualToString:item.keyEquivalent];
}

// A menu that leaves the shortcuts marked `keysFirst` to our window: a text field may want them,
// and the window runs the action itself when none does.
@interface TSMenu : NSMenu
@end
@implementation TSMenu
- (BOOL)performKeyEquivalent:(NSEvent *)event {
    NSWindow *ours = window_of(g_host);
    if (!NSApp.keyWindow || NSApp.keyWindow == ours) {
        for (NSMenuItem *item in self.itemArray) {
            if ([item isKindOfClass:TSMenuItem.class] && ((TSMenuItem *)item).keysFirst && key_matches(item, event)) return NO;
        }
    }
    return [super performKeyEquivalent:event];
}
@end

static TSMenuTarget *g_target = nil;

// The actions of AppKit's own items, by the names in `native.blood`.
static SEL standard_action(NSString *role) {
    static NSDictionary<NSString *, NSString *> *actions = nil;
    if (!actions) {
        actions = @{
            @"hide": @"hide:", @"hide-others": @"hideOtherApplications:", @"show-all": @"unhideAllApplications:",
            @"quit": @"terminate:", @"minimize": @"performMiniaturize:", @"zoom": @"performZoom:",
            @"close": @"performClose:", @"full-screen": @"toggleFullScreen:",
        };
    }
    NSString *name = actions[role];
    return name ? NSSelectorFromString(name) : NULL;
}

// The actions a text field in a panel knows.
static SEL edit_action(NSString *role) {
    static NSSet<NSString *> *actions = nil;
    if (!actions) actions = [NSSet setWithArray:@[ @"undo", @"redo", @"cut", @"copy", @"paste", @"selectAll" ]];
    return [actions containsObject:role] ? NSSelectorFromString([role stringByAppendingString:@":"]) : NULL;
}

static NSMenuItem *item_of(NSArray<NSString *> *f) {
    uint32_t flags = (uint32_t)f[2].integerValue;
    uint32_t mods = (uint32_t)f[5].integerValue;
    SEL standard = standard_action(f[6]);
    TSMenuItem *item = [[TSMenuItem alloc] initWithTitle:f[3] action:standard ?: @selector(pick:) keyEquivalent:f[4]];
    item.keyEquivalentModifierMask = (mods & TS_MOD_CMD ? NSEventModifierFlagCommand : 0)
        | (mods & TS_MOD_SHIFT ? NSEventModifierFlagShift : 0) | (mods & TS_MOD_ALT ? NSEventModifierFlagOption : 0)
        | (mods & TS_MOD_CTRL ? NSEventModifierFlagControl : 0);
    item.target = standard ? nil : g_target;
    item.tag = f[1].integerValue;
    item.enabled = !(flags & TS_ITEM_DISABLED);
    item.state = flags & TS_ITEM_CHECKED ? NSControlStateValueOn : NSControlStateValueOff;
    item.keysFirst = (flags & TS_ITEM_KEYS_FIRST) != 0;
    item.inPanels = edit_action(f[6]);
    return item;
}

uint32_t ts_kit_set_menus(const uint8_t *lines, uint64_t len) {
    @autoreleasepool {
        NSString *text = [[NSString alloc] initWithBytes:lines length:(NSUInteger)len encoding:NSUTF8StringEncoding];
        if (!text) return 0;
        [NSApplication sharedApplication];
        if (!g_target) g_target = [TSMenuTarget new];
        NSMenu *bar = [NSMenu new];
        NSMenu *windows = nil;
        NSMutableArray<NSMenu *> *open = [NSMutableArray arrayWithObject:bar];
        for (NSString *line in [text componentsSeparatedByString:@"\n"]) {
            if (line.length == 0) continue;
            NSArray<NSString *> *f = [line componentsSeparatedByString:@"\t"];
            NSString *kind = f[0];
            if ([kind isEqualToString:@"end"]) {
                if (open.count < 2) return 0;
                [open removeLastObject];
            } else if ([kind isEqualToString:@"line"]) {
                [open.lastObject addItem:NSMenuItem.separatorItem];
            } else if ([kind isEqualToString:@"menu"] && f.count == 3) {
                NSMenuItem *holder = [[NSMenuItem alloc] initWithTitle:f[2] action:NULL keyEquivalent:@""];
                holder.enabled = !((uint32_t)f[1].integerValue & TS_ITEM_DISABLED);
                TSMenu *menu = [[TSMenu alloc] initWithTitle:f[2]];
                menu.autoenablesItems = YES;
                holder.submenu = menu;
                [open.lastObject addItem:holder];
                if (open.count == 1 && [f[2] isEqualToString:@"Window"]) windows = menu;
                [open addObject:menu];
            } else if ([kind isEqualToString:@"item"] && f.count == 7) {
                [open.lastObject addItem:item_of(f)];
            } else {
                return 0;
            }
        }
        if (open.count != 1) return 0;
        NSApp.mainMenu = bar;
        if (windows) NSApp.windowsMenu = windows;
        return 1;
    }
}

// MARK: Opened and dropped files

static void files_opened(NSArray<NSURL *> *urls) {
    if (!g_files) g_files = [NSMutableArray new];
    BOOL any = NO;
    for (NSURL *url in urls) {
        if (!url.isFileURL || !url.path) continue;
        [g_files addObject:url.path];
        any = YES;
    }
    if (any) post(TS_EV_FILES, 0);
}

uint64_t ts_kit_take_file(uint8_t *out, uint64_t cap) {
    @autoreleasepool {
        if (g_files.count == 0) return 0;
        NSData *path = [g_files[0] dataUsingEncoding:NSUTF8StringEncoding];
        if (path.length <= cap) {
            memcpy(out, path.bytes, path.length);
            [g_files removeObjectAtIndex:0];
        }
        return path.length;
    }
}

// Finder sends an Apple event. `ui` has the application's delegate, which does not answer it.
@interface TSListener : NSObject
- (void)openDocuments:(NSAppleEventDescriptor *)event reply:(NSAppleEventDescriptor *)reply;
@end
@implementation TSListener
- (void)openDocuments:(NSAppleEventDescriptor *)event reply:(NSAppleEventDescriptor *)reply {
    (void)reply;
    NSAppleEventDescriptor *list = [event paramDescriptorForKeyword:keyDirectObject];
    NSMutableArray<NSURL *> *urls = [NSMutableArray new];
    // One file comes bare, more in a list. Descriptors count from 1.
    NSInteger count = list.descriptorType == typeAEList ? list.numberOfItems : 1;
    for (NSInteger i = 1; i <= count; i++) {
        NSURL *url = (list.descriptorType == typeAEList ? [list descriptorAtIndex:i] : list).fileURLValue;
        if (url) [urls addObject:url];
    }
    files_opened(urls);
    if (NSApp) [NSApp activateIgnoringOtherApps:YES];
}
- (void)listenForDocuments {
    [NSAppleEventManager.sharedAppleEventManager setEventHandler:self andSelector:@selector(openDocuments:reply:)
                                                   forEventClass:kCoreEventClass andEventID:kAEOpenDocuments];
}
- (void)willLaunch:(NSNotification *)note { (void)note; [self listenForDocuments]; }
- (void)willPowerOff:(NSNotification *)note { (void)note; post(TS_EV_SESSION, 0); }
- (void)entersFullScreen:(NSNotification *)note { (void)note; post(TS_EV_FULL, 1); }
- (void)leavesFullScreen:(NSNotification *)note { (void)note; post(TS_EV_FULL, 0); }
- (void)observeValueForKeyPath:(NSString *)path ofObject:(id)object change:(NSDictionary *)change context:(void *)context {
    (void)path; (void)object; (void)change; (void)context;
    post(TS_EV_APPEARANCE, ts_kit_system_is_dark());
}
@end

static TSListener *g_listener = nil;

static NSDragOperation dragging_entered(id self, SEL sel, id<NSDraggingInfo> info) {
    (void)self; (void)sel;
    NSDictionary *options = @{ NSPasteboardURLReadingFileURLsOnlyKey: @YES };
    BOOL files = [info.draggingPasteboard canReadObjectForClasses:@[ NSURL.class ] options:options];
    return files ? NSDragOperationCopy : NSDragOperationNone;
}

static BOOL perform_drag(id self, SEL sel, id<NSDraggingInfo> info) {
    (void)self; (void)sel;
    NSDictionary *options = @{ NSPasteboardURLReadingFileURLsOnlyKey: @YES };
    NSArray<NSURL *> *urls = [info.draggingPasteboard readObjectsForClasses:@[ NSURL.class ] options:options];
    if (urls.count == 0) return NO;
    files_opened(urls);
    return YES;
}

// A window asks its delegate about drags. `ui`'s delegate does not answer, so it learns to. Should
// `ui` answer one day, its own methods stay: `class_addMethod` replaces none.
static void accept_drops(NSWindow *window) {
    Class delegate = [(NSObject *)window.delegate class];
    if (!delegate) return;
    NSString *entered = [NSString stringWithFormat:@"%s@:@", @encode(NSDragOperation)];
    NSString *perform = [NSString stringWithFormat:@"%s@:@", @encode(BOOL)];
    class_addMethod(delegate, @selector(draggingEntered:), (IMP)dragging_entered, entered.UTF8String);
    class_addMethod(delegate, @selector(performDragOperation:), (IMP)perform_drag, perform.UTF8String);
    [window registerForDraggedTypes:@[ NSPasteboardTypeFileURL ]];
}

// MARK: Full screen

static NSApplicationPresentationOptions full_screen_options(id self, SEL sel, NSWindow *window, NSApplicationPresentationOptions proposed) {
    (void)self; (void)sel; (void)window;
    return proposed | NSApplicationPresentationAutoHideToolbar;
}

// The window has an empty toolbar, for the height of its title bar. In full screen AppKit lays it over
// the top of the window, on the app's own controls, unless it hides with the menu bar.
static void hide_toolbar_in_full_screen(NSWindow *window) {
    Class delegate = [(NSObject *)window.delegate class];
    if (!delegate) return;
    NSString *types = [NSString stringWithFormat:@"%s@:@%s", @encode(NSApplicationPresentationOptions), @encode(NSApplicationPresentationOptions)];
    class_addMethod(delegate, @selector(window:willUseFullScreenPresentationOptions:), (IMP)full_screen_options, types.UTF8String);
    // A window looks up what its delegate answers when it gets it.
    id<NSWindowDelegate> kept = window.delegate;
    window.delegate = nil;
    window.delegate = kept;
}

// Told as the change begins, so that the window is drawn for it while it grows or shrinks.
static void tell_full_screen(NSWindow *window) {
    NSNotificationCenter *center = NSNotificationCenter.defaultCenter;
    [center addObserver:g_listener selector:@selector(entersFullScreen:) name:NSWindowWillEnterFullScreenNotification object:window];
    [center addObserver:g_listener selector:@selector(leavesFullScreen:) name:NSWindowWillExitFullScreenNotification object:window];
}

// MARK: Appearance and window

uint32_t ts_kit_system_is_dark(void) {
    @autoreleasepool {
        [NSApplication sharedApplication];
        NSString *best = [NSApp.effectiveAppearance bestMatchFromAppearancesWithNames:@[ NSAppearanceNameAqua, NSAppearanceNameDarkAqua ]];
        return [best isEqualToString:NSAppearanceNameDarkAqua];
    }
}

void ts_kit_start(void) {
    @autoreleasepool {
        if (g_listener) return;
        [NSApplication sharedApplication];
        g_listener = [TSListener new];
        [g_listener listenForDocuments];
        // AppKit puts its own handler in place as the app launches.
        [NSNotificationCenter.defaultCenter addObserver:g_listener selector:@selector(willLaunch:)
                                                   name:NSApplicationWillFinishLaunchingNotification object:nil];
        [NSWorkspace.sharedWorkspace.notificationCenter addObserver:g_listener selector:@selector(willPowerOff:)
                                                               name:NSWorkspaceWillPowerOffNotification object:nil];
        [NSApp addObserver:g_listener forKeyPath:@"effectiveAppearance" options:0 context:NULL];
    }
}

void ts_kit_attach(uint64_t host) {
    @autoreleasepool {
        g_host = host;
        NSWindow *window = window_of(host);
        if (window) {
            accept_drops(window);
            hide_toolbar_in_full_screen(window);
            tell_full_screen(window);
        }
        if (g_files.count > 0) post(TS_EV_FILES, 0);
    }
}

void ts_kit_set_file(uint64_t host, const uint8_t *path, uint64_t len) {
    @autoreleasepool {
        NSString *name = len ? [[NSString alloc] initWithBytes:path length:(NSUInteger)len encoding:NSUTF8StringEncoding] : nil;
        window_of(host).representedURL = name ? [NSURL fileURLWithPath:name] : nil;
    }
}

void ts_kit_set_edited(uint64_t host, uint32_t edited) {
    @autoreleasepool { window_of(host).documentEdited = edited != 0; }
}

// The title bar is a region that the window server drags, and it takes the clicks there from the views
// below it. `mouseDownCanMoveWindow` leaves that region as it is; a window that does not move has none.
void ts_kit_set_movable(uint64_t host, uint32_t movable) {
    @autoreleasepool { window_of(host).movable = movable != 0; }
}

void ts_kit_take_keys(uint64_t host) {
    @autoreleasepool { [window_of(host) makeKeyAndOrderFront:nil]; }
}

uint64_t ts_kit_program_path(uint8_t *out, uint64_t cap) {
    uint32_t size = cap > UINT32_MAX ? UINT32_MAX : (uint32_t)cap;
    return _NSGetExecutablePath((char *)out, &size) == 0 ? strlen((char *)out) : 0;
}
