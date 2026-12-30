//! Turns untrusted HTML and CSS into a document that can only be looked at.
//! Nothing is copied through: the output is written anew from an allowlist, so
//! scripts, event handlers, forms, frames and remote addresses do not survive.
//! The viewer also shows it in a sandbox with no scripts; this is the first of
//! those two walls, not the only one.

use ego_tree::iter::Edge;
use scraper::{Html, Node};

/// Surrounds the number of a stored resource inside saved HTML and CSS.
pub(crate) const MARK: char = '\u{E000}';

const MAX_IMPORT_DEPTH: usize = 4;

pub(crate) fn placeholder(n: usize) -> String {
    format!("{MARK}{n}{MARK}")
}

/// Where the files a document refers to come from.
pub(crate) trait Assets {
    /// A picture or font to keep. `None` if it could not be obtained.
    fn keep(&mut self, address: &str, base: &url::Url) -> Option<usize>;
    /// A stylesheet's text and the address its own references start from.
    fn style(&mut self, address: &str, base: &url::Url) -> Option<(String, url::Url)>;
}

/// Elements whose whole content is dropped.
const DROPPED: &[&str] = &[
    "script", "noscript", "template", "iframe", "frame", "frameset", "object", "embed", "applet",
    "style", "link", "meta", "base", "title", "head", "input", "select", "textarea", "canvas",
    "audio", "video", "source", "track", "portal", "math",
];

const KEPT: &[&str] = &[
    "a",
    "abbr",
    "acronym",
    "address",
    "article",
    "aside",
    "b",
    "bdi",
    "bdo",
    "big",
    "blockquote",
    "br",
    "caption",
    "center",
    "cite",
    "code",
    "col",
    "colgroup",
    "data",
    "dd",
    "del",
    "details",
    "dfn",
    "div",
    "dl",
    "dt",
    "em",
    "figcaption",
    "figure",
    "font",
    "footer",
    "h1",
    "h2",
    "h3",
    "h4",
    "h5",
    "h6",
    "header",
    "hr",
    "i",
    "img",
    "ins",
    "kbd",
    "li",
    "main",
    "mark",
    "menu",
    "nav",
    "ol",
    "p",
    "picture",
    "pre",
    "q",
    "rp",
    "rt",
    "ruby",
    "s",
    "samp",
    "section",
    "small",
    "span",
    "strike",
    "strong",
    "sub",
    "summary",
    "sup",
    "table",
    "tbody",
    "td",
    "tfoot",
    "th",
    "thead",
    "time",
    "tr",
    "tt",
    "u",
    "ul",
    "var",
    "wbr",
    // Drawing, without scripting, links or embedded documents.
    "svg",
    "g",
    "path",
    "circle",
    "ellipse",
    "line",
    "polyline",
    "polygon",
    "rect",
    "text",
    "tspan",
    "defs",
    "lineargradient",
    "radialgradient",
    "stop",
    "clippath",
    "mask",
    "symbol",
    "use",
    "desc",
];

/// Elements worth keeping when only the reading text is wanted.
const READABLE: &[&str] = &[
    "a",
    "abbr",
    "b",
    "bdi",
    "blockquote",
    "br",
    "caption",
    "cite",
    "code",
    "dd",
    "del",
    "dfn",
    "dl",
    "dt",
    "em",
    "figcaption",
    "figure",
    "h1",
    "h2",
    "h3",
    "h4",
    "h5",
    "h6",
    "hr",
    "i",
    "img",
    "ins",
    "kbd",
    "li",
    "mark",
    "ol",
    "p",
    "pre",
    "q",
    "s",
    "samp",
    "small",
    "strong",
    "sub",
    "sup",
    "table",
    "tbody",
    "td",
    "tfoot",
    "th",
    "thead",
    "time",
    "tr",
    "u",
    "ul",
    "var",
];

const VOID: &[&str] = &["br", "col", "hr", "img", "wbr"];

/// A page's own element name, such as `<doc-toolbar>`. Without scripts it is an
/// ordinary box, and the page's stylesheet often relies on it.
fn custom(name: &str) -> bool {
    name.starts_with(|c: char| c.is_ascii_lowercase())
        && name.contains('-')
        && name
            .bytes()
            .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-')
}

/// Whether `text` is exactly a reference to a stored resource.
fn is_placeholder(text: &str) -> bool {
    text.strip_prefix(MARK)
        .and_then(|t| t.strip_suffix(MARK))
        .is_some_and(|n| !n.is_empty() && n.bytes().all(|b| b.is_ascii_digit()))
}

const ATTRIBUTES: &[&str] = &[
    "class",
    "id",
    "dir",
    "lang",
    "title",
    "alt",
    "width",
    "height",
    "colspan",
    "rowspan",
    "scope",
    "align",
    "valign",
    "role",
    "start",
    "type",
    "reversed",
    "value",
    "open",
    "datetime",
    "span",
    "data-missing",
    "color",
    "face",
    "size",
    "bgcolor",
    "border",
    "cellpadding",
    "cellspacing",
    "nowrap",
    // Drawing.
    "viewbox",
    "d",
    "fill",
    "stroke",
    "stroke-width",
    "stroke-linecap",
    "stroke-linejoin",
    "fill-rule",
    "clip-rule",
    "clip-path",
    "transform",
    "cx",
    "cy",
    "r",
    "rx",
    "ry",
    "x",
    "y",
    "x1",
    "x2",
    "y1",
    "y2",
    "points",
    "offset",
    "stop-color",
    "stop-opacity",
    "opacity",
    "preserveaspectratio",
    "text-anchor",
    "font-size",
    "font-family",
    "gradientunits",
    "gradienttransform",
    "xmlns",
];

/// HTML parsing lowercases these; SVG needs their case back.
fn cased(name: &str) -> &str {
    match name {
        "viewbox" => "viewBox",
        "preserveaspectratio" => "preserveAspectRatio",
        "gradientunits" => "gradientUnits",
        "gradienttransform" => "gradientTransform",
        "lineargradient" => "linearGradient",
        "radialgradient" => "radialGradient",
        "clippath" => "clipPath",
        other => other,
    }
}

pub(crate) fn escape(text: &str, out: &mut String) {
    for c in text.chars() {
        match c {
            '&' => out.push_str("&amp;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            '"' => out.push_str("&quot;"),
            MARK | '\0' => {}
            c => out.push(c),
        }
    }
}

fn web_address(address: &str, base: &url::Url) -> Option<url::Url> {
    let url = base.join(address.trim()).ok()?;
    matches!(url.scheme(), "http" | "https" | "epub").then_some(url)
}

/// The address of a picture, including the common lazy-loading spellings.
fn image_source(element: &scraper::node::Element) -> Option<&str> {
    let real = |v: &&str| !v.trim().is_empty() && !v.starts_with("data:image/gif;base64,R0lGOD");
    ["data-src", "data-original", "data-lazy-src", "src"]
        .iter()
        .find_map(|a| element.attr(a).filter(real))
        .or_else(|| {
            let set = element
                .attr("srcset")
                .or_else(|| element.attr("data-srcset"))?;
            set.split(',').next_back()?.split_whitespace().next()
        })
}

/// A data address that is only a picture.
fn inline_image(address: &str) -> bool {
    let lower = address.trim_start().to_ascii_lowercase();
    [
        "data:image/png",
        "data:image/jpeg",
        "data:image/gif",
        "data:image/webp",
        "data:image/svg+xml",
    ]
    .iter()
    .any(|p| lower.starts_with(p))
}

fn start_tag(
    element: &scraper::node::Element,
    name: &str,
    base: &url::Url,
    assets: &mut dyn Assets,
    out: &mut String,
) {
    out.push('<');
    out.push_str(cased(name));
    for (key, value) in element.attrs() {
        let key = key.to_ascii_lowercase();
        if ATTRIBUTES.contains(&key.as_str()) || key.starts_with("aria-") {
            out.push(' ');
            out.push_str(cased(&key));
            out.push_str("=\"");
            escape(value, out);
            out.push('"');
        }
    }
    if let Some(style) = element.attr("style") {
        out.push_str(" style=\"");
        escape(&css(style, base, assets, MAX_IMPORT_DEPTH), out);
        out.push('"');
    }
    match name {
        "a" => {
            // Links never go anywhere from inside the archive. Their address
            // stays visible; a link within the page still scrolls.
            if let Some(href) = element.attr("href").or_else(|| element.attr("data-link")) {
                if let Some(fragment) = href
                    .strip_prefix('#')
                    .or_else(|| href.strip_prefix("about:srcdoc#"))
                {
                    out.push_str(" href=\"about:srcdoc#");
                    escape(fragment, out);
                    out.push('"');
                } else if let Some(url) = web_address(href, base) {
                    out.push_str(" data-link=\"");
                    escape(url.as_str(), out);
                    out.push('"');
                    if element.attr("title").is_none() {
                        out.push_str(" title=\"");
                        escape(url.as_str(), out);
                        out.push('"');
                    }
                }
            }
        }
        "img" => {
            if let Some(source) = image_source(element) {
                let kept = if inline_image(source) || is_placeholder(source) {
                    Some(source.trim().to_string())
                } else {
                    web_address(source, base)
                        .and_then(|u| assets.keep(u.as_str(), base))
                        .map(placeholder)
                };
                match kept {
                    Some(src) => {
                        out.push_str(" src=\"");
                        if src.starts_with(MARK) {
                            out.push_str(&src);
                        } else {
                            escape(&src, out);
                        }
                        out.push('"');
                    }
                    None => out.push_str(" data-missing=\"true\""),
                }
            }
        }
        "use" => {
            if let Some(href) = element.attr("href").or_else(|| element.attr("xlink:href"))
                && href.starts_with('#')
            {
                out.push_str(" href=\"");
                escape(href, out);
                out.push('"');
            }
        }
        _ => {}
    }
    out.push('>');
}

/// Writes what is inside `root`, keeping only allowed elements. Walks without
/// recursion, so deep nesting cannot exhaust the stack.
pub(crate) fn serialize(
    root: ego_tree::NodeRef<'_, Node>,
    reading: bool,
    base: &url::Url,
    assets: &mut dyn Assets,
    out: &mut String,
) {
    let allowed = if reading { READABLE } else { KEPT };
    let skipped_for_reading = |name: &str| {
        reading && matches!(name, "nav" | "aside" | "footer" | "form" | "button" | "svg")
    };
    let mut skipping = None;
    for edge in root.traverse() {
        let (node, opening) = match edge {
            Edge::Open(n) => (n, true),
            Edge::Close(n) => (n, false),
        };
        if node.id() == root.id() {
            continue;
        }
        if let Some(until) = skipping {
            if !opening && node.id() == until {
                skipping = None;
            }
            continue;
        }
        match node.value() {
            Node::Text(text) if opening => escape(text, out),
            Node::Element(element) => {
                let name = element.name();
                if DROPPED.contains(&name) || skipped_for_reading(name) {
                    if opening {
                        skipping = Some(node.id());
                    }
                } else if allowed.contains(&name) || (!reading && custom(name)) {
                    if opening {
                        start_tag(element, name, base, assets, out);
                    } else if !VOID.contains(&name) {
                        out.push_str("</");
                        out.push_str(cased(name));
                        out.push('>');
                    }
                } else if reading && !opening && matches!(name, "div" | "section") {
                    out.push(' ');
                }
            }
            _ => {}
        }
    }
}

/// The words of a document, one line per block, for search and excerpts.
pub(crate) fn text_of(root: ego_tree::NodeRef<'_, Node>, limit: usize) -> String {
    let block = |name: &str| {
        matches!(
            name,
            "p" | "div"
                | "li"
                | "h1"
                | "h2"
                | "h3"
                | "h4"
                | "h5"
                | "h6"
                | "br"
                | "tr"
                | "pre"
                | "blockquote"
                | "section"
                | "article"
                | "table"
                | "figcaption"
                | "dt"
                | "dd"
        )
    };
    let mut out = String::new();
    let mut skipping = None;
    for edge in root.traverse() {
        let (node, opening) = match edge {
            Edge::Open(n) => (n, true),
            Edge::Close(n) => (n, false),
        };
        if let Some(until) = skipping {
            if !opening && node.id() == until {
                skipping = None;
            }
            continue;
        }
        match node.value() {
            Node::Text(text) if opening => {
                for word in text.split_whitespace() {
                    if !out.is_empty() && !out.ends_with(['\n', ' ']) {
                        out.push(' ');
                    }
                    out.extend(word.chars().filter(|&c| c != MARK && c != '\0'));
                }
            }
            Node::Element(element) => {
                let name = element.name();
                if opening && matches!(name, "script" | "style" | "noscript" | "template" | "svg") {
                    skipping = Some(node.id());
                } else if block(name) && !out.is_empty() && !out.ends_with('\n') {
                    out.push('\n');
                }
            }
            _ => {}
        }
        if out.len() >= limit {
            break;
        }
    }
    let mut end = out.len().min(limit);
    while !out.is_char_boundary(end) {
        end -= 1;
    }
    out.truncate(end);
    out.trim().to_string()
}

pub(crate) fn find<'a>(document: &'a Html, name: &str) -> Option<ego_tree::NodeRef<'a, Node>> {
    document
        .tree
        .root()
        .descendants()
        .find(|n| matches!(n.value(), Node::Element(e) if e.name() == name))
}

/// Rewrites a stylesheet so that it can only refer to stored resources.
pub(crate) fn css(text: &str, base: &url::Url, assets: &mut dyn Assets, depth: usize) -> String {
    let mut out = String::with_capacity(text.len());
    let mut rest = text;
    // ASCII lowercasing keeps byte positions.
    let starts = |s: &str, p: &str| {
        s.len() >= p.len() && s.as_bytes()[..p.len()].eq_ignore_ascii_case(p.as_bytes())
    };
    while let Some(c) = rest.chars().next() {
        if rest.starts_with("/*") {
            rest = rest[2..].split_once("*/").map_or("", |(_, after)| after);
        } else if c == '"' || c == '\'' {
            let (string, after) = quoted(rest, c);
            out.push(c);
            out.push_str(&string.replace('<', "\\3c ").replace(MARK, ""));
            out.push(c);
            rest = after;
        } else if starts(rest, "@import") {
            let (rule, after) = rest.split_once(';').unwrap_or((rest, ""));
            rest = after;
            let target = rule["@import".len()..].trim();
            let target = if starts(target, "url(") {
                target[4..].split(')').next().unwrap_or("")
            } else {
                target.split_whitespace().next().unwrap_or("")
            };
            let target = target.trim().trim_matches(['"', '\'']);
            if depth < MAX_IMPORT_DEPTH
                && let Some(url) = web_address(target, base)
                && let Some((sheet, from)) = assets.style(url.as_str(), base)
            {
                out.push_str(&css(&sheet, &from, assets, depth + 1));
                out.push('\n');
            }
        } else if starts(rest, "url(") {
            let inner = rest[4..].trim_start();
            let (target, after) = match inner.chars().next() {
                Some(q @ ('"' | '\'')) => {
                    let (s, after) = quoted(inner, q);
                    (s, after.split_once(')').map_or("", |(_, a)| a))
                }
                _ => inner.split_once(')').unwrap_or((inner, "")),
            };
            rest = after;
            let target = target.trim();
            let local = target.starts_with('#') && !target.contains(['"', '<', ')', MARK]);
            let picture = inline_image(target) && !target.contains(['"', '<', MARK]);
            if is_placeholder(target) || picture || local {
                out.push_str(&format!("url(\"{target}\")"));
            } else {
                match web_address(target, base).and_then(|u| assets.keep(u.as_str(), base)) {
                    Some(n) => out.push_str(&format!("url(\"{}\")", placeholder(n))),
                    None => out.push_str("url(\"about:invalid\")"),
                }
            }
        } else {
            // "</style" must never appear inside the element holding this.
            if c == '<' {
                out.push_str("\\3c ");
            } else if c != MARK && c != '\0' {
                out.push(c);
            }
            rest = &rest[c.len_utf8()..];
        }
    }
    out
}

/// The content of a CSS string starting at its quote, and what follows it.
fn quoted(text: &str, quote: char) -> (&str, &str) {
    let body = &text[1..];
    let mut escaped = false;
    for (i, c) in body.char_indices() {
        if escaped {
            escaped = false;
        } else if c == '\\' {
            escaped = true;
        } else if c == quote {
            return (&body[..i], &body[i + 1..]);
        } else if c == '\n' {
            return (&body[..i], &body[i..]);
        }
    }
    (body, "")
}

/// A complete document with its own, stricter, content policy.
pub(crate) fn document(
    html_attributes: &str,
    body_attributes: &str,
    style: &str,
    body: &str,
) -> String {
    format!(
        "<!doctype html><html{html_attributes}><head><meta charset=\"utf-8\">\
         <meta http-equiv=\"Content-Security-Policy\" content=\"default-src 'none'; \
         img-src data:; style-src 'unsafe-inline'; font-src data:\">\
         <meta name=\"viewport\" content=\"width=device-width, initial-scale=1\">\
         <style>{style}</style></head><body{body_attributes}>{body}</body></html>"
    )
}

/// For text shown without the page's own styling: a comfortable column that
/// follows the system's light or dark setting.
pub(crate) const READING_STYLE: &str = "
:root { color-scheme: light dark; }
body { margin: 0 auto; max-width: 40rem; padding: 1.5rem; background: Canvas; color: CanvasText;
  font: 1.125rem/1.75 Georgia, 'IBM Plex Sans Arabic', 'Noto Naskh Arabic', serif; overflow-wrap: anywhere; }
h1, h2, h3, h4 { line-height: 1.35; margin: 1.5em 0 .5em; }
p, ul, ol, pre, blockquote, table, figure { margin: 0 0 1em; }
ul, ol { padding-inline-start: 1.5em; }
img { max-width: 100%; height: auto; }
pre { overflow-x: auto; direction: ltr; text-align: left; font-size: .9rem; }
blockquote { margin-inline: 0; padding-inline-start: 1em; border-inline-start: 3px solid GrayText; }
table { display: block; overflow-x: auto; border-collapse: collapse; }
td, th { border: 1px solid GrayText; padding: .25rem .5rem; text-align: start; }
a[data-link] { color: LinkText; text-decoration: underline; }
";

/// Cleans a saved document again before it is shown. A saved page may have
/// arrived in an import, so what is stored is not trusted either. References to
/// stored resources are preserved; nothing new is fetched.
pub(crate) fn clean_again(stored: &str, base: &url::Url) -> String {
    struct Nothing;
    impl Assets for Nothing {
        fn keep(&mut self, _: &str, _: &url::Url) -> Option<usize> {
            None
        }
        fn style(&mut self, _: &str, _: &url::Url) -> Option<(String, url::Url)> {
            None
        }
    }
    let parsed = Html::parse_document(stored);
    let mut style = String::new();
    if let Some(head) = find(&parsed, "head") {
        for node in head.descendants() {
            if matches!(node.value(), Node::Element(e) if e.name() == "style") {
                for child in node.children() {
                    if let Node::Text(text) = child.value() {
                        style.push_str(&css(text, base, &mut Nothing, MAX_IMPORT_DEPTH));
                    }
                }
            }
        }
    }
    let mut body = String::new();
    let mut body_attributes = String::new();
    if let Some(node) = find(&parsed, "body") {
        if let Node::Element(e) = node.value() {
            body_attributes = root_attributes(e);
        }
        serialize(node, false, base, &mut Nothing, &mut body);
    }
    let html_attributes = find(&parsed, "html")
        .and_then(|n| n.value().as_element().map(root_attributes))
        .unwrap_or_default();
    document(&html_attributes, &body_attributes, &style, &body)
}

/// The harmless attributes of `<html>` and `<body>` that styling relies on.
pub(crate) fn root_attributes(element: &scraper::node::Element) -> String {
    let mut out = String::new();
    for name in ["class", "id", "dir", "lang"] {
        if let Some(value) = element.attr(name) {
            out.push_str(&format!(" {name}=\""));
            escape(value, &mut out);
            out.push('"');
        }
    }
    out
}

/// Rules added to a saved page: show what is missing, fit the window.
pub(crate) const PAGE_STYLE: &str = "
img { max-width: 100%; }
img[data-missing] { outline: 1px dashed GrayText; min-width: 3rem; min-height: 1.5rem; }
";
