//! Hands HTML documents and the open files beside them to `mac/HtmlPreview.m`
//! (docs/specs/SPEC-0006).
use super::*;
use std::{collections::BTreeMap, path::Path, time::Duration};

const MAX_BYTES: usize = 1024 * 1024;
const PAUSE: Duration = Duration::from_millis(300);

/// The document on show and the update that waits for a pause in typing.
#[derive(Default)]
pub(super) struct State {
    document: Option<PathBuf>,
    update: Option<Task<()>>,
}

fn has_extension(path: &Path, known: &[&str]) -> bool {
    path.extension()
        .and_then(|ext| ext.to_str())
        .is_some_and(|ext| known.iter().any(|known| ext.eq_ignore_ascii_case(known)))
}

pub(super) fn is_html(path: &Path) -> bool {
    cfg!(target_os = "macos") && has_extension(path, &["html", "htm", "xhtml"])
}

/// Files whose unsaved text belongs to a page.
fn is_part(path: &Path) -> bool {
    has_extension(
        path,
        &["html", "htm", "xhtml", "css", "js", "mjs", "json", "svg"],
    )
}

#[derive(serde::Serialize, Debug, PartialEq)]
struct Page {
    root: PathBuf,
    page: String,
    files: BTreeMap<String, String>,
}

/// Names are relative to the project with forward slashes, as in an address.
fn page(document: &Path, open: impl Iterator<Item = (PathBuf, String)>) -> Option<Page> {
    let root = markdown::project(document)?;
    let name = |path: &Path| {
        let path = path.canonicalize().ok()?;
        Some(path.strip_prefix(&root).ok()?.to_str()?.to_owned())
    };
    let page = name(document)?;
    let files = open
        .filter_map(|(path, text)| Some((name(&path)?, text)))
        .collect();
    Some(Page { root, page, files })
}

impl Pad {
    fn html_page(&self, document: &Path, cx: &App) -> Option<Page> {
        let open = self.tabs.iter().filter_map(|tab| {
            let file = tab.file.as_ref().filter(|file| file.page().is_none())?;
            let text = tab.editor.read(cx).text();
            (is_part(file.path()) && text.len() <= MAX_BYTES)
                .then(|| (file.path().to_path_buf(), text.to_string()))
        });
        page(document, open)
    }

    pub(super) fn preview_html(&mut self, cx: &mut Context<Self>) {
        let Some(document) = self
            .tabs
            .get(self.active)
            .and_then(|tab| tab.file.as_ref())
            .map(|file| file.path().to_path_buf())
        else {
            return;
        };
        let shown = self
            .html_page(&document, cx)
            .is_some_and(|page| send(&page, true));
        if shown {
            self.html.document = Some(document);
        } else {
            self.status = i18n::labels()("The HTML preview could not start").to_string();
        }
        cx.notify();
    }

    /// Call after a change to any text. Costs nothing without a preview.
    pub(super) fn refresh_html(&mut self, cx: &mut Context<Self>) {
        if self.html.document.is_none() {
            return;
        }
        self.html.update = Some(cx.spawn(async move |pad, cx| {
            cx.background_executor().timer(PAUSE).await;
            let _ = pad.update(cx, |pad, cx| {
                let document = pad.html.document.clone().filter(|_| visible());
                match document.and_then(|document| pad.html_page(&document, cx)) {
                    Some(page) => _ = send(&page, false),
                    None => pad.html.document = None,
                }
            });
        }));
    }
}

#[cfg(target_os = "macos")]
fn visible() -> bool {
    unsafe extern "C" {
        fn nrr_html_preview_visible() -> i32;
    }
    // SAFETY: takes no arguments and runs on the main thread, as the whole interface.
    unsafe { nrr_html_preview_visible() != 0 }
}

#[cfg(target_os = "macos")]
fn send(page: &Page, show: bool) -> bool {
    unsafe extern "C" {
        fn nrr_html_preview(bytes: *const u8, size: usize, show: i32) -> i32;
    }
    let Ok(data) = serde_json::to_vec(page) else {
        return false;
    };
    // SAFETY: the call copies the bytes before it returns and runs on the main thread.
    unsafe { nrr_html_preview(data.as_ptr(), data.len(), show.into()) != 0 }
}

#[cfg(not(target_os = "macos"))]
fn visible() -> bool {
    false
}

#[cfg(not(target_os = "macos"))]
fn send(_: &Page, _: bool) -> bool {
    false
}

#[cfg(test)]
mod tests {
    use super::{is_part, page};
    use std::{fs, path::Path};

    #[test]
    fn a_page_takes_open_files_of_its_project_only() {
        let outer = tempfile::tempdir().unwrap();
        let outer = outer.path().canonicalize().unwrap();
        let root = outer.join("site");
        fs::create_dir_all(root.join(".git")).unwrap();
        fs::create_dir_all(root.join("pages")).unwrap();
        for name in ["pages/index.html", "style.css"] {
            fs::write(root.join(name), "old").unwrap();
        }
        fs::write(outer.join("other.css"), "x").unwrap();
        let open = [
            (root.join("style.css"), "new".to_owned()),
            (outer.join("other.css"), "secret".to_owned()),
            (root.join("missing.js"), "gone".to_owned()),
        ];
        let found = page(&root.join("pages/index.html"), open.into_iter()).unwrap();
        assert_eq!(found.root, root);
        assert_eq!(found.page, "pages/index.html");
        assert_eq!(
            found.files.into_iter().collect::<Vec<_>>(),
            [("style.css".to_owned(), "new".to_owned())]
        );
        assert!(page(Path::new("/nowhere/index.html"), [].into_iter()).is_none());
        assert!(is_part(Path::new("a.CSS")) && !is_part(Path::new("a.env")));
    }
}
// ref: 67b9bce9180a52569114b65d96ad32e9
