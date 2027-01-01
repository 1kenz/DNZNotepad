#!/bin/bash
set -euo pipefail
app=$1
plugin="$app/Contents/PlugIns/DNZNotepadPreview.appex"
name=$(plutil -extract CFBundleExecutable raw "$app/Contents/Info.plist")
mkdir -p "$plugin/Contents/MacOS"
xcrun clang -arch "$(lipo -archs "$app/Contents/MacOS/$name")" -Os -Wall -Wextra -Werror -fobjc-arc -fblocks -fapplication-extension \
    -mmacosx-version-min=14.0 -framework Foundation -framework UniformTypeIdentifiers \
    -framework QuickLookUI -Wl,-e,_NSExtensionMain mac/QuickLook/{PreviewProvider,TextPreview}.m \
    -o "$plugin/Contents/MacOS/DNZNotepadPreview"
python3 - "$app/Contents/Info.plist" "$plugin/Contents/Info.plist" <<'PY'
import plistlib, sys
from pathlib import Path
app = plistlib.loads(Path(sys.argv[1]).read_bytes())
types = [uti for entry in app["CFBundleDocumentTypes"] for uti in entry["LSItemContentTypes"]]
# Leave image and potentially binary property-list previews to the system.
types = [uti for uti in types if uti not in ("public.svg-image", "com.apple.property-list")]
types.append("public.utf16-external-plain-text")
info = {key: app[key] for key in ("CFBundleVersion", "CFBundleShortVersionString", "NRRReleaseVersion", "LSMinimumSystemVersion")}
info.update({
    "CFBundleName": "DNZNotepadPreview",
    "CFBundleDisplayName": app["CFBundleDisplayName"] + " Quick Look",
    "CFBundleExecutable": "DNZNotepadPreview",
    "CFBundleIdentifier": app["CFBundleIdentifier"] + ".quicklook",
    "CFBundlePackageType": "XPC!",
    "NSExtension": {
        "NSExtensionPointIdentifier": "com.apple.quicklook.preview",
        "NSExtensionPrincipalClass": "NRRTextPreviewProvider",
        "NSExtensionAttributes": {
            "QLIsDataBasedPreview": True,
            "QLSupportsSearchableItems": False,
            "QLSupportedContentTypes": types,
        },
    },
})
Path(sys.argv[2]).write_bytes(plistlib.dumps(info))
PY
plutil -lint "$plugin/Contents/Info.plist"
codesign --force --sign - --options runtime --entitlements mac/QuickLook/Extension.entitlements "$plugin"
codesign --verify --strict "$plugin"
