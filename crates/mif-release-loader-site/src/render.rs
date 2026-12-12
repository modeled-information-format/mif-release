//! The two written forms of a page: HTML for the static site, and a
//! Confluence storage-format body.

use std::collections::BTreeMap;

use crate::doc::{self, Block, Entry, Inline, Line, Page, Table};

/// The style sheet of the static site.
pub const CSS: &str = "\
body { margin: 0 auto; max-width: 60rem; padding: 1rem; font-family: sans-serif; line-height: 1.5; color: #222; background: #fff; }
header, footer { color: #555; font-size: 0.9rem; }
footer { margin-top: 2rem; border-top: 1px solid #ccc; }
h1 { font-size: 1.6rem; }
h2 { font-size: 1.2rem; margin-top: 1.5rem; }
table { border-collapse: collapse; }
th, td { border: 1px solid #ccc; padding: 0.25rem 0.5rem; text-align: left; vertical-align: top; }
th { background: #f3f3f3; }
a { color: #1a4f8b; }
";

/// What marks an HTML record page as the page of a retired record.
pub const HTML_RETIRED: &str = "<meta name=\"mif-status\" content=\"retired\" />";

/// What marks a Confluence record page body as that of a retired record.
pub const CONFLUENCE_RETIRED: &str = "<th>Status</th><td>retired</td>";

/// The start of the tag that holds the release version in an HTML page.
pub const HTML_RELEASE: &str = "<meta name=\"mif-release\" content=\"";

/// Whether XML may hold a character.
const fn allowed(character: char) -> bool {
    matches!(character, '\t' | '\n' | '\r' | ' '..='\u{d7ff}' | '\u{e000}'..='\u{fffd}' | '\u{10000}'..)
}

/// Text made safe to hold in an element or in an attribute's value. A
/// character XML cannot hold is left out.
pub fn escape(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    for character in text.chars().filter(|character| allowed(*character)) {
        match character {
            '&' => out.push_str("&amp;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            '"' => out.push_str("&quot;"),
            '\'' => out.push_str("&#39;"),
            other => out.push(other),
        }
    }
    out
}

/// Text as a CDATA section. The one sequence a section cannot hold ends
/// the section and starts another.
fn cdata(text: &str) -> String {
    let held: String = text
        .chars()
        .filter(|character| allowed(*character))
        .collect();
    format!("<![CDATA[{}]]>", held.replace("]]>", "]]]]><![CDATA[>"))
}

/// How a link to another generated page is written.
type LinkWriter<'a> = &'a dyn Fn(&str, &str) -> String;

/// An element with its content, which is already escaped.
fn element(tag: &str, content: &str) -> String {
    format!("<{tag}>{content}</{tag}>")
}

fn line(content: &Line, link: LinkWriter<'_>) -> String {
    let part = |inline: &Inline| match inline {
        Inline::Text(text) => escape(text),
        Inline::Link { page, text } => link(page, text),
    };
    content.iter().map(part).collect()
}

fn list(entries: &[Entry], link: LinkWriter<'_>, out: &mut String) {
    out.push_str("<ul>\n");
    for entry in entries {
        out.push_str("<li>");
        out.push_str(&line(&entry.line, link));
        if !entry.children.is_empty() {
            out.push('\n');
            list(&entry.children, link, out);
        }
        out.push_str("</li>\n");
    }
    out.push_str("</ul>\n");
}

fn row(cells: &[Line], heads: usize, link: LinkWriter<'_>, out: &mut String) {
    out.push_str("<tr>");
    for (at, cell) in cells.iter().enumerate() {
        let tag = if at < heads { "th" } else { "td" };
        out.push_str(&element(tag, &line(cell, link)));
    }
    out.push_str("</tr>\n");
}

fn table(table: &Table, link: LinkWriter<'_>, out: &mut String) {
    out.push_str("<table>\n<tbody>\n");
    if !table.head.is_empty() {
        row(&table.head, table.head.len(), link, out);
    }
    for cells in &table.rows {
        row(cells, usize::from(table.lead), link, out);
    }
    out.push_str("</tbody>\n</table>\n");
}

/// The blocks of a page, in the elements both forms share.
fn blocks(page: &Page, link: LinkWriter<'_>) -> String {
    let mut out = String::new();
    for block in &page.blocks {
        match block {
            Block::Heading(text) => out.push_str(&(element("h2", &escape(text)) + "\n")),
            Block::Paragraph(content) => out.push_str(&(element("p", &line(content, link)) + "\n")),
            Block::Table(held) => table(held, link, &mut out),
            Block::List(entries) => list(entries, link, &mut out),
        }
    }
    out
}

/// A page as an HTML document of the static site. `titles` holds the title
/// of every generated page by its id; a link to a page it does not hold is
/// written as text.
pub fn html(page: &Page, titles: &BTreeMap<String, String>, version: &str) -> String {
    let up = if doc::html_path(&page.id).contains('/') {
        "../"
    } else {
        ""
    };
    let link = |target: &str, text: &str| {
        if titles.contains_key(target) {
            format!(
                "<a href=\"{up}{}\">{}</a>",
                escape(&doc::html_path(target)),
                escape(text)
            )
        } else {
            escape(text)
        }
    };
    let version = escape(version);
    let status = page.record.as_ref().map_or_else(String::new, |record| {
        format!(
            "<meta name=\"mif-status\" content=\"{}\" />\n",
            escape(record.status)
        )
    });
    let home = titles.get(doc::CATALOG).map_or("Catalog", String::as_str);
    format!(
        "<!DOCTYPE html>\n<html lang=\"en\">\n<head>\n<meta charset=\"utf-8\" />\n\
         {HTML_RELEASE}{version}\" />\n\
         <meta name=\"mif-page\" content=\"{id}\" />\n{status}\
         <meta name=\"viewport\" content=\"width=device-width, initial-scale=1\" />\n\
         <title>{title}</title>\n\
         <link rel=\"stylesheet\" href=\"{up}site.css\" />\n</head>\n<body>\n\
         <header><p>{home}</p></header>\n\
         <main>\n<h1>{title}</h1>\n{body}</main>\n\
         <footer><p>Release {version}</p></footer>\n</body>\n</html>\n",
        id = escape(&page.id),
        title = escape(&page.title),
        home = link(doc::CATALOG, home),
        body = blocks(page, &link),
    )
}

/// A page as a Confluence storage-format body. A link to another generated
/// page names that page by its title.
pub fn confluence(page: &Page, titles: &BTreeMap<String, String>, version: &str) -> String {
    let link = |target: &str, text: &str| {
        titles.get(target).map_or_else(
            || escape(text),
            |title| {
                format!(
                    "<ac:link><ri:page ri:content-title=\"{}\"/><ac:plain-text-link-body>{}</ac:plain-text-link-body></ac:link>",
                    escape(title),
                    cdata(text)
                )
            },
        )
    };
    format!(
        "{}<p>Release {}</p>\n",
        blocks(page, &link),
        escape(version)
    )
}
