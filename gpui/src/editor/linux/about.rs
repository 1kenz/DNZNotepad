//! Product and system information, which AppKit has panels for.
use super::*;

const PROJECT: &str = "https://github.com/0xymg/notepadrr";

// The packaging script knows the number.
fn build() -> &'static str {
    option_env!("NRR_BUILD").unwrap_or("dev")
}

pub(in crate::editor) fn about(w: &mut Window, cx: &mut App) {
    let tr = i18n::labels();
    let description =
        tr("An independent project bringing the Notepad++ experience to Linux in Rust.");
    let version = tr("Version");
    let detail = format!(
        "{version} {} ({})\n\n{description}\n\nBased on NotepadRR (MIT) · github.com/0xymg/notepadrr",
        env!("CARGO_PKG_VERSION"),
        build()
    );
    let answer = w.prompt(
        PromptLevel::Info,
        "DNZ Notepad",
        Some(&detail),
        &[i18n::answer("OK"), PromptButton::new("GitHub")],
        cx,
    );
    cx.spawn(async move |cx| {
        if let Ok(1) = answer.await {
            cx.update(|cx| cx.open_url(PROJECT));
        }
    })
    .detach();
}

fn system() -> String {
    let release = std::fs::read_to_string("/etc/os-release").unwrap_or_default();
    release
        .lines()
        .find_map(|line| line.strip_prefix("PRETTY_NAME="))
        .map_or("Linux", |name| name.trim_matches('"'))
        .to_owned()
}

/// Only what the program can do and where it runs. Never the files of the user.
pub(in crate::editor) fn debug_info(w: &mut Window, cx: &mut App) {
    let report = format!(
        "DNZ Notepad {} (build {})\n{} · {}\nDisplay: {}\nUI: {}\nSyntax highlighting: {}\nLanguage modes: {}\nEncodings: {}",
        env!("CARGO_PKG_VERSION"),
        build(),
        system(),
        std::env::consts::ARCH,
        cx.compositor_name(),
        i18n::language().code(),
        if cfg!(feature = "syntax") {
            "on"
        } else {
            "off"
        },
        languages::MODES.len() - 2,
        Encoding::ALL.len(),
    );
    let title = i18n::labels()("Debug Info");
    let answers = [i18n::answer("OK"), i18n::answer("Copy to Clipboard")];
    let answer = w.prompt(PromptLevel::Info, title, Some(&report), &answers, cx);
    cx.spawn(async move |cx| {
        if let Ok(1) = answer.await {
            cx.update(|cx| cx.write_to_clipboard(ClipboardItem::new_string(report)));
        }
    })
    .detach();
}
