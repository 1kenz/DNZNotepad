//! Built-in format tools. They work on text in memory, offline, and never change it on an error.
use base64::{
    Engine,
    alphabet::{STANDARD, URL_SAFE},
    engine::{DecodePaddingMode, GeneralPurpose, GeneralPurposeConfig},
    prelude::BASE64_STANDARD,
};
use serde::de::IgnoredAny;

/// Larger input would block memory for several copies of the text.
const MAX_INPUT: usize = 64 << 20;
/// Indentation grows with depth, so a small hostile file could otherwise fill the memory.
const MAX_DEPTH: usize = 256;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Tool {
    JsonCheck,
    JsonFormat,
    JsonMinify,
    JsonEscape,
    JsonUnescape,
    XmlCheck,
    XmlFormat,
    Base64Encode,
    Base64Decode,
    UrlEncode,
    UrlDecode,
}

/// The new text, or `None` when a check passes. Errors name the problem for the user.
pub fn apply(tool: Tool, text: &str, indent: &str, eol: &str) -> Result<Option<String>, String> {
    if text.len() > MAX_INPUT {
        return Err("Text is larger than 64 MiB".into());
    }
    if text.trim().is_empty() {
        return Err("There is no text to process".into());
    }
    let layout = Layout { indent, eol };
    Ok(Some(match tool {
        Tool::JsonCheck => return check_json(text).map(|()| None),
        Tool::XmlCheck => return check_xml(text).map(|()| None),
        Tool::JsonFormat => json(text, Some(&layout))?,
        Tool::JsonMinify => json(text, None)?,
        Tool::XmlFormat => xml(text, &layout)?,
        Tool::JsonEscape => {
            let quoted = serde_json::to_string(text).map_err(|e| e.to_string())?;
            quoted[1..quoted.len() - 1].to_owned()
        }
        Tool::JsonUnescape => unescape_json(text)?,
        Tool::Base64Encode => BASE64_STANDARD.encode(text),
        Tool::Base64Decode => decode_base64(text)?,
        Tool::UrlEncode => encode_url(text),
        Tool::UrlDecode => decode_url(text)?,
    }))
}

struct Layout<'a> {
    indent: &'a str,
    eol: &'a str,
}

impl Layout<'_> {
    fn new_line(&self, out: &mut String, depth: usize) {
        out.push_str(self.eol);
        for _ in 0..depth {
            out.push_str(self.indent);
        }
    }
}

fn check_json(text: &str) -> Result<(), String> {
    serde_json::from_str::<IgnoredAny>(text)
        .map(|_| ())
        .map_err(|e| format!("Invalid JSON: {e}"))
}

/// Only whitespace between tokens changes. Key order, duplicate keys, numbers and escapes stay
/// as written, which a round trip through a parsed value would not guarantee.
fn json(text: &str, layout: Option<&Layout>) -> Result<String, String> {
    check_json(text)?;
    let bytes = text.as_bytes();
    let mut out = String::with_capacity(text.len());
    let (mut at, mut depth) = (0, 0usize);
    while at < bytes.len() {
        let start = at;
        at += 1;
        match bytes[start] {
            b' ' | b'\t' | b'\r' | b'\n' => {}
            b'"' => {
                while bytes[at] != b'"' {
                    at += if bytes[at] == b'\\' { 2 } else { 1 };
                }
                at += 1;
                out.push_str(&text[start..at]);
            }
            open @ (b'{' | b'[') => {
                out.push(open.into());
                let next = at + text[at..].len() - text[at..].trim_ascii_start().len();
                if matches!(bytes[next], b'}' | b']') {
                    out.push(bytes[next].into());
                    at = next + 1;
                    continue;
                }
                depth += 1;
                if let Some(layout) = layout {
                    if depth > MAX_DEPTH {
                        return Err(format!("JSON is nested deeper than {MAX_DEPTH} levels"));
                    }
                    layout.new_line(&mut out, depth);
                }
            }
            close @ (b'}' | b']') => {
                depth -= 1;
                if let Some(layout) = layout {
                    layout.new_line(&mut out, depth);
                }
                out.push(close.into());
            }
            b',' => {
                out.push(',');
                if let Some(layout) = layout {
                    layout.new_line(&mut out, depth);
                }
            }
            b':' => out.push_str(if layout.is_some() { ": " } else { ":" }),
            _ => {
                while at < bytes.len() && !b" \t\r\n,:]}".contains(&bytes[at]) {
                    at += 1;
                }
                out.push_str(&text[start..at]);
            }
        }
    }
    keep_final_line(text, &mut out, layout);
    Ok(out)
}

fn keep_final_line(text: &str, out: &mut String, layout: Option<&Layout>) {
    if let Some(layout) = layout.filter(|_| text.ends_with('\n')) {
        out.push_str(layout.eol);
    }
}

fn unescape_json(text: &str) -> Result<String, String> {
    let text = text.trim_end_matches(['\r', '\n']);
    let quoted = text.len() > 1 && text.starts_with('"') && text.ends_with('"');
    let result = if quoted {
        serde_json::from_str(text)
    } else {
        serde_json::from_str(&format!("\"{text}\""))
    };
    result.map_err(|_| "Invalid JSON string escape".into())
}

/// The parser rejects every DTD, so entity expansion and external files are impossible.
fn check_xml(text: &str) -> Result<(), String> {
    let mut depth = 0usize;
    for token in tokens(text) {
        match token {
            Token::Open(_) => depth += 1,
            Token::Close(_) => depth = depth.saturating_sub(1),
            _ => {}
        }
        // The parser recurses, so the limit has to come first.
        if depth > MAX_DEPTH {
            return Err(format!("XML is nested deeper than {MAX_DEPTH} levels"));
        }
    }
    roxmltree::Document::parse(text)
        .map(|_| ())
        .map_err(|e| format!("Invalid XML: {e}"))
}

#[derive(Clone, Copy, Debug, PartialEq)]
enum Token<'a> {
    Open(&'a str),
    Close(&'a str),
    Empty(&'a str),
    /// A comment, a processing instruction or the declaration.
    Other(&'a str),
    Data(&'a str),
    Text(&'a str),
}

fn tokens(text: &str) -> Vec<Token<'_>> {
    let mut found = Vec::new();
    let mut rest = text;
    while !rest.is_empty() {
        let until = |end: &str| rest.find(end).map_or(rest.len(), |i| i + end.len());
        let (token, len) = if let Some(comment) = rest.strip_prefix("<!--") {
            let len = comment.find("-->").map_or(rest.len(), |i| i + 7);
            (Token::Other(&rest[..len]), len)
        } else if rest.starts_with("<![CDATA[") {
            let len = until("]]>");
            (Token::Data(&rest[..len]), len)
        } else if rest.starts_with("<?") {
            let len = until("?>");
            (Token::Other(&rest[..len]), len)
        } else if rest.starts_with("</") {
            let len = until(">");
            (Token::Close(&rest[..len]), len)
        } else if rest.starts_with('<') {
            let len = tag_length(rest);
            let tag = &rest[..len];
            if tag.ends_with("/>") {
                (Token::Empty(tag), len)
            } else {
                (Token::Open(tag), len)
            }
        } else {
            let len = rest.find('<').unwrap_or(rest.len());
            (Token::Text(&rest[..len]), len)
        };
        found.push(token);
        rest = &rest[len..];
    }
    found
}

/// A quoted attribute value may contain `>`.
fn tag_length(text: &str) -> usize {
    let mut quote = None;
    for (at, byte) in text.bytes().enumerate() {
        match (quote, byte) {
            (Some(open), _) if open == byte => quote = None,
            (None, b'"' | b'\'') => quote = Some(byte),
            (None, b'>') => return at + 1,
            _ => {}
        }
    }
    text.len()
}

struct Element {
    token: usize,
    has_child: bool,
    fixed: bool,
}

/// Which opening tags contain only elements. Everything else keeps its exact content, because
/// whitespace next to text can carry meaning.
fn indentable(tokens: &[Token]) -> Vec<bool> {
    let mut result = vec![false; tokens.len()];
    let mut open: Vec<Element> = Vec::new();
    for (at, token) in tokens.iter().enumerate() {
        match token {
            Token::Open(tag) => {
                if let Some(parent) = open.last_mut() {
                    parent.has_child = true;
                }
                open.push(Element {
                    token: at,
                    has_child: false,
                    fixed: tag.contains("xml:space"),
                });
            }
            Token::Empty(_) => {
                if let Some(parent) = open.last_mut() {
                    parent.has_child = true;
                }
            }
            Token::Close(_) => {
                if let Some(element) = open.pop() {
                    result[element.token] = element.has_child && !element.fixed;
                }
            }
            Token::Data(_) => {
                if let Some(parent) = open.last_mut() {
                    parent.fixed = true;
                }
            }
            Token::Text(text) if !text.trim_ascii().is_empty() => {
                if let Some(parent) = open.last_mut() {
                    parent.fixed = true;
                }
            }
            Token::Text(_) | Token::Other(_) => {}
        }
    }
    result
}

fn xml(text: &str, layout: &Layout) -> Result<String, String> {
    check_xml(text)?;
    let tokens = tokens(text);
    let indentable = indentable(&tokens);
    let mut out = String::with_capacity(text.len());
    let mut depth = 0;
    // Nesting inside an element whose content must stay exactly as it is.
    let mut fixed = 0;
    for (token, indent) in tokens.iter().zip(indentable) {
        let (Token::Open(s)
        | Token::Close(s)
        | Token::Empty(s)
        | Token::Other(s)
        | Token::Data(s)
        | Token::Text(s)) = *token;
        if fixed > 0 {
            out.push_str(s);
            match token {
                Token::Open(_) => fixed += 1,
                Token::Close(_) => fixed -= 1,
                _ => {}
            }
            continue;
        }
        if matches!(token, Token::Text(_)) {
            // A byte order mark is the only text allowed here that is not whitespace.
            out.push_str(s.trim_ascii());
            continue;
        }
        if matches!(token, Token::Close(_)) {
            depth -= 1;
        }
        if !out.trim_start_matches('\u{feff}').is_empty() {
            layout.new_line(&mut out, depth);
        }
        out.push_str(s);
        if matches!(token, Token::Open(_)) {
            if indent {
                depth += 1;
            } else {
                fixed = 1;
            }
        }
    }
    keep_final_line(text, &mut out, Some(layout));
    Ok(out)
}

fn decode_base64(text: &str) -> Result<String, String> {
    const INVALID: &str = "Invalid Base64 text";
    let compact: String = text.split_ascii_whitespace().collect();
    let url_safe = compact.contains(['-', '_']);
    let alphabet = if url_safe { &URL_SAFE } else { &STANDARD };
    let config =
        GeneralPurposeConfig::new().with_decode_padding_mode(DecodePaddingMode::Indifferent);
    let bytes = GeneralPurpose::new(alphabet, config)
        .decode(compact)
        .map_err(|_| INVALID)?;
    readable(bytes)
}

/// Decoded bytes go into a text document, so they must be text.
fn readable(bytes: Vec<u8>) -> Result<String, String> {
    String::from_utf8(bytes)
        .ok()
        .filter(|text| !text.contains('\0'))
        .ok_or_else(|| "The decoded data is binary, not UTF-8 text".into())
}

/// RFC 3986 percent encoding for one component, so `/`, `&` and `=` are encoded too.
fn encode_url(text: &str) -> String {
    use std::fmt::Write;
    let mut out = String::with_capacity(text.len());
    for byte in text.bytes() {
        if byte.is_ascii_alphanumeric() || b"-._~".contains(&byte) {
            out.push(byte.into());
        } else {
            write!(out, "%{byte:02X}").expect("writing to a string");
        }
    }
    out
}

/// `+` stays as it is. It only means a space in form data.
fn decode_url(text: &str) -> Result<String, String> {
    let bytes = text.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut at = 0;
    while at < bytes.len() {
        if bytes[at] != b'%' {
            out.push(bytes[at]);
            at += 1;
            continue;
        }
        let digit = |i: usize| bytes.get(i).and_then(|b| char::from(*b).to_digit(16));
        let (Some(high), Some(low)) = (digit(at + 1), digit(at + 2)) else {
            return Err("Invalid percent encoding".into());
        };
        out.push((high * 16 + low) as u8);
        at += 3;
    }
    readable(out)
}

#[cfg(test)]
mod tests {
    use super::{Tool::*, *};

    fn run(tool: Tool, text: &str) -> Result<Option<String>, String> {
        apply(tool, text, "  ", "\n")
    }
    fn ok(tool: Tool, text: &str) -> String {
        run(tool, text).unwrap().unwrap()
    }

    #[test]
    fn json_changes_only_whitespace_between_tokens() {
        let raw = "{\"b\":1.0,\"a\":12345678901234567890123,\"b\":1e400,\"ş\":\"x , : { \\\" \\u00e7 😀\",\"e\":{ },\"l\":[ ],\"n\":[null,true,-0]}";
        let pretty = ok(JsonFormat, raw);
        assert_eq!(
            pretty,
            "{\n  \"b\": 1.0,\n  \"a\": 12345678901234567890123,\n  \"b\": 1e400,\n  \"ş\": \"x , : { \\\" \\u00e7 😀\",\n  \"e\": {},\n  \"l\": [],\n  \"n\": [\n    null,\n    true,\n    -0\n  ]\n}"
        );
        assert_eq!(ok(JsonFormat, &pretty), pretty);
        assert_eq!(
            ok(JsonMinify, &pretty),
            raw.replace("{ }", "{}").replace("[ ]", "[]")
        );
    }

    #[test]
    fn json_keeps_the_line_ending_and_final_line() {
        assert_eq!(
            apply(JsonFormat, "[1]\r\n", "\t", "\r\n").unwrap().unwrap(),
            "[\r\n\t1\r\n]\r\n"
        );
        assert_eq!(ok(JsonFormat, " 7 "), "7");
    }

    #[test]
    fn invalid_json_is_refused() {
        for bad in [
            "{",
            "{\"a\":1,}",
            "[1 2]",
            "{'a':1}",
            "nul",
            "\"\\x\"",
            "1 2",
            "[01]",
            "\"a\nb\"",
        ] {
            for tool in [JsonCheck, JsonFormat, JsonMinify] {
                assert!(run(tool, bad).is_err(), "{bad}");
            }
        }
        assert!(run(JsonCheck, "[1,\n 2,]").unwrap_err().contains("line 2"));
        assert_eq!(run(JsonCheck, "[1]"), Ok(None));
    }

    #[test]
    fn deep_nesting_fails_instead_of_filling_memory() {
        let json = "[".repeat(100_000) + &"]".repeat(100_000);
        assert!(run(JsonFormat, &json).unwrap_err().contains("nested"));
        assert_eq!(ok(JsonMinify, &json), json);
        let xml = "<a>".repeat(100_000) + &"</a>".repeat(100_000);
        assert!(run(XmlFormat, &xml).unwrap_err().contains("nested"));
        assert!(run(XmlCheck, &"<a".repeat(100_000)).is_err());
    }

    #[test]
    fn xml_indents_elements_and_keeps_text() {
        let raw = "<?xml version=\"1.0\"?><r a='1>0'><b/><!-- n --><p>Merhaba <i>dünya</i> !</p><e></e><s> </s><c><![CDATA[ <x> ]]></c><k xml:space=\"preserve\"> <z/> </k></r>\n";
        let pretty = ok(XmlFormat, raw);
        assert_eq!(
            pretty,
            "<?xml version=\"1.0\"?>\n<r a='1>0'>\n  <b/>\n  <!-- n -->\n  <p>Merhaba <i>dünya</i> !</p>\n  <e></e>\n  <s> </s>\n  <c><![CDATA[ <x> ]]></c>\n  <k xml:space=\"preserve\"> <z/> </k>\n</r>\n"
        );
        assert_eq!(ok(XmlFormat, &pretty), pretty);
    }

    #[test]
    fn invalid_xml_and_every_dtd_are_refused() {
        for bad in [
            "<a>",
            "<a></b>",
            "<a b=1/>",
            "text",
            "<a>&nope;</a>",
            "<!DOCTYPE a [<!ENTITY x SYSTEM \"file:///etc/passwd\">]><a>&x;</a>",
            "<!DOCTYPE a [<!ENTITY x \"y\">]><a>&x;</a>",
        ] {
            assert!(run(XmlCheck, bad).is_err(), "{bad}");
            assert!(run(XmlFormat, bad).is_err(), "{bad}");
        }
        assert_eq!(run(XmlCheck, "<a/>"), Ok(None));
    }

    #[test]
    fn base64_round_trips_text_and_refuses_binary() {
        let text = "İstanbul 😀\r\n";
        assert_eq!(ok(Base64Decode, &ok(Base64Encode, text)), text);
        assert_eq!(ok(Base64Encode, "ab"), "YWI=");
        assert_eq!(ok(Base64Decode, "YW\n I"), "ab");
        assert_eq!(ok(Base64Decode, "Pz8_"), "???");
        for bad in ["Y", "Y*Jj", "YWI=YWI=", "/w==", "AA=="] {
            assert!(run(Base64Decode, bad).is_err(), "{bad}");
        }
    }

    #[test]
    fn url_and_json_strings_round_trip() {
        let text = "a b&c=ç/😀+%~";
        assert_eq!(ok(UrlEncode, "a b/ç"), "a%20b%2F%C3%A7");
        assert_eq!(ok(UrlDecode, &ok(UrlEncode, text)), text);
        assert_eq!(ok(UrlDecode, "a+b"), "a+b");
        for bad in ["%", "%4", "%zz", "%ff", "%00"] {
            assert!(run(UrlDecode, bad).is_err(), "{bad}");
        }
        let text = "say \"hi\"\n\tC:\\x ç";
        assert_eq!(ok(JsonUnescape, &ok(JsonEscape, text)), text);
        assert_eq!(ok(JsonUnescape, "\"a\\u00e7\""), "aç");
        for bad in ["\\q", "a\"b", "\\ud800"] {
            assert!(run(JsonUnescape, bad).is_err(), "{bad}");
        }
    }

    #[test]
    fn empty_and_oversized_input_is_refused() {
        assert!(run(JsonFormat, " \n").is_err());
        assert!(run(Base64Encode, &"a".repeat(MAX_INPUT + 1)).is_err());
    }
}
// ref: 32f3337066a0c79eaf6d3a30c96aac8b
