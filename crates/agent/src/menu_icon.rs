//! A module's menu icon (decision 0022): the SVG its manifest's `menu.icon`
//! names, read from the package and checked before it is told to the core.
//! The check is textual and conservative: a plain SVG with a `viewBox`, no
//! script, no event attribute, no `foreignObject` or `style`, no reference
//! outside the file and no DTD. A doubtful file is refused.

use module_manifest::Manifest;

use crate::role_files::Package;

/// The largest icon taken (16 KiB).
pub const MAX_ICON_BYTES: usize = 16 * 1024;

/// The SVG namespace the root element must declare: without it, a browser
/// does not draw the file as an image.
const SVG_NAMESPACE: &str = "xmlns=\"http://www.w3.org/2000/svg\"";

/// What no icon may contain, lower-cased.
const FORBIDDEN: &[&str] = &[
    "<!doctype",
    "<!entity",
    "<!element",
    "<!attlist",
    "<script",
    "<foreignobject",
    "<style",
    "<iframe",
    "<embed",
    "<object",
    "<![cdata[",
];

/// The icon of `manifest`'s menu entry read from `package`, checked; none
/// when it names none, or (with a warning) when it cannot be read or is
/// refused: the entry is then told without it.
pub fn read(module: &str, manifest: &Manifest, package: &dyn Package) -> Option<String> {
    let path = manifest.menu.as_ref()?.icon.as_deref()?;
    let checked = package
        .files_under(path)
        .and_then(|files| match files.as_slice() {
            [(found, bytes)] if found == path => check(bytes),
            _ => Err("it is not one file".into()),
        });
    match checked {
        Ok(svg) => Some(svg),
        Err(why) => {
            tracing::warn!(%module, %path, "its menu icon is left out: {why}");
            None
        }
    }
}

/// `bytes` as the icon's text, if it is a plain SVG.
pub fn check(bytes: &[u8]) -> Result<String, String> {
    if bytes.len() > MAX_ICON_BYTES {
        return Err(format!("it is above {MAX_ICON_BYTES} bytes"));
    }
    let text = std::str::from_utf8(bytes).map_err(|_| "it is not UTF-8".to_string())?;
    let lower = text.to_ascii_lowercase();
    if let Some(bad) = FORBIDDEN.iter().find(|f| lower.contains(*f)) {
        return Err(format!("it has {bad}"));
    }
    check_root(&lower)?;
    check_processing_instructions(&lower)?;
    check_attributes(&lower)?;
    check_urls(&lower)?;
    Ok(text.to_string())
}

/// The root element is `<svg …>` with the SVG namespace and a `viewBox`,
/// after at most an XML declaration, comments and white space.
fn check_root(lower: &str) -> Result<(), String> {
    let mut rest = lower.trim_start();
    if let Some(after) = rest.strip_prefix("<?xml") {
        rest = after
            .split_once("?>")
            .ok_or("an unclosed XML declaration")?
            .1;
    }
    loop {
        rest = rest.trim_start();
        match rest.strip_prefix("<!--") {
            Some(after) => rest = after.split_once("-->").ok_or("an unclosed comment")?.1,
            None => break,
        }
    }
    let tag = rest
        .strip_prefix("<svg")
        .filter(|r| r.starts_with(|c: char| c.is_ascii_whitespace()))
        .and_then(|r| r.split_once('>'))
        .map(|(tag, _)| tag)
        .ok_or("its root element is not <svg>")?;
    if !tag.contains(SVG_NAMESPACE) {
        return Err("its root does not declare the SVG namespace".into());
    }
    if !tag.contains("viewbox=") {
        return Err("its root has no viewBox".into());
    }
    Ok(())
}

/// No processing instruction but the XML declaration at the start.
fn check_processing_instructions(lower: &str) -> Result<(), String> {
    let at_start = usize::from(lower.trim_start().starts_with("<?xml"));
    if lower.matches("<?").count() > at_start {
        return Err("it has a processing instruction".into());
    }
    Ok(())
}

/// No event attribute (`on…=`), and every `href` a fragment (`#…`). An
/// attribute is a name after white space and before `=`.
fn check_attributes(lower: &str) -> Result<(), String> {
    let bytes = lower.as_bytes();
    let mut i = 0;
    while i < bytes.len() {
        if !bytes[i].is_ascii_whitespace() {
            i += 1;
            continue;
        }
        let start = i + 1;
        let mut end = start;
        while end < bytes.len()
            && (bytes[end].is_ascii_alphanumeric()
                || matches!(bytes[end], b'-' | b'_' | b':' | b'.'))
        {
            end += 1;
        }
        let name = &lower[start..end];
        let value = lower[end..].trim_start();
        if !name.is_empty() {
            if let Some(value) = value.strip_prefix('=') {
                check_attribute(name, value.trim_start())?;
            }
        }
        i = end.max(start);
    }
    Ok(())
}

fn check_attribute(name: &str, value: &str) -> Result<(), String> {
    let local = name.rsplit(':').next().unwrap_or(name);
    if local.starts_with("on") {
        return Err(format!("it has the event attribute {name}"));
    }
    if local == "href" || local == "src" {
        let inner = value.trim_start_matches(['"', '\'']).trim_start();
        if !inner.starts_with('#') {
            return Err(format!("its {name} is not a reference inside the file"));
        }
    }
    Ok(())
}

/// Every `url(` a fragment of the file (`url(#…)`).
fn check_urls(lower: &str) -> Result<(), String> {
    for (at, _) in lower.match_indices("url(") {
        let inner = lower[at + 4..].trim_start().trim_start_matches(['"', '\'']);
        if !inner.starts_with('#') {
            return Err("it has a url( outside the file".into());
        }
    }
    Ok(())
}

#[cfg(test)]
#[path = "menu_icon_tests.rs"]
mod tests;
