// Run by scripts/test-html-preview.sh on a Mac. Shows real pages and checks the rules of SPEC-0006.
#include "HtmlPreview.m"

NSString *nrrTranslated(NSString *label) { return label; }

static void spin(double seconds) {
    [NSRunLoop.currentRunLoop runUntilDate:[NSDate dateWithTimeIntervalSinceNow:seconds]];
}

static void check(BOOL ok, NSString *what) {
    printf("%s %s\n", ok ? "ok  " : "FAIL", what.UTF8String);
    if (!ok) exit(1);
}

static void until(NSString *what, BOOL (^done)(void)) {
    NSDate *limit = [NSDate dateWithTimeIntervalSinceNow:15];
    while (!done() && limit.timeIntervalSinceNow > 0) spin(0.05);
    check(done(), what);
}

/// Runs in a world of its own, which works while the scripts of the page are off.
static NSString *ask(NSString *script) {
    __block NSString *answer = nil;
    [shared.web evaluateJavaScript:script inFrame:nil inContentWorld:[NSClassFromString(@"WKContentWorld") defaultClientWorld]
        completionHandler:^(id value, NSError *error) { answer = value ? [value description] : @"(none)"; }];
    NSDate *limit = [NSDate dateWithTimeIntervalSinceNow:5];
    while (!answer && limit.timeIntervalSinceNow > 0) spin(0.02);
    return answer ?: @"(timeout)";
}

static void preview(NSString *root, NSDictionary *files, BOOL show) {
    NSData *data = [NSJSONSerialization dataWithJSONObject:@{@"root": root, @"page": @"pages/index.html", @"files": files}
        options:0 error:nil];
    check(nrr_html_preview(data.bytes, data.length, show), show ? @"the preview opens" : @"the preview takes new text");
}

int main(int argc, const char **argv) {
    @autoreleasepool {
        NSString *root = @(argv[1]), *server = @(argv[2]);
        [NSApplication sharedApplication];
        NSApp.activationPolicy = NSApplicationActivationPolicyAccessory;
        check(!nrr_html_preview_visible(), @"nothing is open at first");
        NSString *html = [NSString stringWithFormat:@"<!doctype html><link rel=stylesheet href='../style.css'>"
            "<h1 id=h>Grüße</h1><img id=local src='../logo.png'><img id=remote src='%@/image'>"
            "<iframe src='%@/frame'></iframe><img id=hidden src='../.hidden/logo.png'><img id=out src='../link.png'>"
            "<script>document.title='ran';fetch('%@/fetch').catch(()=>{});"
            "fetch('../.env.json').then(r=>document.body.dataset.env=r.status);"
            "fetch('../data.json').then(r=>r.json()).then(j=>document.body.dataset.json=j.ok);"
            "try{new WebSocket('%@'.replace('http','ws'))}catch(e){}</script>", server, server, server, server];
        NSString *color = @"getComputedStyle(document.getElementById('h')).color";
        preview(root, @{@"pages/index.html": html}, YES);
        until(@"the page is loaded", ^BOOL { return [ask(@"document.getElementById('h')?.textContent") isEqual:@"Grüße"]; });
        until(@"the style sheet comes from the disk", ^BOOL { return [ask(color) isEqual:@"rgb(255, 0, 0)"]; });
        until(@"a local picture appears", ^BOOL { return [ask(@"document.getElementById('local').naturalWidth") intValue] > 0; });
        check([ask(@"document.getElementById('hidden').naturalWidth") intValue] == 0, @"hidden files stay closed");
        check([ask(@"document.getElementById('out').naturalWidth") intValue] == 0, @"links out of the project stay closed");
        check(![ask(@"document.title") isEqual:@"ran"], @"scripts are off");
        preview(root, @{@"pages/index.html": html, @"style.css": @"#h{color:rgb(0,0,255)}"}, NO);
        until(@"unsaved styles win over the file", ^BOOL { return [ask(color) isEqual:@"rgb(0, 0, 255)"]; });
        [shared.scripts performClick:nil];
        until(@"scripts run when asked", ^BOOL { return [ask(@"document.title") isEqual:@"ran"]; });
        until(@"scripts read project files", ^BOOL { return [ask(@"document.body.dataset.json") isEqual:@"true"]; });
        until(@"scripts cannot read hidden files", ^BOOL { return [ask(@"document.body.dataset.env") isEqual:@"404"]; });
        spin(1);
        [shared.window performClose:nil];
        spin(0.3);
        check(!nrr_html_preview_visible(), @"closing ends the preview");
    }
    return 0;
}
