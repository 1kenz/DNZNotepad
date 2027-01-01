//! Translate presentation strings only. Stable action names, keyboard bindings,
//! filenames and user-defined languages are independent of the UI language.
use super::*;
pub(super) use rspad::recovery::preferences::Interface;
use std::collections::HashMap;
use std::sync::OnceLock;

/// One language per line: its code, its own name and `locales/CODE.tsv`.
macro_rules! locales {
    ($($code:literal $name:literal,)+) => {
        const LOCALES: &[(&str, &str, &str)] =
            &[$(($code, $name, include_str!(concat!("../../../locales/", $code, ".tsv"))),)+];
    };
}
locales! {
    "de" "Deutsch",
    "es" "Español",
    "fr" "Français",
    "it" "Italiano",
    "pl" "Polski",
    "pt-BR" "Português (Brasil)",
    "tr" "Türkçe",
    "ru" "Русский",
    "zh-Hans" "简体中文",
    "ja" "日本語",
    "ko" "한국어",
}

/// The language on the screen, once `system` has been resolved.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(super) enum Language {
    #[default]
    English,
    BuiltIn(usize),
    Custom,
}

impl Language {
    fn find(code: &str) -> Option<Self> {
        let i = LOCALES.iter().position(|(id, ..)| *id == code)?;
        Some(Self::BuiltIn(i))
    }
    fn resolve(choice: Interface) -> Self {
        match choice {
            Interface::SYSTEM => system(),
            Interface::CUSTOM => Self::Custom,
            other => Self::find(other.code()).unwrap_or_default(),
        }
    }
    fn get(self, key: &str) -> Option<&'static str> {
        match self {
            Self::English => None,
            Self::BuiltIn(i) => lookup(i, key),
            Self::Custom => PACK.with_borrow(|p| p.table.get(key).copied()),
        }
    }
    pub(super) fn code(self) -> &'static str {
        match self {
            Self::English => "en",
            Self::BuiltIn(i) => LOCALES[i].0,
            Self::Custom => "custom",
        }
    }
}

/// The first language of the system that the interface speaks.
fn system() -> Language {
    static FOUND: OnceLock<Language> = OnceLock::new();
    *FOUND.get_or_init(|| preferred(sys_locale::get_locales()))
}
fn preferred(tags: impl Iterator<Item = String>) -> Language {
    tags.filter_map(|tag| {
        let tag = tag.replace('_', "-");
        let mut parts = tag.split(['-', '.', '@']);
        let code = parts.next()?.to_ascii_lowercase();
        let rest: Vec<_> = parts.map(str::to_ascii_lowercase).collect();
        let has = |names: &[&str]| rest.iter().any(|part| names.contains(&part.as_str()));
        match code.as_str() {
            "en" => Some(Language::English),
            // Traditional Chinese is a language of its own and not here yet.
            "zh" if has(&["hant"]) || (has(&["tw", "hk", "mo"]) && !has(&["hans"])) => None,
            "zh" => Language::find("zh-Hans"),
            // Closer than English, also for Portugal.
            "pt" => Language::find("pt-BR"),
            code => Language::find(code),
        }
    })
    .next()
    .unwrap_or_default()
}

fn lookup(locale: usize, key: &str) -> Option<&'static str> {
    type Table = HashMap<&'static str, &'static str>;
    static TABLES: [OnceLock<Table>; LOCALES.len()] = [const { OnceLock::new() }; LOCALES.len()];
    TABLES[locale]
        .get_or_init(|| rows(LOCALES[locale].2).collect())
        .get(key)
        .copied()
}
fn rows(table: &str) -> impl Iterator<Item = (&str, &str)> {
    table.lines().filter_map(|line| line.split_once('\t'))
}

thread_local! { static LANGUAGE: std::cell::Cell<Language> = std::cell::Cell::default(); }

/// The interface draws on one thread. Any other thread sees English.
pub(super) fn language() -> Language {
    LANGUAGE.get()
}
pub(super) fn activate(choice: Interface) {
    LANGUAGE.set(Language::resolve(choice));
}
/// Lets the dialogs of AppKit ask for a label. It stays valid until the next question.
#[cfg(not(target_os = "linux"))]
pub(super) fn connect_native() {
    use std::ffi::{CStr, CString, c_char};
    unsafe extern "C" {
        fn nrr_translate_with(lookup: extern "C" fn(*const c_char) -> *const c_char);
    }
    thread_local! { static LAST: std::cell::RefCell<CString> = std::cell::RefCell::default(); }
    extern "C" fn answer(key: *const c_char) -> *const c_char {
        // SAFETY: AppKit passes a NUL-terminated label that outlives this call.
        let key = unsafe { CStr::from_ptr(key) };
        let Some(text) = key.to_str().ok().and_then(translated) else {
            return std::ptr::null();
        };
        LAST.with_borrow_mut(|last| {
            *last = CString::new(text).unwrap_or_default();
            last.as_ptr()
        })
    }
    // SAFETY: The function has no state besides this thread's, where AppKit calls it.
    unsafe { nrr_translate_with(answer) }
}

/// English labels are the shortest. The others get a little more room.
pub(super) fn wide() -> bool {
    language() != Language::English
}
/// What the settings offer: codes with the names of the languages in themselves.
pub(super) fn choices() -> impl Iterator<Item = (Interface, &'static str)> {
    let own = [
        (Interface::SYSTEM, "System"),
        (Interface::ENGLISH, "English"),
    ];
    own.into_iter()
        .chain(
            LOCALES
                .iter()
                .map(|(code, name, _)| (Interface::new(code), *name)),
        )
        .chain(available().then_some((Interface::CUSTOM, "Custom")))
}

// Menu labels have a static lifetime in GPUI. Intern only translated values,
// deduplicate replacements and bound their total lifetime storage.
#[derive(Default)]
struct Pack {
    table: HashMap<String, &'static str>,
    intern: std::collections::HashSet<&'static str>,
    bytes: usize,
}
thread_local! { static PACK:std::cell::RefCell<Pack>=std::cell::RefCell::default(); }
const LIMIT: usize = 256 * 1024;
fn parse(raw: &str) -> Result<HashMap<&str, &str>, String> {
    let mut map = HashMap::new();
    if raw.len() > LIMIT {
        return Err("Language file exceeds 256 KiB".into());
    }
    for (i, line) in raw.trim_start_matches('\u{feff}').lines().enumerate() {
        if line.trim().is_empty() {
            continue;
        }
        let err = || format!("Invalid language row · {}", i + 1);
        let (source, value) = line.split_once('\t').ok_or_else(err)?;
        if [source, value]
            .iter()
            .any(|s| s.trim().is_empty() || s.len() > 1024 || s.chars().any(char::is_control))
            || source
                .split_once("  ")
                .is_some_and(|(_, key)| !value.ends_with(key))
            || map.insert(source, value).is_some()
        {
            return Err(err());
        }
    }
    if map.is_empty() {
        return Err("No translations found".into());
    }
    Ok(map)
}
fn prepare(raw: &str) -> Result<HashMap<String, &'static str>, String> {
    let map = parse(raw)?;
    PACK.with_borrow_mut(|p| {
        let extra = map
            .values()
            .filter(|v| !p.intern.contains(**v))
            .map(|v| v.len())
            .sum::<usize>();
        if p.bytes + extra > 2 * 1024 * 1024 {
            return Err("Restart before importing more languages".into());
        }
        Ok(map
            .into_iter()
            .map(|(key, value)| {
                let value = if let Some(&v) = p.intern.get(value) {
                    v
                } else {
                    let v: &'static str = Box::leak(value.to_owned().into_boxed_str());
                    p.bytes += v.len();
                    p.intern.insert(v);
                    v
                };
                (key.to_owned(), value)
            })
            .collect())
    })
}
pub(super) fn install(raw: &str) -> Result<(), String> {
    let table = if raw.is_empty() {
        HashMap::new()
    } else {
        prepare(raw)?
    };
    PACK.with_borrow_mut(|p| p.table = table);
    Ok(())
}
pub(super) fn available() -> bool {
    PACK.with_borrow(|p| !p.table.is_empty())
}
fn translated(key: &str) -> Option<&'static str> {
    #[cfg(not(target_os = "linux"))]
    return language().get(key);
    #[cfg(target_os = "linux")]
    linux::text::adapted(key, |key| language().get(key))
}
pub(super) fn labels() -> fn(&'static str) -> &'static str {
    |key| translated(key).unwrap_or(key)
}
/// A label with values for `{}`, or for `{0}` and `{1}` where a language may swap them.
pub(super) fn fill(key: &'static str, values: &[&str]) -> String {
    let mut parts = labels()(key).split('{');
    let mut out = parts.next().unwrap_or_default().to_owned();
    for (i, part) in parts.enumerate() {
        let value = part.split_once('}').and_then(|(index, rest)| {
            let index = if index.is_empty() {
                i
            } else {
                index.parse().ok()?
            };
            Some((values.get(index)?, rest))
        });
        match value {
            Some((value, rest)) => {
                out.push_str(value);
                out.push_str(rest);
            }
            None => {
                out.push('{');
                out.push_str(part);
            }
        }
    }
    out
}
// GPUI knows the cancel and ok roles only from the English button text, so a
// translated label has to keep its role explicitly.
pub(super) fn answer(label: &'static str) -> PromptButton {
    let text = labels()(label);
    match label {
        "Cancel" => PromptButton::cancel(text),
        "OK" => PromptButton::ok(text),
        _ => PromptButton::new(text),
    }
}

fn localize(menu: &mut Menu) {
    if let Some(title) = translated(&menu.name) {
        menu.name = title.into()
    }
    for item in &mut menu.items {
        match item {
            MenuItem::Submenu(sub) => localize(sub),
            MenuItem::Action { name, action, .. }
                if action
                    .as_any()
                    .downcast_ref::<syntax::SetLanguage>()
                    .is_none_or(|id| {
                        matches!(id.0.as_ref(), languages::AUTO | languages::PLAIN)
                    })
                    && !action.as_any().is::<tools::SavedCommand>()
                    && !action.as_any().is::<library::RunSaved>()
                    && !action.as_any().is::<windows::Activate>() =>
            {
                if let Some(title) = translated(name) {
                    *name = title.into()
                }
            }
            _ => {}
        }
    }
}

pub(super) fn menus(mut items: Vec<Menu>) -> Vec<Menu> {
    if language() != Language::English || cfg!(target_os = "linux") {
        items.iter_mut().for_each(localize);
    }
    items
}
pub(super) fn display(label: SharedString) -> SharedString {
    translated(&label).map_or(label, Into::into)
}
pub(super) fn message(label: &str) -> String {
    if let Some(v) = translated(label) {
        return v.to_owned();
    }
    // Only interpolate numeric limits from our own prompts. Never translate
    // a user-provided path, search term or the tail of a diagnostic.
    for template in [
        "Enter a page from 1 to {}",
        "Enter a byte offset from 0 to {}",
        "Enter a line from 1 to {}",
        "Looking for line {}…",
        "Restored {} unsaved tab(s)",
        "Could not reopen {} file(s)",
        "Loaded {} session files",
        "Macro completed · {} run",
        "Macro completed · {} runs",
    ] {
        if let Some((before, after)) = template.split_once("{}")
            && let Some(n) = label
                .strip_prefix(before)
                .and_then(|v| v.strip_suffix(after))
            && !n.is_empty()
            && n.bytes().all(|b| b.is_ascii_digit())
            && let Some(local) = translated(template)
            && local.matches("{}").count() == 1
        {
            return local.replacen("{}", n, 1);
        }
    }
    if let Some((prefix, detail)) = label.split_once(" · ")
        && let Some(v) = translated(prefix)
    {
        return format!("{v} · {detail}");
    }
    label.to_string()
}

impl Pad {
    pub(super) fn import_ui_pack(&mut self, w: &mut Window, cx: &mut Context<Self>) {
        let Some(store) = self.recovery.store.clone() else {
            return;
        };
        let dialog = cx.prompt_for_paths(PathPromptOptions {
            files: true,
            directories: false,
            multiple: false,
            prompt: Some(labels()("Import language TSV…").into()),
        });
        cx.spawn_in(w, async move |view, cx| {
            let Ok(Ok(Some(paths))) = dialog.await else {
                return;
            };
            let Some(path) = paths.first().cloned() else {
                return;
            };
            let result = cx
                .background_spawn(async move {
                    use std::io::Read;
                    use std::os::unix::fs::OpenOptionsExt;
                    let file = std::fs::File::options()
                        .read(true)
                        .custom_flags(libc::O_NONBLOCK | libc::O_NOFOLLOW)
                        .open(path)
                        .map_err(|e| e.to_string())?;
                    if !file.metadata().is_ok_and(|m| m.is_file()) {
                        return Err("Choose a regular file".to_owned());
                    }
                    let mut raw = String::new();
                    file.take(LIMIT as u64 + 1)
                        .read_to_string(&mut raw)
                        .map_err(|e| e.to_string())?;
                    parse(&raw)?;
                    Ok(raw)
                })
                .await;
            let _ = view.update_in(cx, |p, w, cx| {
                let result = result.and_then(|raw| {
                    let table = prepare(&raw)?;
                    store.save_ui_pack(&raw).map_err(|e| e.to_string())?;
                    PACK.with_borrow_mut(|p| p.table = table);
                    Ok(())
                });
                match result {
                    Ok(()) => {
                        p.frame.dirty = true;
                        for other in p.peers(cx) {
                            other.update(cx, |pad, cx| {
                                pad.frame.dirty = true;
                                cx.notify()
                            })
                        }
                        p.change_settings(settings::Change::Interface(Interface::CUSTOM), w, cx);
                        p.settings.feedback = "Language file imported".into();
                        cx.refresh_windows();
                    }
                    Err(e) => p.settings.feedback = e,
                }
                cx.notify()
            });
        })
        .detach()
    }
}

#[cfg(test)]
mod tests {
    use super::{
        Interface, LOCALES, Language, Menu, MenuItem, activate, answer, fill, labels, menus,
        preferred, rows,
    };
    use crate::editor::{NewTab, ViewChecks, document_menus, languages, syntax};
    use std::collections::{HashMap, HashSet};

    fn table(code: &str) -> &'static str {
        LOCALES.iter().find(|(id, ..)| *id == code).unwrap().2
    }
    fn message(label: &str, code: &str) -> String {
        activate(Interface::new(code));
        super::message(label)
    }
    fn answer_in(label: &'static str, code: &str) -> crate::editor::PromptButton {
        activate(Interface::new(code));
        answer(label)
    }

    // The interface leaves out no language and shows none half translated.
    #[test]
    fn every_language_file_is_offered_and_complete() {
        let folder = concat!(env!("CARGO_MANIFEST_DIR"), "/../locales");
        let mut files = std::fs::read_dir(folder)
            .unwrap()
            .filter_map(|entry| {
                let name = entry.unwrap().file_name().into_string().unwrap();
                name.strip_suffix(".tsv").map(str::to_owned)
            })
            .collect::<Vec<_>>();
        files.sort();
        let mut offered = LOCALES.iter().map(|l| l.0.to_owned()).collect::<Vec<_>>();
        offered.sort();
        assert_eq!(files, offered);

        fn places(text: &str) -> Vec<&str> {
            let mut found = text
                .match_indices('{')
                .filter_map(|(i, _)| Some(&text[i..=i + text[i..].find('}')?]))
                .collect::<Vec<_>>();
            found.sort();
            found
        }
        let edges = |text: &str| (text.starts_with(' '), text.ends_with(' '));
        let reference = rows(table("tr"))
            .map(|(key, _)| key)
            .collect::<HashSet<_>>();
        let mut wrong = Vec::new();
        for (code, _, raw) in LOCALES {
            let mut seen = HashSet::new();
            for line in raw.lines() {
                let Some((key, value)) = line.split_once('\t') else {
                    wrong.push(format!("{code}: no tab in {line:?}"));
                    continue;
                };
                if !seen.insert(key) {
                    wrong.push(format!("{code}: twice {key:?}"));
                }
                if !reference.contains(key) {
                    wrong.push(format!("{code}: unknown {key:?}"));
                }
                let hotkey = key.split_once("  ").map(|(_, keys)| keys);
                if value.trim().is_empty()
                    || value.chars().any(char::is_control)
                    || edges(key) != edges(value)
                    || places(key) != places(value)
                    || hotkey.is_some_and(|keys| !value.ends_with(&format!("  {keys}")))
                {
                    wrong.push(format!("{code}: {key:?} became {value:?}"));
                }
            }
            for key in reference.iter().filter(|key| !seen.contains(*key)) {
                wrong.push(format!("{code}: missing {key:?}"));
            }
        }
        assert!(
            wrong.is_empty(),
            "{} rows\n{}",
            wrong.len(),
            wrong.join("\n")
        );
    }

    #[test]
    fn the_system_language_picks_the_closest_one() {
        for (tags, expected) in [
            (&["de-AT", "en-US"][..], "de"),
            (&["tr_TR.UTF-8"], "tr"),
            (&["en-TR", "tr-TR"], "en"),
            (&["sv-SE", "fr-CA"], "fr"),
            (&["pt-PT"], "pt-BR"),
            (&["zh-Hans-CN"], "zh-Hans"),
            (&["zh_CN.UTF-8"], "zh-Hans"),
            (&["zh-Hant-TW", "ja-JP"], "ja"),
            (&["zh_TW.UTF-8"], "en"),
            (&["C.UTF-8"], "en"),
            (&[], "en"),
        ] {
            let found = preferred(tags.iter().map(|tag| tag.to_string()));
            assert_eq!(found.code(), expected, "{tags:?}");
        }
        assert_eq!(Language::resolve(Interface::new("tlh")), Language::English);
    }

    #[test]
    fn values_follow_the_order_of_the_language() {
        activate(Interface::TURKISH);
        assert_eq!(
            fill("{0} hits in {1} files", &["7", "2"]),
            "2 dosyada 7 eşleşme"
        );
        assert_eq!(fill("Quit {}", &["a{1}b"]), "a{1}b uygulamasından çık");
        activate(Interface::ENGLISH);
        assert_eq!(
            fill("{0} hits in {1} files", &["7", "2"]),
            "7 hits in 2 files"
        );
        assert_eq!(fill("no {place", &["x"]), "no {place");
    }

    #[test]
    fn translated_answers_keep_the_cancel_and_ok_roles() {
        use crate::editor::PromptButton;
        assert_eq!(answer_in("Cancel", "tr"), PromptButton::cancel("İptal"));
        assert_eq!(answer_in("OK", "tr"), PromptButton::ok("Tamam"));
        assert_eq!(answer_in("Save", "tr"), PromptButton::new("Kaydet"));
        assert_eq!(answer_in("Cancel", "en"), PromptButton::cancel("Cancel"));
        // Only our own label has the role, not a document of that name.
        assert_eq!(answer_in("cancel", "en"), PromptButton::new("cancel"));
        super::install("Cancel\tAbbrechen").unwrap();
        activate(Interface::CUSTOM);
        assert_eq!(answer("Cancel"), PromptButton::cancel("Abbrechen"));
        super::install("File\tDatei").unwrap();
        assert_eq!(answer("Cancel"), PromptButton::cancel("Cancel"));
        activate(Interface::ENGLISH);
        super::install("").unwrap();
    }
    #[test]
    fn dialog_and_status_translations_preserve_user_values() {
        for label in [
            "You are here:",
            "Close dialog",
            "Edit large file",
            "Sort Tabs",
            "Enter a valid UTF-8 byte offset outside a CRLF pair",
            "No matching language",
            "Save cancelled",
            "The active document is read-only",
            "Macro name",
        ] {
            assert_ne!(message(label, "tr"), label, "{label}");
        }
        assert_eq!(
            message("Moved to Trash · new edits kept in this tab", "tr"),
            "Çöp Sepeti’ne taşındı · yeni düzenlemeler bu sekmede korundu"
        );
        assert_eq!(
            message("Moved to Trash · /tmp/Open · Windows.txt", "tr"),
            "Çöp Sepeti’ne taşındı · /tmp/Open · Windows.txt"
        );
        assert_eq!(
            message("Enter a page from 1 to 54321", "tr"),
            "1 ile 54321 arasında bir sayfa girin"
        );
        assert_eq!(
            message("Enter a page from 1 to notes.txt", "tr"),
            "Enter a page from 1 to notes.txt"
        );
    }
    #[test]
    fn recovery_and_macro_messages_localize_only_known_fields() {
        for (en, tr) in [
            ("Checkpoint pending…", "Kurtarma kaydı bekliyor…"),
            (
                "Restored 2 unsaved tab(s)",
                "Kaydedilmemiş 2 sekme geri yüklendi",
            ),
            ("Could not reopen 3 file(s)", "3 dosya yeniden açılamadı"),
            (
                "Recovery failed · /tmp/Save.txt",
                "Kurtarma kaydı başarısız · /tmp/Save.txt",
            ),
            ("Macro completed · 1 run", "Makro 1 kez çalıştı"),
            ("Macro completed · 12 runs", "Makro 12 kez çalıştı"),
            ("Restored abc unsaved tab(s)", "Restored abc unsaved tab(s)"),
        ] {
            assert_eq!(message(en, "tr"), tr);
            assert_eq!(message(en, "en"), en);
        }
        activate(Interface::TURKISH);
        assert_eq!(syntax::label("text").as_ref(), "Düz Metin");
        assert_eq!(syntax::label("udl:Plain Text").as_ref(), "Plain Text");
    }

    #[test]
    fn numeric_prompts_keep_the_limit_in_an_imported_language() {
        super::install(
            "Enter a page from 1 to {}\tSeite von 1 bis {}\nEnter a line from 1 to {}\tZeile",
        )
        .unwrap();
        activate(Interface::CUSTOM);
        assert_eq!(
            message("Enter a page from 1 to 25", "custom"),
            "Seite von 1 bis 25"
        );
        assert_eq!(
            message("Enter a line from 1 to 25", "custom"),
            "Enter a line from 1 to 25"
        );
        assert_eq!(
            message("Enter a byte offset from 0 to 4096", "custom"),
            "Enter a byte offset from 0 to 4096"
        );
        activate(Interface::ENGLISH);
    }
    #[test]
    fn custom_pack_fallback_hotkeys_and_dynamic_names() {
        let raw = include_str!("../../../docs/examples/de.tsv");
        super::install(raw).unwrap();
        activate(Interface::CUSTOM);
        assert_eq!(labels()("File"), "Datei");
        assert_eq!(labels()("Unknown"), "Unknown");
        let hotkey = if cfg!(target_os = "linux") {
            "Ctrl+F"
        } else {
            "⌘F"
        };
        assert_eq!(labels()("Find  ⌘F"), format!("Suchen  {hotkey}"));
        assert!(labels()("Search results").len() > 30);
        assert!(super::install("Find  ⌘F\tSuchen").is_err());
        assert!(super::install("File\tA\nFile\tB").is_err());
        let items = menus(vec![Menu::new("File").items([MenuItem::action(
            "Search",
            syntax::SetLanguage("Search".into()),
        )])]);
        assert!(matches!(&items[0].items[0],MenuItem::Action{name,..} if name.as_ref()=="Search"));
        super::install("").unwrap();
        assert_eq!(labels()("File"), "File");
    }
    #[test]
    fn translations_preserve_hotkeys_and_user_text() {
        let turkish = rows(table("tr")).collect::<HashMap<_, _>>();
        // Linux has its own wording, `linux::text` tests it.
        #[cfg(not(target_os = "linux"))]
        for (key, value) in &turkish {
            activate(Interface::ENGLISH);
            assert_eq!(labels()(key), *key);
            activate(Interface::TURKISH);
            assert_eq!(labels()(key), *value);
        }
        assert_eq!(turkish["File"], "Dosya");
        activate(Interface::TURKISH);
        let items = menus(vec![Menu::new("File").items([
            MenuItem::action("New Tab", NewTab).checked(true),
            MenuItem::action("Search", syntax::SetLanguage("custom".into())),
        ])]);
        assert_eq!(items[0].name.as_ref(), "Dosya");
        assert!(
            matches!(&items[0].items[0],MenuItem::Action{name,action,checked:true,..} if name.as_ref()=="Yeni Sekme" && action.as_any().is::<NewTab>())
        );
        assert!(matches!(&items[0].items[1],MenuItem::Action{name,..} if name.as_ref()=="Search"));
    }

    #[test]
    fn menu_and_encoding_actions_remain_reachable_in_turkish() {
        fn walk(m: &Menu, entries: &mut Vec<String>) {
            entries.push(m.name.to_string());
            for item in &m.items {
                match item {
                    MenuItem::Submenu(sub) => walk(sub, entries),
                    MenuItem::Action { name, .. } => entries.push(name.to_string()),
                    _ => {}
                }
            }
        }
        let mut names = vec![];
        activate(Interface::TURKISH);
        for menu in menus(document_menus(
            languages::AUTO,
            &[],
            0,
            &[],
            ViewChecks::default(),
            &Default::default(),
            &Default::default(),
        )) {
            walk(&menu, &mut names);
        }
        for label in [
            "Dosya",
            "Düzen",
            "Bul",
            "Görünüm",
            "Sekmeyi Kapat",
            "Yazarken Ara",
            "ISO-8859-9",
            "ISO-8859-10",
            "KOI8-U",
            "İşaretli Satırları Pano İçeriğiyle Değiştir",
            "DOS-857",
            "Tercihler…",
            "Dil",
            "Düzeyi Katla",
            "Pano Geçmişi",
            "Yardım",
            "DNZ Notepad Hakkında",
            "Hata Ayıklama Bilgileri…",
            "Şimdi Yazdır",
            "Sağdan Sola Metin Yönü",
            "TIS-620",
            "GB2312",
            "Özet…",
            "Satırları Gizle",
            "Sembolleri Göster",
            "Satır Sonlarını Göster",
            "Arama Sonuçlarında Bul…",
            "Her Zaman Üstte",
            "Seçimi Başlat/Bitir",
            "Tüm Dosya Yollarını Kopyala",
            "Sonrakini Bul (Geçici)",
            "Tüm Belgeleri Salt Okunur Yap",
            "HTML İçeriğini Yapıştır",
            "Tarih ve Saat (özel)",
            "Notepad++ Oturumu Dışa Aktar…",
        ] {
            assert!(names.iter().any(|name| name == label), "{label}");
        }
    }
}
