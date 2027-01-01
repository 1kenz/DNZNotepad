//! The interface speaks of a Mac. Say what a Linux desktop calls the same.
use std::{cell::RefCell, collections::HashMap, sync::OnceLock};

const WORDING: &str = include_str!("text.tsv");

fn wording(key: &str) -> Option<&'static str> {
    static TABLE: OnceLock<HashMap<&str, &str>> = OnceLock::new();
    TABLE
        .get_or_init(|| {
            let rows = WORDING.lines().skip(1);
            rows.filter_map(|line| line.split_once('\t')).collect()
        })
        .get(key)
        .copied()
}

// Some keys belong to the desktop there, see `super::keys`, or have another custom.
fn hotkey(symbols: &str) -> Option<String> {
    match symbols {
        "⌥⌘L" => return Some("Ctrl+Alt+Shift+L".into()),
        "⌥⌘D" => return Some("Ctrl+Alt+Shift+D".into()),
        "⌥⌘F" => return Some("Ctrl+H".into()),
        "⇧⌘Z" => return Some("Ctrl+Y".into()),
        _ => {}
    }
    let key = symbols.trim_start_matches(['⌃', '⌥', '⇧', '⌘']);
    let modifiers = &symbols[..symbols.len() - key.len()];
    if modifiers.is_empty() || key.is_empty() {
        return None;
    }
    let mut out = String::new();
    for (symbols, name) in [
        (['⌃', '⌘'], "Ctrl+"),
        (['⌥'; 2], "Alt+"),
        (['⇧'; 2], "Shift+"),
    ] {
        if modifiers.contains(symbols) {
            out.push_str(name);
        }
    }
    out.push_str(if key == "−" { "-" } else { key });
    Some(out)
}

/// The wording for a label in the language of `lookup`. None leaves it as it is.
pub fn adapted(key: &str, lookup: impl Fn(&str) -> Option<&'static str>) -> Option<&'static str> {
    if let Some(text) = wording(key) {
        return Some(lookup(text).unwrap_or(text));
    }
    let value = lookup(key);
    let shown = value.unwrap_or(key);
    let (label, symbols) = shown.rsplit_once("  ").unwrap_or(("", shown));
    let Some(keys) = hotkey(symbols) else {
        return value;
    };
    // The interface has a fixed number of labels, so this grows no further.
    thread_local! { static KNOWN: RefCell<HashMap<String, &'static str>> = RefCell::default(); }
    KNOWN.with_borrow_mut(|known| {
        if let Some(text) = known.get(shown) {
            return Some(*text);
        }
        let gap = if label.is_empty() { "" } else { "  " };
        let text: &'static str = format!("{label}{gap}{keys}").leak();
        known.insert(shown.to_owned(), text);
        Some(text)
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn adapt(key: &'static str, value: &'static str) -> &'static str {
        adapted(key, |_| Some(value)).unwrap()
    }

    #[test]
    fn hotkeys_are_written_out() {
        for (label, expected) in [
            ("Save  ⌘S", "Save  Ctrl+S"),
            ("Save all  ⌥⌘S", "Save all  Ctrl+Alt+S"),
            ("Redo  ⇧⌘Z", "Redo  Ctrl+Y"),
            ("Save as  ⇧⌘S", "Save as  Ctrl+Shift+S"),
            ("Zoom in  ⌘+", "Zoom in  Ctrl++"),
            ("Zoom out  ⌘−", "Zoom out  Ctrl+-"),
            ("Choose language  ⌥⌘L", "Choose language  Ctrl+Alt+Shift+L"),
            ("⇧⌘T", "Ctrl+Shift+T"),
            ("Two  words", "Two  words"),
        ] {
            let text = adapt(label, label);
            assert_eq!(text, expected);
            assert!(std::ptr::eq(text, adapt(label, label)));
        }
    }

    // The Classic Mac line ending is the only thing that keeps its name.
    #[test]
    fn no_label_mentions_a_mac() {
        // These belong to the parts of Settings that only exist there.
        let mac_only = ["Finder context menu", "Manage Finder Extensions…"];
        let folder = concat!(env!("CARGO_MANIFEST_DIR"), "/../locales");
        for file in std::fs::read_dir(folder).unwrap() {
            let path = file.unwrap().path();
            let rows = std::fs::read_to_string(&path).unwrap();
            check(&mac_only, rows.leak(), &path.display().to_string());
        }
    }

    fn check(mac_only: &[&str], rows: &'static str, file: &str) {
        let table: HashMap<_, _> = rows.lines().filter_map(|l| l.split_once('\t')).collect();
        // Rows for the Mac alone, whose Linux wording is a row of its own.
        let own = WORDING.lines().skip(1).filter_map(|l| l.split_once('\t'));
        for (key, text) in own {
            assert!(table.contains_key(text), "{key}");
        }
        for key in table.keys().copied() {
            if mac_only.contains(&key)
                || key.starts_with("Enabled. Right-click a folder")
                || key.starts_with("Off. In Login Items")
                || key.contains("experience to macOS")
                || key.starts_with("To switch back, use Finder")
                || key.starts_with("Full screen · Option")
                || key.to_lowercase().contains("classic mac")
                || key.starts_with("Macintosh")
            {
                continue;
            }
            let english = adapted(key, |_| None).unwrap_or(key);
            let translated = adapted(key, |key| table.get(key).copied()).unwrap_or(key);
            for text in [english, translated] {
                assert!(
                    !text.contains(['⌘', '⌥', '⇧', '⌃'])
                        && ![
                            "Finder", " Mac ", "Mac.", "Mac'", "Mac’", "macOS", "Control-",
                            "Command,",
                        ]
                        .iter()
                        .any(|word| text.contains(word)),
                    "{file}: {text}"
                );
            }
        }
    }
}
