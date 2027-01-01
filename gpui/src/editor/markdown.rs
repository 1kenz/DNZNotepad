//! Reads Markdown beside its source. A document never makes the preview use the
//! network or read files outside its own project (docs/specs/SPEC-0004).
use super::*;
use gpui_kit::component::text::TextView;
use input::Rope;
use std::{cell::RefCell, path::Path};

const MAX_BYTES: usize = 1024 * 1024;
const MAX_IMAGE_BYTES: u64 = 16 * 1024 * 1024;

/// Editor, revision and length of a text.
type PageKey = (EntityId, u64, usize);

#[derive(Default)]
pub(super) struct Preview {
    /// Hides the source, so that the page has the whole width.
    reading: bool,
    /// The text of the last frame. Parsing starts again only when it changes.
    page: RefCell<Option<(PageKey, SharedString)>>,
}

impl Preview {
    pub(super) fn reading(&self) -> bool {
        self.reading
    }

    fn text(&self, key: PageKey, rope: &Rope) -> SharedString {
        let mut page = self.page.borrow_mut();
        if let Some((seen, text)) = page.as_ref()
            && *seen == key
        {
            return text.clone();
        }
        let text = SharedString::from(rope.to_string());
        *page = Some((key, text.clone()));
        text
    }
}

fn is_markdown(path: Option<&Path>, language: Option<&str>) -> bool {
    language.is_some_and(|name| name.to_ascii_lowercase().contains("markdown"))
        || path
            .and_then(Path::extension)
            .and_then(|ext| ext.to_str())
            .is_some_and(|ext| {
                ["md", "markdown", "mdown", "mkd", "mdwn"]
                    .iter()
                    .any(|known| ext.eq_ignore_ascii_case(known))
            })
}

/// The preview that fits a file, as it is named in the menu of a tab.
pub(super) fn preview_label(path: &Path) -> Option<&'static str> {
    if html_preview::is_html(path) {
        Some("HTML Preview")
    } else {
        is_markdown(Some(path), None).then_some("Markdown Preview")
    }
}

/// The repository of the document, or its folder outside of one.
pub(super) fn project(document: &Path) -> Option<PathBuf> {
    let folder = document.parent()?.canonicalize().ok()?;
    let root = folder
        .ancestors()
        .find(|dir| dir.join(".git").exists())
        .unwrap_or(&folder)
        .to_path_buf();
    Some(root)
}

/// A file that the document names with a relative address, inside its project.
/// Symbolic links are resolved first, so they cannot lead out of it.
fn local(document: &Path, address: &str) -> Option<PathBuf> {
    let address = address.split(['#', '?']).next()?;
    if address.is_empty() || address.starts_with(['/', '\\']) || url::Url::parse(address).is_ok() {
        return None;
    }
    let base = url::Url::from_file_path(document).ok()?;
    let target = base.join(address).ok()?;
    if target.scheme() != "file" || target.host().is_some() {
        return None;
    }
    let path = target.to_file_path().ok()?.canonicalize().ok()?;
    (path.is_file() && path.starts_with(project(document)?)).then_some(path)
}

fn image(document: Option<&Path>, address: &str) -> Option<PathBuf> {
    let path = local(document?, address)?;
    let known = path
        .extension()
        .and_then(|ext| ext.to_str())
        .is_some_and(|ext| {
            ["png", "jpg", "jpeg", "gif", "webp"]
                .iter()
                .any(|known| ext.eq_ignore_ascii_case(known))
        });
    (known && path.metadata().ok()?.len() <= MAX_IMAGE_BYTES).then_some(path)
}

/// Source and page side by side, with a line between them that can be dragged.
pub(super) fn beside(source: Div, page: AnyElement, colors: chrome::Colors) -> AnyElement {
    use gpui_kit::component::resizable::{h_resizable, resizable_panel};
    let room = px(160.)..Pixels::MAX;
    h_resizable("preview-columns")
        .with_handle_appearance(chrome::divider(colors))
        .child(resizable_panel().size_range(room.clone()).child(source))
        .child(resizable_panel().size_range(room).child(page))
        .into_any_element()
}

#[derive(Debug, PartialEq)]
enum Target {
    Browser(String),
    Document(PathBuf),
    Refused,
}

fn target(document: Option<&Path>, address: &str) -> Target {
    if let Ok(url) = url::Url::parse(address) {
        let web = matches!(url.scheme(), "http" | "https") && url.username().is_empty();
        return if web || url.scheme() == "mailto" {
            Target::Browser(url.into())
        } else {
            Target::Refused
        };
    }
    // Other files open in the editor only if it can show them as Markdown. Nothing is launched.
    match document.and_then(|document| local(document, address)) {
        Some(path) if is_markdown(Some(&path), None) => Target::Document(path),
        _ => Target::Refused,
    }
}

impl Pad {
    pub(super) fn markdown_open(&self) -> bool {
        self.tabs.get(self.active).is_some_and(|tab| {
            let language = tab.manual_language.as_deref();
            is_markdown(tab.file.as_ref().map(Source::path), language)
        })
    }

    pub(super) fn previewable(&self) -> bool {
        let file = self.tabs.get(self.active).and_then(|tab| tab.file.as_ref());
        self.markdown_open() || file.is_some_and(|file| html_preview::is_html(file.path()))
    }

    pub(super) fn show_markdown(&mut self, w: &mut Window, cx: &mut Context<Self>) {
        if self.preview.is_none() {
            self.toggle_preview(w, cx);
        }
    }

    /// ⇧⌘V and the toolbar: HTML has a window, everything else the panel.
    pub(super) fn preview_active(&mut self, w: &mut Window, cx: &mut Context<Self>) {
        if self.preview.is_none() && self.previewable() && !self.markdown_open() {
            self.preview_html(cx);
        } else {
            self.toggle_preview(w, cx);
        }
    }

    pub(super) fn toggle_preview(&mut self, w: &mut Window, cx: &mut Context<Self>) {
        self.reveal_panels();
        self.close_tools(w, cx);
        self.frame.dirty = true;
        if self.preview.take().is_none() {
            if self.panes.comparing() {
                self.exit_review(w, cx);
            }
            self.map = None;
            self.outline = None;
            self.preview = Some(Preview::default());
        }
        cx.notify();
    }

    fn follow_link(&mut self, address: &str, w: &mut Window, cx: &mut Context<Self>) {
        let document = self.tabs.get(self.active).and_then(|tab| tab.file.as_ref());
        match target(document.map(Source::path), address) {
            Target::Browser(url) => cx.open_url(&url),
            Target::Document(path) => self.open(path, w, cx),
            Target::Refused => {
                self.status = i18n::labels()("This link was not opened").to_string();
                cx.notify();
            }
        }
    }

    pub(super) fn preview_panel(
        &self,
        colors: chrome::Colors,
        cx: &Context<Self>,
    ) -> Option<AnyElement> {
        let preview = self.preview.as_ref()?;
        let tab = self.tabs.get(self.active)?;
        let chrome::Colors {
            soft,
            line,
            bg,
            ink,
            muted,
        } = colors;
        let tr = i18n::labels();
        let button = |id: &'static str, label: &'static str| {
            div()
                .id(id)
                .role(Role::Button)
                .aria_label(tr(label))
                .cursor_pointer()
                .px_2()
                .rounded_sm()
                .hover(move |d| d.bg(rgb(line)))
        };
        let header = div()
            .flex()
            .items_center()
            .gap_1()
            .px_2()
            .h(px(29.))
            .flex_shrink_0()
            .bg(rgb(soft))
            .border_b_1()
            .border_color(rgb(line))
            .child(
                div()
                    .flex_1()
                    .truncate()
                    .font_weight(FontWeight::MEDIUM)
                    .child(tr("Markdown Preview")),
            )
            .child(
                button("preview-reading", "Reading View")
                    .when(preview.reading, |d| d.bg(rgb(line)))
                    .child(tr("Reading View"))
                    .on_click(cx.listener(|p, _, _, cx| {
                        if let Some(preview) = &mut p.preview {
                            preview.reading = !preview.reading;
                            cx.notify();
                        }
                    })),
            )
            .child(
                button("close-preview", "Close Markdown Preview")
                    .child("×")
                    .on_click(cx.listener(|p, _, w, cx| p.toggle_preview(w, cx))),
            );
        let text = tab.editor.read(cx).text();
        let notice = if !self.markdown_open() {
            Some("Open a Markdown file to see its preview.")
        } else if text.len() > MAX_BYTES {
            Some("The preview is limited to 1 MiB.")
        } else {
            None
        };
        let body = match notice {
            Some(notice) => div()
                .p_4()
                .text_color(rgb(muted))
                .child(tr(notice))
                .into_any_element(),
            None => {
                let id = tab.editor.entity_id();
                let document = tab.file.as_ref().map(|file| file.path().to_path_buf());
                let pad = cx.weak_entity();
                TextView::markdown(
                    ("markdown-preview", id),
                    preview.text((id, tab.revision, text.len()), text),
                )
                .selectable(true)
                .scrollable(true)
                // The resolver replaces the default, which loads addresses from the network.
                .image_source(move |address| match image(document.as_deref(), address) {
                    Some(path) => path.into(),
                    None => ImageSource::Custom(std::sync::Arc::new(|_, _| {
                        Some(Err(gpui::ImageCacheError::Asset(
                            "not loaded by the preview".into(),
                        )))
                    })),
                })
                .on_link_click(move |address, _, w, cx| {
                    let address = address.clone();
                    pad.update(cx, |pad, cx| pad.follow_link(&address, w, cx))
                        .ok();
                })
                .px_6()
                .py_4()
                .into_any_element()
            }
        };
        Some(
            div()
                .flex()
                .flex_col()
                .flex_1()
                .min_w_0()
                .h_full()
                .bg(rgb(bg))
                .text_color(rgb(ink))
                .child(header)
                .child(
                    div().flex().flex_1().min_h_0().justify_center().child(
                        div()
                            .size_full()
                            .max_w(px(820.))
                            .text_size(px(f32::from(self.settings.prefs.size) + 2.))
                            .child(body),
                    ),
                )
                .into_any_element(),
        )
    }
}

#[cfg(test)]
mod tests {
    use super::{Target, image, is_markdown, local, target};
    use std::{fs, path::Path};

    #[test]
    fn markdown_is_known_by_name_or_choice() {
        assert!(is_markdown(Some(Path::new("/a/README.MD")), None));
        assert!(is_markdown(None, Some("markdown")));
        assert!(!is_markdown(Some(Path::new("/a/notes.txt")), None));
    }

    #[test]
    fn files_outside_the_project_stay_closed() {
        let outer = tempfile::tempdir().unwrap();
        let root = outer.path().join("project");
        fs::create_dir_all(root.join(".git")).unwrap();
        fs::create_dir_all(root.join("docs/img")).unwrap();
        fs::write(outer.path().join("secret.png"), "x").unwrap();
        fs::write(root.join("logo.png"), "x").unwrap();
        fs::write(root.join("docs/img/a b.png"), "x").unwrap();
        fs::write(root.join("docs/vector.svg"), "x").unwrap();
        fs::write(root.join("docs/next.md"), "x").unwrap();
        let document = root.join("docs/guide.md");
        fs::write(&document, "x").unwrap();
        let shown = |address: &str| image(Some(&document), address).is_some();
        assert!(shown("img/a%20b.png"));
        assert!(shown("../logo.png"));
        assert!(!shown("../../secret.png"));
        assert!(!shown(outer.path().join("secret.png").to_str().unwrap()));
        assert!(!shown(&format!("file://{}/logo.png", root.display())));
        assert!(!shown("https://example.com/a.png"));
        assert!(!shown("//example.com/a.png"));
        assert!(!shown("data:image/png;base64,AA=="));
        assert!(!shown("vector.svg"));
        assert!(!shown("img"));
        assert!(image(None, "logo.png").is_none());
        #[cfg(unix)]
        {
            std::os::unix::fs::symlink(outer.path().join("secret.png"), root.join("docs/link.png"))
                .unwrap();
            assert!(!shown("link.png"));
        }
        assert!(local(&document, "next.md#part").is_some());
        let goes = |address: &str| target(Some(&document), address);
        assert!(matches!(goes("next.md"), Target::Document(_)));
        assert!(matches!(goes("https://example.com/"), Target::Browser(_)));
        for refused in [
            "file:///etc/passwd",
            "javascript:alert(1)",
            "nrr-open://x",
            "https://user@example.com/",
            "../logo.png",
            "#part",
        ] {
            assert_eq!(goes(refused), Target::Refused, "{refused}");
        }
    }
}

// The page draws paths with a copy of this file, see scripts/gpui-views.py.
#[cfg(test)]
mod paths;

#[cfg(test)]
mod path_tests {
    use super::paths::paths;

    fn found(text: &str, code: bool) -> Vec<&str> {
        paths(text, |_| code)
            .into_iter()
            .map(|range| &text[range])
            .collect()
    }

    #[test]
    fn paths_stand_out_and_ordinary_words_do_not() {
        assert_eq!(
            found(
                "Ayarlar (src/main.rs), ~/Library ve /etc/hosts. README.md",
                false
            ),
            ["src/main.rs", "~/Library", "/etc/hosts", "README.md"]
        );
        for plain in [
            "ve/veya TCP/IP km/h 1/2 Node.js v1.2.3 a@b.md / // ... https://a.b/c.md",
            "Türkçe metin. Son.",
            "",
        ] {
            assert!(found(plain, false).is_empty(), "{plain}");
        }
        assert_eq!(
            found("cat src/app .env index.js", true),
            ["src/app", ".env", "index.js"]
        );
        assert!(found("npm install", true).is_empty());
        assert_eq!(found(r"C:\Users\ken", false), [r"C:\Users\ken"]);
    }
}
// ref: 759d6b0c4d748a65ab728e0c8371389e
