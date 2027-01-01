//! Downloads through curl, which macOS and Linux bring along. Redirects are followed here, so
//! that each address passes the host list.
use rspad::update::allowed;
use std::{
    path::Path,
    process::{Command, Stdio},
};

const REDIRECTS: usize = 4;

fn curl(url: &str, target: &Path, limit: u64, seconds: u32, proxy: Option<&str>) -> Command {
    let mut command = Command::new("/usr/bin/curl");
    command.stdin(Stdio::null()).stderr(Stdio::null());
    // The first option keeps the user's own settings for curl out of this.
    command.args(["-q", "--silent", "--proto", "=https", "--tlsv1.2"]);
    command.args([
        "--connect-timeout",
        "10",
        "--max-time",
        &seconds.to_string(),
    ]);
    command.args(["--max-filesize", &limit.to_string()]);
    command.args(["--user-agent", "DNZNotepad"]);
    command.args(["--write-out", "%{http_code} %{redirect_url}"]);
    command.arg("--output").arg(target);
    if let Some(proxy) = proxy {
        command.args(["--proxy", proxy]);
    }
    command.args(["--", url]);
    command
}

/// The next address, or `None` when the file has arrived.
fn answer(text: &str) -> Result<Option<&str>, ()> {
    match text.split_once(' ').unwrap_or((text, "")) {
        ("200", _) => Ok(None),
        ("301" | "302" | "303" | "307" | "308", next) if allowed(next) => Ok(Some(next)),
        _ => Err(()),
    }
}

pub(super) fn fetch(
    url: &str,
    target: &Path,
    limit: u64,
    seconds: u32,
    proxy: Option<&str>,
) -> Result<(), ()> {
    let mut url = url.to_owned();
    for _ in 0..=REDIRECTS {
        if !allowed(&url) {
            return Err(());
        }
        let output = curl(&url, target, limit, seconds, proxy)
            .output()
            .map_err(|_| ())?;
        if !output.status.success() {
            return Err(());
        }
        let text = String::from_utf8(output.stdout).map_err(|_| ())?;
        match answer(text.trim())? {
            None => return Ok(()),
            Some(next) => url = next.to_owned(),
        }
    }
    Err(())
}

#[cfg(test)]
mod tests {
    use super::{answer, fetch};

    #[test]
    fn redirects_stay_on_the_host_list() {
        assert_eq!(answer("200 "), Ok(None));
        let next = "https://release-assets.githubusercontent.com/a?b=c";
        assert_eq!(answer(&format!("302 {next}")), Ok(Some(next)));
        for bad in ["302 https://example.org/a", "302 ", "404 ", "000 ", ""] {
            assert_eq!(answer(bad), Err(()), "{bad}");
        }
    }

    #[test]
    fn other_addresses_start_no_request() {
        let target = std::env::temp_dir().join("dnz-never-written");
        assert!(fetch("http://127.0.0.1/a", &target, 1, 1, None).is_err());
        assert!(!target.exists());
    }
}
// ref: 342f403c252b54a29e8fa5c8cf25874a
