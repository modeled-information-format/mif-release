//! A page before it is written in either form.
//!
//! Every page is built once, as blocks, and written twice: as HTML for the
//! static site and as a Confluence storage-format body.

/// A run of text, or a link to another generated page.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Inline {
    /// Plain text. It is escaped when the page is written.
    Text(String),
    /// A link to the generated page with the id `page`.
    Link {
        /// The id of the page linked to.
        page: String,
        /// The text of the link.
        text: String,
    },
}

/// The content of one paragraph, table cell, or list entry.
pub type Line = Vec<Inline>;

/// A line of plain text.
pub fn text(value: impl Into<String>) -> Line {
    vec![Inline::Text(value.into())]
}

/// A line that is one link.
pub fn link(page: impl Into<String>, text: impl Into<String>) -> Line {
    vec![Inline::Link {
        page: page.into(),
        text: text.into(),
    }]
}

/// One entry of a list, with the entries nested under it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Entry {
    /// The entry's own content.
    pub line: Line,
    /// The entries nested under it.
    pub children: Vec<Self>,
}

/// A table. `head`, when it is not empty, is a first row of header cells;
/// with `lead`, the first cell of every other row is a header cell too.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Table {
    /// The header row, or empty for none.
    pub head: Vec<Line>,
    /// The other rows.
    pub rows: Vec<Vec<Line>>,
    /// Whether the first cell of each row is a header cell.
    pub lead: bool,
}

impl Table {
    /// A table of named values: each row is a header cell and a value.
    pub fn fields(rows: Vec<(String, Line)>) -> Self {
        Self {
            head: Vec::new(),
            rows: rows
                .into_iter()
                .map(|(name, value)| vec![text(name), value])
                .collect(),
            lead: true,
        }
    }
}

/// One block of a page.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Block {
    /// A section heading.
    Heading(String),
    /// A paragraph.
    Paragraph(Line),
    /// A table.
    Table(Table),
    /// A list, which may nest.
    List(Vec<Entry>),
}

/// One generated page.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Page {
    /// The page's id: stable across releases, never made from a name or a
    /// notation.
    pub id: String,
    /// The page's title, for people. It may change between releases.
    pub title: String,
    /// The record the page is for, on a record page.
    pub record: Option<RecordRef>,
    /// The page's content.
    pub blocks: Vec<Block>,
}

/// The record a record page is for.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RecordRef {
    /// The permanent key.
    pub key: String,
    /// The entity type.
    pub entity_type: String,
    /// The notation.
    pub notation: String,
    /// The release status, as a release writes it.
    pub status: &'static str,
}

/// The id of the catalog page, the root of the generated pages.
pub const CATALOG: &str = "catalog";

/// The id of the change list page.
pub const CHANGES: &str = "changes";

/// The id of the page of the record with the permanent key `key`.
pub fn record_id(key: &str) -> String {
    format!("record-{key}")
}

/// The id of the map page of an entity type.
pub fn map_id(entity_type: &str) -> String {
    format!("map-{entity_type}")
}

/// The id of the cross table page of a relationship type.
pub fn relationships_id(rel_type: &str) -> String {
    format!("relationships-{rel_type}")
}

/// The path of a page's file within the static site, from its id.
pub fn html_path(id: &str) -> String {
    if id == CATALOG {
        return "index.html".to_owned();
    }
    id.strip_prefix("record-")
        .map_or_else(|| format!("{id}.html"), |key| format!("records/{key}.html"))
}
