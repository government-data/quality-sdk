use std::collections::BTreeMap;

use super::*;

/// lucide's `database`, as a module ships it.
const DATABASE: &str = r#"<svg xmlns="http://www.w3.org/2000/svg" width="24" height="24" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.5" stroke-linecap="round" stroke-linejoin="round">
  <ellipse cx="12" cy="5" rx="9" ry="3" />
  <path d="M3 5V19A9 3 0 0 0 21 19V5" />
  <path d="M3 12A9 3 0 0 0 21 12" />
</svg>
"#;

fn with(inside: &str) -> String {
    format!(
        r#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" fill="none">{inside}</svg>"#
    )
}

fn refused(svg: &str, why: &str) {
    match check(svg.as_bytes()) {
        Err(w) => assert!(w.contains(why), "{svg}: {w}"),
        Ok(_) => panic!("{svg}: taken"),
    }
}

#[test]
fn a_plain_outline_icon_is_taken_as_it_is() {
    assert_eq!(check(DATABASE.as_bytes()).unwrap(), DATABASE);
    let declared =
        format!("<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n<!-- lucide -->\n{DATABASE}");
    assert!(check(declared.as_bytes()).is_ok());
    let fragment =
        with(r##"<defs><path id="a" d="M1 1"/></defs><use href="#a"/><g mask="url(#m)"/>"##);
    assert!(
        check(fragment.as_bytes()).is_ok(),
        "references inside the file"
    );
}

#[test]
fn script_events_and_foreign_content_are_refused() {
    refused(&with("<script>alert(1)</script>"), "<script");
    refused(&with("<SCRIPT href=\"x.js\"/>"), "<script");
    refused(&with(r#"<path d="M1 1" onload="alert(1)"/>"#), "onload");
    refused(&with("<path d=\"M1 1\"\n  ONclick = 'x'/>"), "onclick");
    refused(
        &with("<foreignObject><div/></foreignObject>"),
        "<foreignobject",
    );
    refused(&with("<style>path{fill:red}</style>"), "<style");
    refused(&with("<![CDATA[x]]>"), "cdata");
    refused(
        &with("<?xml-stylesheet href=\"a.css\"?>"),
        "processing instruction",
    );
}

#[test]
fn references_outside_the_file_are_refused() {
    refused(&with(r#"<use href="https://evil.test/a.svg#x"/>"#), "href");
    refused(&with(r#"<use xlink:href="/a.svg#x"/>"#), "xlink:href");
    refused(
        &with(r#"<image href="data:image/png;base64,AAAA"/>"#),
        "href",
    );
    refused(&with(r#"<path fill="url(https://evil.test/p)"/>"#), "url(");
    refused(&with(r#"<path style="fill: url( 'a.svg#p')"/>"#), "url(");
}

#[test]
fn a_dtd_and_entities_are_refused() {
    let doctype = format!("<!DOCTYPE svg [<!ENTITY a \"b\">]>{}", with(""));
    refused(&doctype, "<!doctype");
    refused(
        &with("<!ENTITY x SYSTEM \"file:///etc/passwd\">"),
        "<!entity",
    );
}

#[test]
fn the_root_is_an_svg_with_its_namespace_and_a_viewbox() {
    refused("<html><svg viewBox=\"0 0 24 24\"/></html>", "root element");
    refused("<svgx viewBox=\"0 0 24 24\"></svgx>", "root element");
    refused("<svg viewBox=\"0 0 24 24\"></svg>", "namespace");
    refused(
        "<svg xmlns=\"http://www.w3.org/2000/svg\" width=\"24\"></svg>",
        "viewBox",
    );
    refused("not an svg", "root element");
}

#[test]
fn a_large_file_or_one_not_in_utf8_is_refused() {
    let large = with(&"<path d=\"M1 1\"/>".repeat(MAX_ICON_BYTES / 16));
    refused(&large, "above");
    assert!(check(b"<svg \xff>").unwrap_err().contains("UTF-8"));
}

/// A package of files by path.
struct Fake(BTreeMap<String, Vec<u8>>);

impl Package for Fake {
    fn files_under(&self, path: &str) -> Result<Vec<(String, Vec<u8>)>, String> {
        let dir = format!("{path}/");
        let found: Vec<_> = (self.0.iter())
            .filter(|(p, _)| p.as_str() == path || p.starts_with(&dir))
            .map(|(p, b)| (p.clone(), b.clone()))
            .collect();
        if found.is_empty() {
            return Err(format!("{path}: not found"));
        }
        Ok(found)
    }

    fn executable(&self, _: &str) -> Result<bool, String> {
        Ok(false)
    }
}

fn manifest(icon: &str) -> Manifest {
    Manifest::parse(&format!(
        "name: lake\nversion: 1.0.0\nroute: {{ path: /lake, service: web, port: 80 }}\n\
         menu: {{ label: {{ en: Lake, es: Lago }}{icon} }}\n"
    ))
    .unwrap()
}

#[test]
fn the_icon_is_read_from_the_package_or_left_out() {
    let package = |path: &str, svg: &str| Fake(BTreeMap::from([(path.into(), svg.into())]));
    let named = manifest(", icon: icon.svg");
    assert_eq!(
        read("lake", &named, &package("icon.svg", DATABASE)).as_deref(),
        Some(DATABASE)
    );
    assert_eq!(
        read("lake", &named, &package("other.svg", DATABASE)),
        None,
        "missing"
    );
    let bad = with("<script/>");
    assert_eq!(
        read("lake", &named, &package("icon.svg", &bad)),
        None,
        "refused"
    );
    assert_eq!(
        read("lake", &manifest(""), &package("icon.svg", DATABASE)),
        None,
        "none named"
    );
}

#[test]
fn the_core_is_told_the_icon_with_the_menu_entry() {
    use crate::installed_module::{Features, InstalledModule};
    let named = manifest(", icon: icon.svg");
    let mut told = InstalledModule::new("lake", "1.0.0", Some(&named), &Features::default());
    let body = serde_json::to_value(&told).unwrap();
    assert!(body["menu"].get("icon").is_none(), "not read yet: {body}");
    told.menu.as_mut().unwrap().icon = Some(DATABASE.into());
    let body = serde_json::to_value(&told).unwrap();
    assert_eq!(body["menu"]["icon"], DATABASE);
    assert_eq!(body["menu"]["label"]["en"], "Lake");
}
