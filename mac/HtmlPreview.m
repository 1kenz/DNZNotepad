#import <AppKit/AppKit.h>
#import <WebKit/WebKit.h>

// Shows an HTML document of the editor in a window of its own (docs/specs/SPEC-0006).
// All files come through this scheme, so the page cannot name a file or server by itself.
static NSString *const Scheme = @"dnz-preview";
static const unsigned long long MaxFile = 32ull * 1024 * 1024;

NSString *nrrTranslated(NSString *label);

// WebKit is loaded with the first preview, which keeps the start of the editor fast.
static Class webkit(NSString *name) {
    static dispatch_once_t once;
    dispatch_once(&once, ^{
        [[NSBundle bundleWithPath:@"/System/Library/Frameworks/WebKit.framework"] load];
    });
    return NSClassFromString(name);
}

static NSString *mimeType(NSString *extension) {
    static NSDictionary *types;
    if (!types) types = @{
        @"html": @"text/html", @"htm": @"text/html", @"xhtml": @"application/xhtml+xml",
        @"css": @"text/css", @"js": @"text/javascript", @"mjs": @"text/javascript", @"json": @"application/json",
        @"map": @"application/json", @"webmanifest": @"application/manifest+json", @"xml": @"application/xml",
        @"txt": @"text/plain", @"wasm": @"application/wasm", @"svg": @"image/svg+xml", @"png": @"image/png",
        @"jpg": @"image/jpeg", @"jpeg": @"image/jpeg", @"gif": @"image/gif", @"webp": @"image/webp",
        @"avif": @"image/avif", @"ico": @"image/x-icon", @"woff": @"font/woff", @"woff2": @"font/woff2",
        @"ttf": @"font/ttf", @"otf": @"font/otf", @"mp3": @"audio/mpeg", @"wav": @"audio/wav",
        @"mp4": @"video/mp4", @"webm": @"video/webm",
    };
    return types[extension.lowercaseString];
}

static BOOL hasHiddenPart(NSString *path) {
    for (NSString *part in path.pathComponents) if ([part hasPrefix:@"."]) return YES;
    return NO;
}

@interface NRRPreviewWindow : NSWindow
@end

@interface NRRPreview : NSObject <NSWindowDelegate, WKNavigationDelegate, WKUIDelegate, WKURLSchemeHandler>
@property(nonatomic, strong) NRRPreviewWindow *window;
@property(nonatomic, strong) WKWebView *web;
@property(nonatomic, strong) NSLayoutConstraint *width;
@property(nonatomic, strong) NSButton *scripts;
@property(nonatomic, strong) NSTextField *notice;
@property(nonatomic, copy) NSString *root;
@property(nonatomic, copy) NSString *page;
@property(nonatomic, copy) NSDictionary<NSString *, NSString *> *files;
@property(nonatomic) BOOL ready;
- (void)reload:(id)sender;
@end

static NRRPreview *shared;

@implementation NRRPreviewWindow
// The menu bar belongs to the editor. Without this, ⌘W here would close a tab there.
- (BOOL)performKeyEquivalent:(NSEvent *)event {
    NSEventModifierFlags flags = event.modifierFlags & NSEventModifierFlagDeviceIndependentFlagsMask;
    if ((flags & ~NSEventModifierFlagCapsLock) == NSEventModifierFlagCommand) {
        NSString *key = event.charactersIgnoringModifiers.lowercaseString;
        if ([key isEqual:@"w"]) { [self performClose:nil]; return YES; }
        if ([key isEqual:@"r"]) { [shared reload:nil]; return YES; }
        if ([key isEqual:@"c"]) return [NSApp sendAction:@selector(copy:) to:nil from:self];
        if ([key isEqual:@"a"]) return [NSApp sendAction:@selector(selectAll:) to:nil from:self];
    }
    return [super performKeyEquivalent:event];
}
@end

@implementation NRRPreview
- (instancetype)init {
    if (!(self = [super init])) return nil;
    WKWebViewConfiguration *setup = [webkit(@"WKWebViewConfiguration") new];
    if (!setup) return nil;
    setup.websiteDataStore = [webkit(@"WKWebsiteDataStore") nonPersistentDataStore];
    setup.defaultWebpagePreferences.allowsContentJavaScript = NO;
    setup.preferences.javaScriptCanOpenWindowsAutomatically = NO;
    [setup setURLSchemeHandler:self forURLScheme:Scheme];
    self.web = [[webkit(@"WKWebView") alloc] initWithFrame:NSMakeRect(0, 0, 900, 640) configuration:setup];
    self.web.navigationDelegate = self;
    self.web.UIDelegate = self;
    self.web.allowsLinkPreview = NO;

    self.window = [[NRRPreviewWindow alloc] initWithContentRect:NSMakeRect(0, 0, 900, 700)
        styleMask:NSWindowStyleMaskTitled | NSWindowStyleMaskClosable | NSWindowStyleMaskMiniaturizable |
            NSWindowStyleMaskResizable backing:NSBackingStoreBuffered defer:YES];
    self.window.releasedWhenClosed = NO;
    self.window.delegate = self;
    self.window.contentMinSize = NSMakeSize(360, 300);

    NSSegmentedControl *sizes = [NSSegmentedControl segmentedControlWithLabels:@[
        nrrTranslated(@"Phone"), nrrTranslated(@"Tablet"), nrrTranslated(@"Full Width")]
        trackingMode:NSSegmentSwitchTrackingSelectOne target:self action:@selector(resize:)];
    sizes.selectedSegment = 2;
    self.scripts = [NSButton checkboxWithTitle:nrrTranslated(@"Run JavaScript") target:self action:@selector(toggleScripts:)];
    NSButton *reload = [NSButton buttonWithImage:[NSImage imageWithSystemSymbolName:@"arrow.clockwise"
        accessibilityDescription:nrrTranslated(@"Reload")] target:self action:@selector(reload:)];
    self.notice = [NSTextField labelWithString:@""];
    self.notice.textColor = NSColor.secondaryLabelColor;
    self.notice.lineBreakMode = NSLineBreakByTruncatingTail;
    [self.notice setContentCompressionResistancePriority:1 forOrientation:NSLayoutConstraintOrientationHorizontal];
    NSStackView *bar = [NSStackView stackViewWithViews:@[reload, sizes, self.scripts, self.notice]];
    bar.edgeInsets = NSEdgeInsetsMake(6, 10, 6, 10);

    NSView *content = self.window.contentView;
    for (NSView *view in @[bar, self.web]) {
        view.translatesAutoresizingMaskIntoConstraints = NO;
        [content addSubview:view];
    }
    self.width = [self.web.widthAnchor constraintEqualToConstant:10000];
    self.width.priority = NSLayoutPriorityDefaultLow;
    [NSLayoutConstraint activateConstraints:@[
        [bar.topAnchor constraintEqualToAnchor:content.topAnchor],
        [bar.leadingAnchor constraintEqualToAnchor:content.leadingAnchor],
        [bar.trailingAnchor constraintLessThanOrEqualToAnchor:content.trailingAnchor],
        [self.web.topAnchor constraintEqualToAnchor:bar.bottomAnchor],
        [self.web.bottomAnchor constraintEqualToAnchor:content.bottomAnchor],
        [self.web.centerXAnchor constraintEqualToAnchor:content.centerXAnchor],
        [self.web.widthAnchor constraintLessThanOrEqualToAnchor:content.widthAnchor],
        self.width,
    ]];
    [self explain:nil];

    // Nothing is loaded before the network is blocked.
    NSString *rules = @"[{\"trigger\":{\"url-filter\":\".*\"},\"action\":{\"type\":\"block\"}},"
        "{\"trigger\":{\"url-filter\":\"^dnz-preview:\"},\"action\":{\"type\":\"ignore-previous-rules\"}},"
        "{\"trigger\":{\"url-filter\":\"^data:\"},\"action\":{\"type\":\"ignore-previous-rules\"}},"
        "{\"trigger\":{\"url-filter\":\"^blob:\"},\"action\":{\"type\":\"ignore-previous-rules\"}}]";
    __weak NRRPreview *weak = self;
    [[webkit(@"WKContentRuleListStore") defaultStore] compileContentRuleListForIdentifier:@"dnz-preview"
        encodedContentRuleList:rules completionHandler:^(WKContentRuleList *list, NSError *error) {
            NRRPreview *preview = weak;
            if (!preview) return;
            if (!list) {
                NSLog(@"HTML preview rules: %@", error);
                [preview explain:@"The HTML preview could not start"];
                return;
            }
            [preview.web.configuration.userContentController addContentRuleList:list];
            preview.ready = YES;
            [preview open];
        }];
    return self;
}

- (BOOL)runsScripts { return self.scripts.state == NSControlStateValueOn; }

- (void)explain:(NSString *)label {
    self.notice.stringValue = nrrTranslated(label ?: self.runsScripts ? @"The internet is off"
        : @"JavaScript and the internet are off");
    self.notice.toolTip = self.notice.stringValue;
}

- (void)open {
    if (!self.ready || !self.page) return;
    NSURLComponents *address = [NSURLComponents new];
    address.scheme = Scheme;
    address.host = @"project";
    address.path = [@"/" stringByAppendingString:self.page];
    [self.web loadRequest:[NSURLRequest requestWithURL:address.URL]];
}

- (void)reload:(id)sender {
    if (self.web.URL) [self.web reload]; else [self open];
}

- (void)resize:(NSSegmentedControl *)sender {
    self.width.constant = sender.selectedSegment == 0 ? 390 : sender.selectedSegment == 1 ? 820 : 10000;
}

- (void)toggleScripts:(id)sender {
    [self explain:nil];
    [self reload:nil];
}

- (void)windowWillClose:(NSNotification *)notification {
    [self.web stopLoading];
    self.web.navigationDelegate = nil;
    self.web.UIDelegate = nil;
    [self.web removeFromSuperview];
    self.web = nil;
    if (shared == self) dispatch_async(dispatch_get_main_queue(), ^{ if (shared == self) shared = nil; });
}

// MARK: Files

/// The contents of an address, or nil. Text of open tabs wins over the file on disk.
- (NSData *)read:(NSString *)name type:(NSString **)type {
    *type = mimeType(name.pathExtension);
    if (!*type) return nil;
    NSString *text = self.files[name];
    if (text) return [text dataUsingEncoding:NSUTF8StringEncoding];
    if (!self.root.length || hasHiddenPart(name)) return nil;
    char resolved[PATH_MAX];
    if (!realpath([self.root stringByAppendingPathComponent:name].fileSystemRepresentation, resolved)) return nil;
    NSString *path = [NSFileManager.defaultManager stringWithFileSystemRepresentation:resolved length:strlen(resolved)];
    NSString *inside = [self.root hasSuffix:@"/"] ? self.root : [self.root stringByAppendingString:@"/"];
    if (![path hasPrefix:inside] || hasHiddenPart([path substringFromIndex:inside.length])) return nil;
    if (!mimeType(path.pathExtension)) return nil;
    NSDictionary *info = [NSFileManager.defaultManager attributesOfItemAtPath:path error:nil];
    if (![info.fileType isEqual:NSFileTypeRegular] || info.fileSize > MaxFile) return nil;
    return [NSData dataWithContentsOfFile:path];
}

- (void)webView:(WKWebView *)web startURLSchemeTask:(id<WKURLSchemeTask>)task {
    NSURL *address = task.request.URL;
    NSString *name = address.path ?: @"/";
    while ([name hasPrefix:@"/"]) name = [name substringFromIndex:1];
    if (!name.length || [address.absoluteString hasSuffix:@"/"]) name = [name stringByAppendingPathComponent:@"index.html"];
    NSString *type = nil;
    BOOL allowed = [address.host isEqual:@"project"] && [task.request.HTTPMethod isEqual:@"GET"];
    NSData *data = allowed ? [self read:name type:&type] : nil;
    BOOL text = [type hasPrefix:@"text/"] || [type hasSuffix:@"json"] || [type hasSuffix:@"xml"];
    NSString *scripts = self.runsScripts ? @"dnz-preview: 'unsafe-inline' 'unsafe-eval' blob:" : @"'none'";
    NSDictionary *headers = @{
        @"Content-Type": !data ? @"text/plain" : text ? [type stringByAppendingString:@"; charset=utf-8"] : type,
        @"Cache-Control": @"no-store",
        @"X-Content-Type-Options": @"nosniff",
        @"X-DNS-Prefetch-Control": @"off",
        @"Content-Security-Policy": [NSString stringWithFormat:@"default-src dnz-preview: data: blob:; "
            "style-src dnz-preview: 'unsafe-inline' data:; script-src %@; connect-src dnz-preview: data: blob:; "
            "form-action 'none'; base-uri dnz-preview:", scripts],
    };
    [task didReceiveResponse:[[NSHTTPURLResponse alloc] initWithURL:address statusCode:data ? 200 : 404
        HTTPVersion:@"HTTP/1.1" headerFields:headers]];
    [task didReceiveData:data ?: [@"Not found" dataUsingEncoding:NSUTF8StringEncoding]];
    [task didFinish];
}

// Every answer above is complete before this can be called.
- (void)webView:(WKWebView *)web stopURLSchemeTask:(id<WKURLSchemeTask>)task {}

// MARK: Navigation

- (void)webView:(WKWebView *)web decidePolicyForNavigationAction:(WKNavigationAction *)action
    preferences:(WKWebpagePreferences *)preferences
    decisionHandler:(void (^)(WKNavigationActionPolicy, WKWebpagePreferences *))decide {
    preferences.allowsContentJavaScript = self.runsScripts;
    NSURL *address = action.request.URL;
    NSString *scheme = address.scheme.lowercaseString;
    if ([scheme isEqual:Scheme] || (action.targetFrame && !action.targetFrame.isMainFrame &&
                                    [@[@"about", @"data", @"blob"] containsObject:scheme])) {
        if (action.targetFrame) { decide(WKNavigationActionPolicyAllow, preferences); return; }
        decide(WKNavigationActionPolicyCancel, preferences);
        [web loadRequest:action.request]; // a link that asks for a new window
        return;
    }
    decide(WKNavigationActionPolicyCancel, preferences);
    // With scripts, an address could carry what the page read from the project.
    if (!self.runsScripts && action.navigationType == WKNavigationTypeLinkActivated &&
        [@[@"http", @"https", @"mailto"] containsObject:scheme]) {
        [NSWorkspace.sharedWorkspace openURL:address];
    } else {
        [self explain:@"This link was not opened"];
    }
}

- (void)webView:(WKWebView *)web decidePolicyForNavigationResponse:(WKNavigationResponse *)response
    decisionHandler:(void (^)(WKNavigationResponsePolicy))decide {
    decide(response.canShowMIMEType ? WKNavigationResponsePolicyAllow : WKNavigationResponsePolicyCancel);
}

- (void)webView:(WKWebView *)web didFinishNavigation:(WKNavigation *)navigation {
    NSString *name = web.URL.lastPathComponent;
    self.window.title = [NSString stringWithFormat:@"%@ — %@", name.length ? name : self.page.lastPathComponent,
        nrrTranslated(@"HTML Preview")];
}

- (WKWebView *)webView:(WKWebView *)web createWebViewWithConfiguration:(WKWebViewConfiguration *)configuration
    forNavigationAction:(WKNavigationAction *)action windowFeatures:(WKWindowFeatures *)features {
    return nil;
}

- (void)webView:(WKWebView *)web requestMediaCapturePermissionForOrigin:(WKSecurityOrigin *)origin
    initiatedByFrame:(WKFrameInfo *)frame type:(WKMediaCaptureType)type
    decisionHandler:(void (^)(WKPermissionDecision))decide {
    decide(WKPermissionDecisionDeny);
}
@end

int32_t nrr_html_preview_visible(void) { return shared.web != nil; }

/// The bytes are JSON: {"root": folder or "", "page": name, "files": {name: text}}. Names are relative to the root.
/// `show` opens or raises the window, otherwise an open preview takes the new texts.
int32_t nrr_html_preview(const uint8_t *bytes, size_t size, int32_t show) {
    if (!show && !shared.web) return 0;
    NSDictionary *value = [NSJSONSerialization JSONObjectWithData:[NSData dataWithBytes:bytes length:size] options:0 error:nil];
    if (![value isKindOfClass:NSDictionary.class]) return 0;
    BOOL first = !shared.web;
    if (first) shared = [NRRPreview new];
    if (!shared) return 0;
    BOOL other = ![shared.page isEqual:value[@"page"]] || ![shared.root isEqual:value[@"root"]];
    shared.root = value[@"root"];
    shared.page = value[@"page"];
    shared.files = value[@"files"];
    if (other) {
        shared.scripts.state = NSControlStateValueOff;
        [shared explain:nil];
        [shared open];
    } else if (shared.ready) {
        [shared reload:nil];
    }
    if (show) {
        if (first) {
            NSWindow *editor = NSApp.mainWindow;
            if (editor && ![shared.window setFrameUsingName:@"HTMLPreview"]) {
                NSRect screen = editor.screen.visibleFrame, frame = shared.window.frame;
                frame.origin.x = MIN(NSMaxX(editor.frame), NSMaxX(screen) - frame.size.width);
                frame.origin.y = MAX(NSMinY(screen), NSMaxY(editor.frame) - frame.size.height);
                [shared.window setFrame:frame display:NO];
            }
            shared.window.frameAutosaveName = @"HTMLPreview";
        }
        [shared.window makeKeyAndOrderFront:nil];
    }
    return 1;
}
