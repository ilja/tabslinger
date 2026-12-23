// Checks `kit_mac.m` and `print_mac.m` without a window or an application on the screen:
//
//     clang -std=c23 -fobjc-arc -framework AppKit -o /tmp/check_mac native/check_mac.m native/kit_mac.m native/print_mac.m && /tmp/check_mac [FILE.pdf]
//
// The lines are those of the test in `native_tests.blood`.
#import <AppKit/AppKit.h>
#import <objc/runtime.h>

#include "kit_native.h"

static uint64_t g_kind = 0;
static int64_t g_a = 0;
static int g_posts = 0;
static NSWindow *g_window = nil;

uint64_t blood_ui_post_event(uint64_t host, uint64_t kind, uint64_t mods, int64_t a, int64_t b) {
    (void)host; (void)mods; (void)b;
    g_kind = kind; g_a = a; g_posts++;
    return 1;
}
void *blood_mac_nswindow(uint64_t host) { (void)host; return (__bridge void *)g_window; }

#define CHECK(what) do { if (!(what)) { fprintf(stderr, "line %d: %s\n", __LINE__, #what); return 1; } } while (0)

static BOOL press(NSString *chars, NSEventModifierFlags mods, unsigned short code) {
    NSEvent *event = [NSEvent keyEventWithType:NSEventTypeKeyDown location:NSZeroPoint modifierFlags:mods timestamp:0
                                  windowNumber:0 context:nil characters:chars charactersIgnoringModifiers:chars isARepeat:NO keyCode:code];
    for (NSMenuItem *top in NSApp.mainMenu.itemArray) if ([top.submenu performKeyEquivalent:event]) return YES;
    return NO;
}

@interface PlainDelegate : NSObject <NSWindowDelegate>
@end
@implementation PlainDelegate
@end

static NSPrintOperation *g_print = nil;

// Stands in for a print, so that no panel shows.
static BOOL print_nothing(id self, SEL sel) { (void)sel; g_print = self; return NO; }
static NSInteger cancel_panel(id self, SEL sel, id info) { (void)self; (void)sel; (void)info; return NSModalResponseCancel; }

static int check_print(const char *path) {
    CHECK(ts_kit_print_pdf((const uint8_t *)"no pdf", 6, (const uint8_t *)"a", 1, 612, 792) == TS_PRINT_UNREADABLE);
    if (!path) return 0;
    // AppKit runs a subclass of its own.
    unsigned int classes = 0;
    Class *all = objc_copyClassList(&classes);
    for (unsigned int i = 0; i < classes; i++) {
        for (Class c = all[i]; c; c = class_getSuperclass(c)) {
            if (c != NSPrintOperation.class) continue;
            method_setImplementation(class_getInstanceMethod(all[i], @selector(runOperation)), (IMP)print_nothing);
            break;
        }
    }
    free(all);
    method_setImplementation(class_getInstanceMethod(NSPrintPanel.class, @selector(runModalWithPrintInfo:)), (IMP)cancel_panel);
    NSData *pdf = [NSData dataWithContentsOfFile:@(path)];
    CHECK(pdf.length > 0);
    CHECK(ts_kit_print_pdf(pdf.bytes, pdf.length, (const uint8_t *)"Night Signal", 12, 595.28, 841.89) == TS_PRINT_CANCELLED);
    CHECK(g_print && [g_print.jobTitle isEqualToString:@"Night Signal"] && g_print.showsPrintPanel);
    // AppKit takes the paper of that size by its name, in whole points.
    CHECK(fabs(g_print.printInfo.paperSize.width - 595.28) < 1 && fabs(g_print.printInfo.paperSize.height - 841.89) < 1);
    CHECK(g_print.printInfo.topMargin == 36 && g_print.printInfo.orientation == NSPaperOrientationPortrait);
    return 0;
}

int main(int count, char **args) {
    @autoreleasepool {
        [NSApplication sharedApplication];
        NSApp.activationPolicy = NSApplicationActivationPolicyProhibited;
        // Never ordered in, so it does not show.
        g_window = [[NSWindow alloc] initWithContentRect:NSMakeRect(0, 0, 100, 100) styleMask:NSWindowStyleMaskTitled
                                                 backing:NSBackingStoreBuffered defer:YES];
        PlainDelegate *delegate = [PlainDelegate new];
        g_window.delegate = delegate;
        ts_kit_start();
        ts_kit_attach(1);

        NSString *lines = @"menu\t0\tTabSlinger\nitem\t1\t0\tSettings…\t,\t1\t\nline\nitem\t0\t0\tQuit TabSlinger\tq\t1\tquit\nend\n"
                           "menu\t0\tEdit\nitem\t2\t4\tUndo\tz\t1\tundo\nitem\t3\t1\tDelete note\t\b\t0\t\nmenu\t1\tAppearance\n"
                           "item\t4\t2\tDark\t\t0\t\nend\nitem\t5\t0\tSelect Right\t\uF703\t2\t\nitem\t6\t0\tSave As…\ts\t3\t\nend\n";
        NSData *bytes = [lines dataUsingEncoding:NSUTF8StringEncoding];
        CHECK(ts_kit_set_menus(bytes.bytes, bytes.length) == 1);
        NSMenu *app = NSApp.mainMenu.itemArray[0].submenu, *edit = NSApp.mainMenu.itemArray[1].submenu;
        [app update];
        [edit update];
        CHECK(NSApp.mainMenu.numberOfItems == 2 && app.numberOfItems == 3 && edit.numberOfItems == 5);
        CHECK([app.itemArray[0].title isEqualToString:@"Settings…"] && app.itemArray[1].separatorItem);
        CHECK(app.itemArray[2].action == @selector(terminate:));
        CHECK(!edit.itemArray[1].enabled && !edit.itemArray[2].enabled && edit.itemArray[4].enabled);
        CHECK(edit.itemArray[2].submenu.itemArray[0].state == NSControlStateValueOn);
        CHECK(edit.itemArray[4].keyEquivalentModifierMask == (NSEventModifierFlagCommand | NSEventModifierFlagShift));

        CHECK(press(@",", NSEventModifierFlagCommand, 43) && g_kind == TS_EV_MENU && g_a == 1 && g_posts == 1);
        // The window gets the key of an item that lets keys go first; a click still chooses it.
        CHECK(!press(@"z", NSEventModifierFlagCommand, 6) && g_posts == 1);
        [edit performActionForItemAtIndex:0];
        CHECK(g_a == 2 && g_posts == 2);
        CHECK(!press(@"\b", 0, 51) || g_posts == 2);

        // A line that cannot be read leaves the menus as they are.
        for (NSString *bad in @[ @"end\n", @"menu\t0\tFile\n", @"item\t1\n", @"what\n" ]) {
            NSData *b = [bad dataUsingEncoding:NSUTF8StringEncoding];
            CHECK(ts_kit_set_menus(b.bytes, b.length) == 0 && NSApp.mainMenu.itemArray[0].submenu == app);
        }

        // A file from Finder: the handler of the Apple event, called as the system would.
        NSAppleEventDescriptor *event = [NSAppleEventDescriptor appleEventWithEventClass:kCoreEventClass eventID:kAEOpenDocuments
            targetDescriptor:nil returnID:kAutoGenerateReturnID transactionID:kAnyTransactionID];
        NSAppleEventDescriptor *list = [NSAppleEventDescriptor listDescriptor];
        [list insertDescriptor:[NSAppleEventDescriptor descriptorWithFileURL:[NSURL fileURLWithPath:@"/tmp/Night Signal.tabslinger"]] atIndex:1];
        [list insertDescriptor:[NSAppleEventDescriptor descriptorWithFileURL:[NSURL fileURLWithPath:@"/tmp/b.tabslinger"]] atIndex:2];
        [event setParamDescriptor:list forKeyword:keyDirectObject];
        AppleEvent reply = { typeNull, NULL };
        CHECK([NSAppleEventManager.sharedAppleEventManager dispatchRawAppleEvent:event.aeDesc withRawReply:&reply handlerRefCon:&reply] == noErr);
        CHECK(g_kind == TS_EV_FILES);
        uint8_t path[64];
        CHECK(ts_kit_take_file(path, 4) == 28);
        CHECK(ts_kit_take_file(path, sizeof path) == 28 && memcmp(path, "/tmp/Night Signal.tabslinger", 28) == 0);
        CHECK(ts_kit_take_file(path, sizeof path) == 17 && ts_kit_take_file(path, sizeof path) == 0);

        CHECK([delegate respondsToSelector:@selector(draggingEntered:)] && [delegate respondsToSelector:@selector(performDragOperation:)]);

        ts_kit_set_edited(1, 1);
        ts_kit_set_file(1, (const uint8_t *)"/tmp/a", 6);
        CHECK(g_window.documentEdited && [g_window.representedURL.path isEqualToString:@"/tmp/a"]);
        ts_kit_set_file(1, NULL, 0);
        CHECK(g_window.representedURL == nil);
        ts_kit_set_movable(1, 0);
        CHECK(!g_window.movable);
        ts_kit_set_movable(1, 1);
        CHECK(g_window.movable);
        NSApplicationPresentationOptions full = NSApplicationPresentationFullScreen | NSApplicationPresentationAutoHideMenuBar;
        [NSNotificationCenter.defaultCenter postNotificationName:NSWindowWillEnterFullScreenNotification object:g_window];
        CHECK(g_kind == TS_EV_FULL && g_a == 1);
        [NSNotificationCenter.defaultCenter postNotificationName:NSWindowWillExitFullScreenNotification object:g_window];
        CHECK(g_kind == TS_EV_FULL && g_a == 0);
        CHECK([delegate window:g_window willUseFullScreenPresentationOptions:full] == (full | NSApplicationPresentationAutoHideToolbar));

        int before = g_posts;
        NSApp.appearance = [NSAppearance appearanceNamed:NSAppearanceNameDarkAqua];
        CHECK(g_posts > before && g_kind == TS_EV_APPEARANCE && g_a == 1 && ts_kit_system_is_dark() == 1);
        NSApp.appearance = [NSAppearance appearanceNamed:NSAppearanceNameAqua];
        CHECK(g_a == 0 && ts_kit_system_is_dark() == 0);
        if (check_print(count > 1 ? args[1] : NULL)) return 1;
        puts("ok");
    }
    return 0;
}
