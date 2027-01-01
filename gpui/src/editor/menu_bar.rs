//! The icon in the macOS menu bar with quick commands. AppKit draws it, this side runs them.
use super::*;
use rspad::formats::{self, Tool};
use std::sync::OnceLock;

const RECENT: usize = 5;
static COMMANDS: OnceLock<async_channel::Sender<Command>> = OnceLock::new();

#[derive(Debug, PartialEq, Eq)]
enum Command {
    New,
    NewFromClipboard,
    Open,
    Recent(PathBuf),
    FormatClipboard,
    CheckUpdates,
    Settings,
    Show,
    Quit,
}

/// The numbers are shared with `mac/StatusItem.m`.
fn command(id: i32, path: Option<PathBuf>) -> Option<Command> {
    Some(match id {
        1 => Command::New,
        2 => Command::NewFromClipboard,
        3 => Command::Open,
        4 => Command::Recent(path.filter(|path| path.is_absolute())?),
        5 => Command::FormatClipboard,
        6 => Command::CheckUpdates,
        7 => Command::Settings,
        8 => Command::Show,
        9 => Command::Quit,
        _ => return None,
    })
}

pub(super) fn register(cx: &mut App) {
    let (sender, receiver) = async_channel::unbounded();
    if COMMANDS.set(sender).is_err() {
        return;
    }
    cx.spawn(async move |cx| {
        while let Ok(command) = receiver.recv().await {
            cx.update(|cx| desktop::in_front(cx, |pad, w, cx| pad.menu_bar(command, w, cx)));
        }
    })
    .detach();
}

impl Pad {
    fn menu_bar(&mut self, command: Command, w: &mut Window, cx: &mut Context<Self>) {
        if self.loading() {
            return;
        }
        if command != Command::FormatClipboard {
            cx.activate(true);
            w.activate_window();
        }
        match command {
            Command::New => self.insert(None, String::new(), w, cx),
            Command::NewFromClipboard => match clipboard(cx) {
                Some(text) => self
                    .receive_item(rspad::cli::Item::Text(text), w, cx)
                    .detach(),
                None => self.status = "The clipboard has no text".into(),
            },
            Command::Open => self.choose("", w, cx),
            Command::Recent(path) => self
                .receive_item(rspad::cli::Item::File(path, None), w, cx)
                .detach(),
            Command::FormatClipboard => self.format_clipboard(w, cx),
            Command::CheckUpdates => self.check_updates(true, cx),
            Command::Settings if self.settings.visible => {}
            Command::Settings => self.toggle_settings(w, cx),
            Command::Show => {}
            Command::Quit => w.dispatch_action(Box::new(Quit), cx),
        }
        cx.notify();
    }

    /// Stays in the background. Only an error needs the window.
    fn format_clipboard(&mut self, w: &mut Window, cx: &mut Context<Self>) {
        let result = clipboard(cx)
            .ok_or_else(|| "The clipboard has no text".to_owned())
            .and_then(|text| formats::apply(Tool::JsonFormat, &text, "    ", "\n"));
        self.status = match result {
            Ok(text) => {
                cx.write_to_clipboard(ClipboardItem::new_string(text.unwrap_or_default()));
                "Formatted the JSON in the clipboard".into()
            }
            Err(message) => {
                cx.activate(true);
                w.activate_window();
                message
            }
        };
    }

    pub(super) fn refresh_menu_bar(&self) {
        let recent: Vec<_> = self
            .workspace
            .recent
            .iter()
            .filter_map(|entry| entry.path.to_str())
            .take(RECENT)
            .collect();
        show(self.settings.extra.menu_bar, &recent);
    }
}

fn clipboard(cx: &App) -> Option<String> {
    cx.read_from_clipboard()
        .and_then(|item| item.text())
        .filter(|text| !text.is_empty())
}

#[cfg(target_os = "macos")]
fn show(visible: bool, recent: &[&str]) {
    use std::ffi::{CStr, OsStr, c_char};
    use std::os::unix::ffi::OsStrExt;
    unsafe extern "C" {
        fn nrr_status_item(
            visible: i32,
            recent: *const u8,
            size: usize,
            reply: extern "C" fn(i32, *const c_char),
        );
    }
    extern "C" fn reply(id: i32, path: *const c_char) {
        // SAFETY: AppKit passes NULL or a path that outlives this call.
        let path = (!path.is_null()).then(|| {
            PathBuf::from(OsStr::from_bytes(
                unsafe { CStr::from_ptr(path) }.to_bytes(),
            ))
        });
        if let (Some(command), Some(sender)) = (command(id, path), COMMANDS.get()) {
            let _ = sender.try_send(command);
        }
    }
    let data = serde_json::to_vec(recent).expect("list of strings");
    // SAFETY: the call reads the bytes before it returns and runs on the main thread.
    unsafe { nrr_status_item(visible.into(), data.as_ptr(), data.len(), reply) }
}
/// Other systems have no such icon here. Tests still cover the commands.
#[cfg(not(target_os = "macos"))]
fn show(_: bool, _: &[&str]) {
    let _ = command;
}

#[cfg(test)]
mod tests {
    use super::{Command, command};

    #[test]
    fn numbers_match_the_commands_and_paths_are_absolute() {
        assert_eq!(command(1, None), Some(Command::New));
        assert_eq!(command(9, None), Some(Command::Quit));
        assert_eq!(command(0, None), None);
        assert_eq!(command(10, None), None);
        assert_eq!(command(4, None), None);
        assert_eq!(command(4, Some("a.txt".into())), None);
        assert_eq!(
            command(4, Some("/a.txt".into())),
            Some(Command::Recent("/a.txt".into()))
        );
    }
}
// ref: 9d3849405b7c55b337717641736e4f32
