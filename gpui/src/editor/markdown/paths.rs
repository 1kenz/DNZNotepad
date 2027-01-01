//! Finds file paths in the text of a Markdown page, so they can have a color of their own.
//! scripts/gpui-views.py copies this file into the staged text view, which calls `paths`.
use std::ops::Range;

/// Endings that make a name a file. `js` is missing because of names like Node.js.
const ENDINGS: &[&str] = &[
    "app", "bash", "bat", "c", "cfg", "conf", "cpp", "cs", "css", "csv", "dmg", "docx", "env",
    "gif", "go", "h", "htm", "html", "ini", "ipynb", "java", "jpeg", "jpg", "json", "jsonl", "jsx",
    "key", "kt", "lock", "log", "lua", "m", "md", "mdx", "mjs", "pdf", "pem", "php", "plist",
    "png", "ps1", "py", "rb", "rs", "scss", "sh", "sql", "svg", "swift", "toml", "ts", "tsv",
    "tsx", "txt", "vue", "webp", "xlsx", "xml", "yaml", "yml", "zip", "zsh",
];

fn is_path(word: &str, code: bool) -> bool {
    if word.contains("://") || word.contains('@') && !word.contains('/') {
        return false;
    }
    let windows = word.as_bytes();
    if windows.len() > 3
        && windows[0].is_ascii_alphabetic()
        && windows[1] == b':'
        && windows[2] == b'\\'
    {
        return true;
    }
    if !word
        .chars()
        .all(|c| c.is_alphanumeric() || "/._-~@+*{}$<>".contains(c))
        || !word.chars().any(char::is_alphabetic)
    {
        return false;
    }
    let name = word
        .trim_end_matches('/')
        .rsplit('/')
        .next()
        .unwrap_or(word);
    let known = name.rsplit_once('.').is_some_and(|(stem, ending)| {
        !stem.is_empty()
            && (ENDINGS.contains(&ending.to_ascii_lowercase().as_str()) || code && ending == "js")
    });
    let hidden = name.len() > 2 && name.starts_with('.') && !name[1..].starts_with('.');
    if word.contains('/') {
        let rooted = ["/", "~/", "./", "../", "$"]
            .iter()
            .any(|start| word.starts_with(start));
        // A plain slash also joins words, as in "and/or".
        rooted && word.len() > 2 || known || hidden || code
    } else {
        known || hidden && code
    }
}

/// Byte ranges of the paths in `text`. `code` tells whether a range is inline code.
pub(super) fn paths(text: &str, code: impl Fn(&Range<usize>) -> bool) -> Vec<Range<usize>> {
    let mut found = Vec::new();
    let mut at = 0;
    for word in text.split(char::is_whitespace) {
        let start = at;
        at += word.len()
            + text[at + word.len()..]
                .chars()
                .next()
                .map_or(0, char::len_utf8);
        let edge = |c: char| "()[]\"'`,;:!?“”‘’«»".contains(c);
        let inner = word.trim_start_matches(edge);
        let start = start + word.len() - inner.len();
        let mut inner = inner.trim_end_matches(edge);
        // The full stop of a sentence.
        if inner.ends_with('.') && !inner.ends_with("..") {
            inner = &inner[..inner.len() - 1];
        }
        let range = start..start + inner.len();
        if !range.is_empty() && is_path(inner, code(&range)) {
            found.push(range);
        }
    }
    found
}
// ref: fb35a91925be311cfa492a5054f08e1d
