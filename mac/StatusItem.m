#import <AppKit/AppKit.h>

// The numbers are shared with gpui/src/editor/menu_bar.rs.
enum { NewDocument = 1, NewFromClipboard, OpenDocument, OpenRecent, FormatClipboard,
       CheckUpdates, ShowSettings, ShowEditor, QuitEditor };

NSString *nrrTranslated(NSString *label);

@interface NRRStatusItem : NSObject <NSMenuDelegate>
@property(nonatomic, strong) NSStatusItem *item;
@property(nonatomic, copy) NSArray<NSString *> *recent;
@property(nonatomic) void (*reply)(int32_t, const char *);
@end

@implementation NRRStatusItem
- (void)run:(NSMenuItem *)sender {
    NSString *path = sender.representedObject;
    self.reply((int32_t)sender.tag, path.fileSystemRepresentation);
}

- (NSMenuItem *)add:(NSString *)label tag:(NSInteger)tag symbol:(NSString *)symbol to:(NSMenu *)menu {
    NSMenuItem *entry = [menu addItemWithTitle:nrrTranslated(label) action:@selector(run:) keyEquivalent:@""];
    entry.target = self;
    entry.tag = tag;
    entry.image = [NSImage imageWithSystemSymbolName:symbol accessibilityDescription:nil];
    return entry;
}

// Built on each opening, so the language and the recent files are always right.
- (void)menuNeedsUpdate:(NSMenu *)menu {
    [menu removeAllItems];
    [self add:@"New Document" tag:NewDocument symbol:@"doc.badge.plus" to:menu];
    [self add:@"New from Clipboard" tag:NewFromClipboard symbol:@"doc.on.clipboard" to:menu];
    [self add:@"Open…" tag:OpenDocument symbol:@"folder" to:menu];
    if (self.recent.count) {
        NSMenu *files = [NSMenu new];
        for (NSString *path in self.recent) {
            NSMenuItem *entry = [files addItemWithTitle:path.lastPathComponent action:@selector(run:) keyEquivalent:@""];
            entry.target = self;
            entry.tag = OpenRecent;
            entry.representedObject = path;
            entry.toolTip = path;
        }
        NSMenuItem *parent = [menu addItemWithTitle:nrrTranslated(@"Recent Files") action:nil keyEquivalent:@""];
        parent.image = [NSImage imageWithSystemSymbolName:@"clock" accessibilityDescription:nil];
        parent.submenu = files;
    }
    [menu addItem:NSMenuItem.separatorItem];
    [self add:@"Format JSON in Clipboard" tag:FormatClipboard symbol:@"curlybraces" to:menu];
    [menu addItem:NSMenuItem.separatorItem];
    [self add:@"Show DNZ Notepad" tag:ShowEditor symbol:@"macwindow" to:menu];
    [self add:@"Check for Updates…" tag:CheckUpdates symbol:@"arrow.down.circle" to:menu];
    [self add:@"Settings…" tag:ShowSettings symbol:@"gearshape" to:menu];
    [menu addItem:NSMenuItem.separatorItem];
    NSMenuItem *quit = [self add:@"Quit DNZ Notepad" tag:QuitEditor symbol:@"power" to:menu];
    quit.keyEquivalent = @"q";
}
@end

void nrr_status_item(int32_t visible, const uint8_t *recent, size_t size,
                     void (*reply)(int32_t, const char *)) {
    static NRRStatusItem *shared;
    if (!visible) {
        if (shared.item) [NSStatusBar.systemStatusBar removeStatusItem:shared.item];
        shared = nil;
        return;
    }
    if (!shared) {
        shared = [NRRStatusItem new];
        shared.item = [NSStatusBar.systemStatusBar statusItemWithLength:NSSquareStatusItemLength];
        // The application icon in color, 18 points high.
        NSImage *icon = [NSImage imageNamed:@"MenuBarIcon"]
            ?: [NSImage imageWithSystemSymbolName:@"note.text" accessibilityDescription:nil];
        icon.size = NSMakeSize(18, 18);
        icon.accessibilityDescription = @"DNZ Notepad";
        shared.item.button.image = icon;
        shared.item.button.toolTip = @"DNZ Notepad";
        NSMenu *menu = [NSMenu new];
        menu.delegate = shared;
        shared.item.menu = menu;
    }
    shared.reply = reply;
    id list = [NSJSONSerialization JSONObjectWithData:[NSData dataWithBytes:recent length:size] options:0 error:nil];
    shared.recent = [list isKindOfClass:NSArray.class] ? list : @[];
}
