//! Updates by the DNZ update standard: a check at most once a day, a download only if the user
//! wants it, and an installation that the user starts and finishes.
use super::*;
use rspad::update::{self, Expected, Release};
use semver::Version;
use std::path::Path;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

mod transport;

const CURRENT: &str = env!("CARGO_PKG_VERSION");
const APP: &str = "com.dnz.notepad";
const KEYS: &str = include_str!("../../../update-keys.txt");
const FEEDS: &str = "https://raw.githubusercontent.com/1kenz/dnz-releases/main/com.dnz.notepad";
const PLATFORM: &str = match (cfg!(target_os = "macos"), cfg!(target_arch = "aarch64")) {
    (true, true) => "macos-arm64",
    (true, false) => "macos-x86_64",
    (false, true) => "linux-arm64",
    (false, false) => "linux-x86_64",
};
const DAY: u64 = 24 * 60 * 60;
const RECHECK: Duration = Duration::from_secs(60 * 60);

#[derive(Debug, PartialEq, Eq)]
pub(super) enum Failure {
    Unreachable,
    Unverified,
}

#[derive(Default, Debug, PartialEq, Eq)]
pub(super) enum State {
    #[default]
    Idle,
    /// Ask once before the first automatic check.
    Consent,
    Checking {
        manual: bool,
    },
    Current,
    Available(Release),
    Downloading(Release),
    Ready(Release, PathBuf),
    Opened,
    Failed(Failure),
}

impl State {
    /// A check must not replace a download or its result.
    fn busy(&self) -> bool {
        matches!(
            self,
            Self::Checking { .. } | Self::Downloading(_) | Self::Ready(..)
        )
    }
}

fn keys() -> Vec<[u8; 32]> {
    update::keys(KEYS).unwrap_or_default()
}

pub(super) fn has_source() -> bool {
    !keys().is_empty()
}

fn now() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |time| time.as_secs())
}

/// A clock that was set back must not stop the checks for good.
fn due(last: u64, now: u64) -> bool {
    now < last || now - last >= DAY
}

fn folder() -> Option<PathBuf> {
    let home = PathBuf::from(std::env::var_os("HOME")?);
    home.is_absolute().then(|| {
        home.join(if cfg!(target_os = "macos") {
            "Library/Caches/com.dnz.notepad/updates"
        } else {
            ".cache/dnznotepad/updates"
        })
    })
}

fn private_folder() -> Result<PathBuf, Failure> {
    use std::os::unix::fs::{DirBuilderExt, PermissionsExt};
    let folder = folder().ok_or(Failure::Unreachable)?;
    std::fs::DirBuilder::new()
        .recursive(true)
        .mode(0o700)
        .create(&folder)
        .and_then(|()| std::fs::set_permissions(&folder, PermissionsExt::from_mode(0o700)))
        .map_err(|_| Failure::Unreachable)?;
    Ok(folder)
}

fn check(beta: bool, proxy: Option<&str>) -> Result<Option<Release>, Failure> {
    let channel = if beta { "beta" } else { "stable" };
    let file =
        tempfile::NamedTempFile::new_in(private_folder()?).map_err(|_| Failure::Unreachable)?;
    transport::fetch(
        &format!("{FEEDS}/{channel}.json"),
        file.path(),
        update::MAX_FEED as u64,
        20,
        proxy,
    )
    .map_err(|()| Failure::Unreachable)?;
    let size = file.path().metadata().map_or(u64::MAX, |data| data.len());
    if size > update::MAX_FEED as u64 {
        return Err(Failure::Unverified);
    }
    let raw = std::fs::read(file.path()).map_err(|_| Failure::Unreachable)?;
    let current = Version::parse(CURRENT).map_err(|_| Failure::Unverified)?;
    update::read_feed(
        &raw,
        &Expected {
            app: APP,
            platform: PLATFORM,
            current: &current,
            keys: &keys(),
        },
    )
    .map_err(|_| Failure::Unverified)
}

fn target(folder: &Path, release: &Release) -> PathBuf {
    folder.join(format!("DNZNotepad-{}.dmg", release.version))
}

fn download(release: &Release, proxy: Option<&str>) -> Result<PathBuf, Failure> {
    let folder = private_folder()?;
    let target = target(&folder, release);
    if update::check_file(&target, &release.file).is_ok() {
        return Ok(target);
    }
    // Only this module writes here, and older downloads are of no use any more.
    for entry in std::fs::read_dir(&folder).into_iter().flatten().flatten() {
        let _ = std::fs::remove_file(entry.path());
    }
    let part = tempfile::NamedTempFile::new_in(&folder).map_err(|_| Failure::Unreachable)?;
    transport::fetch(
        &release.file.url,
        part.path(),
        release.file.size,
        30 * 60,
        proxy,
    )
    .map_err(|()| Failure::Unreachable)?;
    // The temporary file deletes itself on each of the errors below.
    update::check_file(part.path(), &release.file).map_err(|_| Failure::Unverified)?;
    quarantine(part.path())?;
    part.persist(&target).map_err(|_| Failure::Unreachable)?;
    Ok(target)
}

/// Downloads by curl carry no mark, and without it macOS would skip the Gatekeeper check.
#[cfg(target_os = "macos")]
fn quarantine(path: &Path) -> Result<(), Failure> {
    use std::ffi::CString;
    use std::os::unix::ffi::OsStrExt;
    let path = CString::new(path.as_os_str().as_bytes()).map_err(|_| Failure::Unverified)?;
    let value = format!("0081;{:x};DNZ Notepad;", now());
    // SAFETY: both strings are NUL-terminated and the value has the given length.
    let result = unsafe {
        libc::setxattr(
            path.as_ptr(),
            c"com.apple.quarantine".as_ptr(),
            value.as_ptr().cast(),
            value.len(),
            0,
            0,
        )
    };
    if result == 0 {
        Ok(())
    } else {
        Err(Failure::Unverified)
    }
}
#[cfg(not(target_os = "macos"))]
fn quarantine(_: &Path) -> Result<(), Failure> {
    Ok(())
}

impl Pad {
    fn proxy(&self) -> Option<String> {
        let (host, port) = self.settings.extra.proxy_parts().ok().flatten()?;
        Some(format!("http://{host}:{port}"))
    }

    pub(super) fn start_update_check(&mut self, cx: &mut Context<Self>) {
        if cfg!(feature = "diagnostics") || !has_source() {
            return;
        }
        cx.spawn(async move |view, cx| {
            loop {
                let again = view.update(cx, |pad, cx| {
                    // One window asks and checks for all of them.
                    if pad.peers(cx).is_empty() {
                        pad.check_updates(false, cx);
                    }
                });
                if again.is_err() {
                    break;
                }
                cx.background_executor().timer(RECHECK).await;
            }
        })
        .detach();
    }

    pub(super) fn check_updates(&mut self, manual: bool, cx: &mut Context<Self>) {
        if !has_source() {
            if manual {
                self.status = "This build has no update source".into();
                cx.notify();
            }
            return;
        }
        if self.updates.busy() || (manual && self.loading()) {
            return;
        }
        let options = self.settings.extra.updates.clone();
        if !manual {
            match options.check {
                None => {
                    self.updates = State::Consent;
                    cx.notify();
                    return;
                }
                Some(false) => return,
                Some(true) if !due(options.last, now()) => return,
                Some(true) => {}
            }
        }
        self.updates = State::Checking { manual };
        cx.notify();
        let proxy = self.proxy();
        cx.spawn(async move |view, cx| {
            let result = cx
                .background_spawn(async move { check(options.beta, proxy.as_deref()) })
                .await;
            let _ = view.update(cx, |pad, cx| pad.checked(manual, result, cx));
        })
        .detach();
    }

    fn checked(
        &mut self,
        manual: bool,
        result: Result<Option<Release>, Failure>,
        cx: &mut Context<Self>,
    ) {
        if result.is_ok() {
            self.change_desktop(cx, |options| options.updates.last = now());
        }
        let options = &self.settings.extra.updates;
        self.updates = match result {
            Ok(Some(release)) if manual || !options.skips(&release.version.to_string()) => {
                let download = options.download;
                self.updates = State::Available(release);
                if download {
                    self.download_update(cx);
                }
                cx.notify();
                return;
            }
            Ok(_) if manual => State::Current,
            Err(failure) if manual => State::Failed(failure),
            _ => State::Idle,
        };
        cx.notify();
    }

    fn download_update(&mut self, cx: &mut Context<Self>) {
        let State::Available(release) = std::mem::take(&mut self.updates) else {
            return;
        };
        self.updates = State::Downloading(release.clone());
        cx.notify();
        let proxy = self.proxy();
        cx.spawn(async move |view, cx| {
            let wanted = release.clone();
            let result = cx
                .background_spawn(async move { download(&wanted, proxy.as_deref()) })
                .await;
            let _ = view.update(cx, |pad, cx| {
                pad.updates = match result {
                    Ok(path) => State::Ready(release, path),
                    Err(failure) => State::Failed(failure),
                };
                cx.notify();
            });
        })
        .detach();
    }

    /// Opens the disk image. Replacing the application stays with the user.
    fn open_update(&mut self, cx: &mut Context<Self>) {
        let State::Ready(release, path) = std::mem::take(&mut self.updates) else {
            return;
        };
        cx.notify();
        cx.spawn(async move |view, cx| {
            let image = path.clone();
            let intact = cx
                .background_spawn(async move {
                    let result = update::check_file(&image, &release.file);
                    if result.is_err() {
                        let _ = std::fs::remove_file(&image);
                    }
                    result.is_ok()
                })
                .await;
            let _ = view.update(cx, |pad, cx| {
                pad.updates = match url::Url::from_file_path(&path) {
                    Ok(url) if intact => {
                        cx.open_url(url.as_str());
                        State::Opened
                    }
                    _ => State::Failed(Failure::Unverified),
                };
                cx.notify();
            });
        })
        .detach();
    }

    fn update_message(&self) -> Option<String> {
        let tr = i18n::labels();
        Some(match &self.updates {
            State::Idle | State::Checking { manual: false } => return None,
            State::Consent => {
                tr("Check GitHub for updates once a day? Nothing is installed without your click.")
                    .to_owned()
            }
            State::Checking { manual: true } => {
                format!("{}   ·   {CURRENT}", tr("Checking for updates…"))
            }
            State::Current => i18n::fill("DNZ Notepad {} is up to date.", &[CURRENT]),
            State::Available(release) => i18n::fill(
                "DNZ Notepad {0} is available. You have {1}.",
                &[&release.version.to_string(), CURRENT],
            ),
            State::Downloading(release) => i18n::fill(
                "Downloading DNZ Notepad {}…",
                &[&release.version.to_string()],
            ),
            State::Ready(release, _) => i18n::fill(
                "DNZ Notepad {} is downloaded and verified.",
                &[&release.version.to_string()],
            ),
            State::Opened => {
                tr("Quit DNZ Notepad, then drag the new version into Applications.").to_owned()
            }
            State::Failed(Failure::Unreachable) if self.settings.extra.proxy.is_some() => {
                tr("Update failed. Check Preferences → MISC. → Updater proxy.").to_owned()
            }
            State::Failed(Failure::Unreachable) => {
                tr("Couldn’t check for updates. Try again later.").to_owned()
            }
            State::Failed(Failure::Unverified) => {
                tr("The update could not be verified and was discarded.").to_owned()
            }
        })
    }

    fn close_update(&mut self, cx: &mut Context<Self>) {
        self.updates = State::Idle;
        cx.notify();
    }

    pub(super) fn update_banner(
        &self,
        colors: chrome::Colors,
        cx: &Context<Self>,
    ) -> Option<impl IntoElement + use<>> {
        let message = self.update_message()?;
        let chrome::Colors {
            soft,
            line,
            ink,
            bg,
            ..
        } = colors;
        let tr = i18n::labels();
        let button = |label: &'static str| {
            div()
                .id(label)
                .role(Role::Button)
                .aria_label(tr(label))
                .flex_shrink_0()
                .cursor_pointer()
                .px_2()
                .py_1()
                .rounded_md()
                .hover(move |s| s.bg(rgb(line)))
                .child(tr(label))
        };
        let main = |label: &'static str| {
            button(label)
                .bg(rgb(ink))
                .text_color(rgb(bg))
                .hover(move |s| s.bg(rgb(ink)).opacity(0.85))
        };
        let later = |label| button(label).on_click(cx.listener(|p, _, _, cx| p.close_update(cx)));
        let notes = |release: &Release| {
            let url = release.notes_url.clone();
            button("Release Notes").on_click(move |_, _, cx| cx.open_url(&url))
        };
        let answer = |label, allow: bool| {
            if allow { main(label) } else { button(label) }.on_click(cx.listener(
                move |p, _, _, cx| {
                    p.change_desktop(cx, |options| options.updates.check = Some(allow));
                    p.close_update(cx);
                    if allow {
                        p.check_updates(false, cx);
                    }
                },
            ))
        };
        let bar = div()
            .flex()
            .flex_wrap()
            .flex_shrink_0()
            .items_center()
            .gap_2()
            .px_3()
            .py_2()
            .bg(rgb(soft))
            .border_b_1()
            .border_color(rgb(line))
            .child(
                div()
                    .size(px(7.))
                    .flex_shrink_0()
                    .rounded_full()
                    .bg(rgb(0xef762c)),
            )
            .child(
                div()
                    .flex_1()
                    .min_w(px(200.))
                    .font_weight(FontWeight::MEDIUM)
                    .child(message),
            );
        Some(match &self.updates {
            State::Consent => bar
                .child(answer("Allow", true))
                .child(answer("Don’t Check", false)),
            State::Available(release) => {
                let version = release.version.to_string();
                bar.child(
                    main("Download").on_click(cx.listener(|p, _, _, cx| p.download_update(cx))),
                )
                .child(notes(release))
                .child(
                    button("Skip This Version").on_click(cx.listener(move |p, _, _, cx| {
                        p.change_desktop(cx, |options| {
                            options.updates.skipped = Some(version.clone())
                        });
                        p.close_update(cx);
                    })),
                )
                .child(later("Later"))
            }
            State::Ready(release, _) => bar
                .child(main("Install…").on_click(cx.listener(|p, _, _, cx| p.open_update(cx))))
                .child(notes(release))
                .child(later("Later")),
            State::Failed(_) => bar
                .child(
                    button("Retry").on_click(cx.listener(|p, _, _, cx| p.check_updates(true, cx))),
                )
                .child(later("Dismiss")),
            State::Current | State::Opened => bar.child(later("Dismiss")),
            State::Idle | State::Checking { .. } | State::Downloading(_) => bar,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::{
        CURRENT, DAY, FEEDS, KEYS, PLATFORM, Path, PathBuf, Release, State, Version, due, target,
        update,
    };

    #[test]
    fn checks_run_once_a_day_even_after_a_clock_change() {
        assert!(due(0, DAY));
        assert!(!due(1000, 1000 + DAY - 1));
        assert!(due(1000, 1000 + DAY));
        assert!(due(5000, 100));
    }

    #[test]
    fn the_key_file_is_valid_and_the_addresses_pass_the_host_list() {
        assert!(update::keys(KEYS).is_ok());
        assert!(update::allowed(&format!("{FEEDS}/stable.json")));
        assert!(Version::parse(CURRENT).is_ok());
    }

    #[test]
    fn a_running_or_finished_download_is_kept() {
        let release = Release {
            version: Version::new(9, 0, 0),
            notes_url: String::new(),
            file: update::File {
                platform: PLATFORM.into(),
                url: String::new(),
                size: 1,
                sha256: String::new(),
            },
        };
        assert!(State::Downloading(release.clone()).busy());
        assert!(State::Ready(release.clone(), PathBuf::new()).busy());
        assert!(!State::Available(release.clone()).busy());
        assert_eq!(
            target(Path::new("/x"), &release),
            Path::new("/x/DNZNotepad-9.0.0.dmg")
        );
    }
}
// ref: 1336df3348af9a37a65fb9f9fbdb0eff
