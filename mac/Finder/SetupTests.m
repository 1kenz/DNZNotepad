#import "WelcomePanel.h"
#import <assert.h>

int main(void) {
    NSString *suite = [@"com.dnz.notepad.tests." stringByAppendingString:NSUUID.UUID.UUIDString];
    NSUserDefaults *settings = [[NSUserDefaults alloc] initWithSuiteName:suite];
    NSURL *installed = [NSURL fileURLWithPath:@"/Applications/DNZ Notepad.app"];
    NSString *identifier = @"com.dnz.notepad";
    assert(canConfigureMac(installed, NO, identifier));
    assert(!canConfigureMac(installed, YES, identifier));
    assert(!canConfigureMac(installed, NO, @"com.dnz.notepad.check.test-gpui-123"));
    assert(!canConfigureMac([NSURL fileURLWithPath:@"/Volumes/DNZ Notepad 0.9.52 (73)/DNZ Notepad.app"], NO, identifier));
    assert(!canConfigureMac([NSURL fileURLWithPath:@"/private/tmp/AppTranslocation/uuid/d/DNZ Notepad.app"], NO, identifier));
    assert(canConfigureMac([NSURL fileURLWithPath:@"/Volumes/Work/Applications/DNZ Notepad.app"], NO, identifier));
    assert(!beginTextSetup(settings, [NSURL fileURLWithPath:@"/Volumes/Setup/DNZ Notepad.app"]));
    assert(!beginTextSetup(settings, [NSURL fileURLWithPath:@"/tmp/DNZ Notepad.app"]));
    assert(beginTextSetup(settings, installed));
    assert(!beginTextSetup(settings, installed));
    [settings removePersistentDomainForName:suite];
    [settings setBool:YES forKey:welcomeCompleted];
    assert(beginTextSetup(settings, [NSURL fileURLWithPath:[NSHomeDirectory()
        stringByAppendingString:@"/Applications/DNZ Notepad.app"]]));
    assert(!beginTextSetup(settings, installed));
    [settings removePersistentDomainForName:suite];
    // A fully configured installation skips onboarding, even on first launch.
    assert(!shouldShowWelcome(NO, YES, YES, YES));
    assert(shouldShowWelcome(NO, YES, YES, NO));
    // Once dismissed, changing the default editor never triggers a reminder.
    assert(!shouldShowWelcome(YES, YES, YES, YES));
    assert(!shouldShowWelcome(YES, YES, YES, NO));
    for (int done = 0; done <= 1; ++done) {
        for (int editor = 0; editor <= 1; ++editor) {
            assert(shouldShowWelcome(done, YES, NO, editor));
            assert(shouldShowWelcome(done, NO, NO, editor));
            assert(shouldShowWelcome(done, NO, YES, editor));
        }
    }
    NSLog(@"First launch and Finder reminder checks passed");
}
