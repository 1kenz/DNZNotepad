//! Signed update feeds, by the DNZ update standard. Nothing here uses the network or installs.
//!
//! Every check fails closed: a feed or file that cannot be verified is never offered.
use base64::{Engine, prelude::BASE64_STANDARD};
use ring::{digest, signature};
use semver::Version;
use serde::Deserialize;
use std::{io, path::Path};

pub const MAX_FEED: usize = 256 * 1024;
pub const MAX_FILE: u64 = 512 * 1024 * 1024;
/// A signature for a feed must not be usable for anything else signed with the same key.
const CONTEXT: &[u8] = b"DNZ-UPDATE-FEED-V1\n";
const SCHEMA: u32 = 1;
const HOSTS: [&str; 4] = [
    "github.com",
    "raw.githubusercontent.com",
    "objects.githubusercontent.com",
    "release-assets.githubusercontent.com",
];

#[derive(Debug, PartialEq, Eq)]
pub enum Error {
    TooLarge,
    Format,
    Signature,
    OtherApp,
    Host,
    Mismatch,
}

#[derive(Deserialize)]
struct Envelope {
    payload: String,
    signatures: Vec<String>,
}

#[derive(Deserialize)]
struct Feed {
    schema: u32,
    app: String,
    version: Version,
    notes_url: String,
    files: Vec<File>,
}

#[derive(Clone, Debug, PartialEq, Eq, Deserialize)]
pub struct File {
    pub platform: String,
    pub url: String,
    pub size: u64,
    pub sha256: String,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Release {
    pub version: Version,
    pub notes_url: String,
    pub file: File,
}

/// What the running application accepts.
pub struct Expected<'a> {
    pub app: &'a str,
    pub platform: &'a str,
    pub current: &'a Version,
    pub keys: &'a [[u8; 32]],
}

/// One base64 key per line. `#` starts a comment. A second key allows a rotation.
pub fn keys(text: &str) -> Result<Vec<[u8; 32]>, Error> {
    text.lines()
        .map(|line| line.split('#').next().unwrap_or_default().trim())
        .filter(|line| !line.is_empty())
        .map(|line| {
            BASE64_STANDARD
                .decode(line)
                .ok()
                .and_then(|bytes| bytes.try_into().ok())
                .ok_or(Error::Format)
        })
        .collect()
}

/// The release in a feed, or `None` if the application is up to date.
pub fn read_feed(raw: &[u8], expected: &Expected) -> Result<Option<Release>, Error> {
    if raw.len() > MAX_FEED {
        return Err(Error::TooLarge);
    }
    let envelope: Envelope = serde_json::from_slice(raw).map_err(|_| Error::Format)?;
    let payload = BASE64_STANDARD
        .decode(envelope.payload)
        .map_err(|_| Error::Format)?;
    // Read nothing from the payload before its signature is known to be good.
    if !signed(&payload, &envelope.signatures, expected.keys) {
        return Err(Error::Signature);
    }
    let feed: Feed = serde_json::from_slice(&payload).map_err(|_| Error::Format)?;
    if feed.schema != SCHEMA {
        return Err(Error::Format);
    }
    if feed.app != expected.app {
        return Err(Error::OtherApp);
    }
    if !feed.version.cmp_precedence(expected.current).is_gt() {
        return Ok(None);
    }
    let Some(file) = feed
        .files
        .into_iter()
        .find(|file| file.platform == expected.platform)
    else {
        return Ok(None);
    };
    if file.size == 0 || file.size > MAX_FILE {
        return Err(Error::TooLarge);
    }
    if !allowed(&file.url) || !allowed(&feed.notes_url) {
        return Err(Error::Host);
    }
    if file.sha256.len() != 64 || !file.sha256.bytes().all(|b| b.is_ascii_hexdigit()) {
        return Err(Error::Format);
    }
    Ok(Some(Release {
        version: feed.version,
        notes_url: feed.notes_url,
        file,
    }))
}

fn signed(payload: &[u8], signatures: &[String], keys: &[[u8; 32]]) -> bool {
    let message = [CONTEXT, payload].concat();
    signatures.iter().take(4).any(|text| {
        BASE64_STANDARD.decode(text).is_ok_and(|signature| {
            keys.iter().any(|key| {
                signature::UnparsedPublicKey::new(&signature::ED25519, key)
                    .verify(&message, &signature)
                    .is_ok()
            })
        })
    })
}

/// HTTPS on a GitHub host, without credentials or a port. Redirects have to pass this too.
pub fn allowed(url: &str) -> bool {
    let Some(rest) = url.strip_prefix("https://") else {
        return false;
    };
    let plain = url
        .bytes()
        .all(|b| b.is_ascii_graphic() && !b"\\\"'<>`".contains(&b));
    let (host, path) = rest.split_once('/').unwrap_or((rest, ""));
    plain && !path.is_empty() && HOSTS.contains(&host)
}

/// Compare a downloaded file with its signed size and digest.
pub fn check_file(path: &Path, file: &File) -> Result<(), Error> {
    use io::Read;
    let mut source = std::fs::File::open(path).map_err(|_| Error::Mismatch)?;
    let size = source.metadata().map_err(|_| Error::Mismatch)?.len();
    if size != file.size {
        return Err(Error::Mismatch);
    }
    let mut context = digest::Context::new(&digest::SHA256);
    let mut buffer = vec![0; 64 * 1024];
    loop {
        match source.read(&mut buffer) {
            Ok(0) => break,
            Ok(read) => context.update(&buffer[..read]),
            Err(_) => return Err(Error::Mismatch),
        }
    }
    let found: String = context
        .finish()
        .as_ref()
        .iter()
        .map(|byte| format!("{byte:02x}"))
        .collect();
    if found.eq_ignore_ascii_case(&file.sha256) {
        Ok(())
    } else {
        Err(Error::Mismatch)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use ring::signature::{Ed25519KeyPair, KeyPair};

    fn pair(seed: u8) -> Ed25519KeyPair {
        Ed25519KeyPair::from_seed_unchecked(&[seed; 32]).unwrap()
    }
    fn public(seed: u8) -> [u8; 32] {
        pair(seed).public_key().as_ref().try_into().unwrap()
    }
    fn payload(version: &str) -> serde_json::Value {
        serde_json::json!({
            "schema": 1, "app": "com.dnz.notepad", "version": version,
            "notes_url": "https://github.com/1kenz/dnz-releases/releases/tag/x",
            "files": [{"platform": "macos-arm64", "size": 3,
                "url": "https://github.com/1kenz/dnz-releases/releases/download/x/a.dmg",
                "sha256": "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad"}]
        })
    }
    fn wrap(payload: &[u8], context: &[u8], seed: u8) -> Vec<u8> {
        let signature = pair(seed).sign(&[context, payload].concat());
        serde_json::to_vec(&serde_json::json!({
            "payload": BASE64_STANDARD.encode(payload),
            "signatures": [BASE64_STANDARD.encode(signature)]
        }))
        .unwrap()
    }
    fn sign(value: &serde_json::Value) -> Vec<u8> {
        wrap(&serde_json::to_vec(value).unwrap(), CONTEXT, 1)
    }
    fn read(raw: &[u8], keys: &[[u8; 32]]) -> Result<Option<Release>, Error> {
        read_feed(
            raw,
            &Expected {
                app: "com.dnz.notepad",
                platform: "macos-arm64",
                current: &Version::new(0, 2, 0),
                keys,
            },
        )
    }

    #[test]
    fn only_a_higher_version_is_offered() {
        let keys = [public(1)];
        let found = read(&sign(&payload("0.3.0")), &keys).unwrap().unwrap();
        assert_eq!(found.version, Version::new(0, 3, 0));
        for old in ["0.2.0", "0.1.9", "0.2.0-beta.1", "0.2.0+build.9"] {
            assert_eq!(read(&sign(&payload(old)), &keys), Ok(None), "{old}");
        }
        let mut other = payload("0.3.0");
        other["files"][0]["platform"] = "macos-x86_64".into();
        assert_eq!(read(&sign(&other), &keys), Ok(None));
    }

    #[test]
    fn a_wrong_or_missing_signature_is_refused() {
        let value = serde_json::to_vec(&payload("0.3.0")).unwrap();
        let good = wrap(&value, CONTEXT, 1);
        assert_eq!(read(&good, &[]), Err(Error::Signature));
        assert_eq!(read(&good, &[public(2)]), Err(Error::Signature));
        assert!(read(&good, &[public(2), public(1)]).is_ok());
        assert_eq!(
            read(&wrap(&value, b"", 1), &[public(1)]),
            Err(Error::Signature)
        );
        let mut changed: serde_json::Value = serde_json::from_slice(&good).unwrap();
        changed["payload"] = BASE64_STANDARD
            .encode(serde_json::to_vec(&payload("9.9.9")).unwrap())
            .into();
        let changed = serde_json::to_vec(&changed).unwrap();
        assert_eq!(read(&changed, &[public(1)]), Err(Error::Signature));
    }

    #[test]
    fn signed_feeds_still_have_to_be_valid() {
        let keys = [public(1)];
        for (field, value, error) in [
            ("schema", 2.into(), Error::Format),
            ("app", "com.dnz.scenes".into(), Error::OtherApp),
            ("version", "latest".into(), Error::Format),
            ("notes_url", "https://example.org/x".into(), Error::Host),
        ] {
            let mut feed = payload("0.3.0");
            feed[field] = value;
            assert_eq!(read(&sign(&feed), &keys), Err(error), "{field}");
        }
        for (field, value, error) in [
            ("size", 0.into(), Error::TooLarge),
            ("size", (MAX_FILE + 1).into(), Error::TooLarge),
            ("sha256", "abc".into(), Error::Format),
            ("url", "http://github.com/a/b".into(), Error::Host),
        ] {
            let mut feed = payload("0.3.0");
            feed["files"][0][field] = value;
            assert_eq!(read(&sign(&feed), &keys), Err(error), "{field}");
        }
        assert_eq!(read(b"{}", &keys), Err(Error::Format));
        assert_eq!(read(&vec![b' '; MAX_FEED + 1], &keys), Err(Error::TooLarge));
    }

    /// The same file is part of DNZ-Core, which signs with other code.
    #[test]
    fn the_shared_vector_of_the_release_tool_passes() {
        let vector: serde_json::Value =
            serde_json::from_str(include_str!("../tests/fixtures/update-vector.json")).unwrap();
        let keys = keys(vector["public_key"].as_str().unwrap()).unwrap();
        let release = read_feed(
            vector["feed"].to_string().as_bytes(),
            &Expected {
                app: "com.dnz.example",
                platform: "macos-arm64",
                current: &Version::new(1, 0, 0),
                keys: &keys,
            },
        );
        assert_eq!(release.unwrap().unwrap().version, Version::new(1, 2, 3));
    }

    #[test]
    fn only_github_addresses_pass() {
        assert!(allowed("https://github.com/a/b?x=1"));
        for bad in [
            "http://github.com/a",
            "https://github.com",
            "https://github.com.evil.org/a",
            "https://github.com@evil.org/a",
            "https://github.com:444/a",
            "https://evil.org/https://github.com/a",
            "https://github.com/a b",
            "file:///etc/passwd",
        ] {
            assert!(!allowed(bad), "{bad}");
        }
    }

    #[test]
    fn a_changed_file_is_refused() {
        let folder = tempfile::tempdir().unwrap();
        let path = folder.path().join("a.dmg");
        let keys = [public(1)];
        let file = read(&sign(&payload("0.3.0")), &keys).unwrap().unwrap().file;
        assert_eq!(check_file(&path, &file), Err(Error::Mismatch));
        std::fs::write(&path, "abc").unwrap();
        assert_eq!(check_file(&path, &file), Ok(()));
        for bad in ["abd", "abcd", ""] {
            std::fs::write(&path, bad).unwrap();
            assert_eq!(check_file(&path, &file), Err(Error::Mismatch));
        }
    }

    #[test]
    fn key_files_allow_comments_and_refuse_garbage() {
        let line = BASE64_STANDARD.encode(public(1));
        assert_eq!(
            keys(&format!("# current\n{line} # 2027\n\n")).unwrap(),
            [public(1)]
        );
        assert!(keys("# none yet\n").unwrap().is_empty());
        assert!(keys("YWJj").is_err());
    }
}
// ref: 73402e5dddef850adcf37480953de3cd
