//! The pages of a release: the catalog, one page for each record, the maps,
//! the cross tables, and the change list.

use std::collections::BTreeSet;

use mif_release_core::index::IndexRecord;
use serde_json::Value;

use crate::doc::{self, Block, Entry, Line, Page, RecordRef, Table, text};
use crate::model::{Model, label};

/// Every page of a release, ordered by id, each with a title no other page
/// has. `title` is the catalog's title and starts the title of every page
/// that is not a record's.
pub fn all(model: &Model<'_>, changes: &Value, title: &str) -> Vec<Page> {
    let mut pages = vec![change_list(changes, title)];
    pages.extend(
        model
            .hierarchies()
            .into_iter()
            .map(|entity_type| map(model, entity_type, title)),
    );
    pages.extend(
        model
            .relationship_types()
            .into_iter()
            .map(|rel_type| cross_table(model, rel_type, title)),
    );
    let others: Vec<(String, String)> = pages
        .iter()
        .map(|page| (page.id.clone(), page.title.clone()))
        .collect();
    pages.push(catalog(model, title, &others));
    pages.extend(
        model
            .index
            .records
            .iter()
            .map(|record| record_page(model, record)),
    );
    pages.sort_by(|a, b| a.id.cmp(&b.id));
    distinct_titles(&mut pages);
    pages
}

/// Gives every page a title of its own: a page whose title another page
/// has takes its id after the title.
fn distinct_titles(pages: &mut [Page]) {
    let mut seen = BTreeSet::new();
    let mut repeated = BTreeSet::new();
    for page in pages.iter() {
        if !seen.insert(page.title.clone()) {
            repeated.insert(page.title.clone());
        }
    }
    for page in pages
        .iter_mut()
        .filter(|page| repeated.contains(&page.title))
    {
        page.title = format!("{} ({})", page.title, page.id);
    }
}

/// The catalog: every record, grouped by entity type.
fn catalog(model: &Model<'_>, title: &str, others: &[(String, String)]) -> Page {
    let mut blocks = Vec::new();
    for entity_type in model.types() {
        let rows = model.of_type(entity_type).into_iter().map(|record| {
            vec![
                text(&record.notation),
                doc::link(doc::record_id(&record.key), &record.name),
                text(record.status.as_str()),
            ]
        });
        blocks.push(Block::Heading(entity_type.to_owned()));
        blocks.push(Block::Table(Table {
            head: vec![text("Notation"), text("Name"), text("Status")],
            rows: rows.collect(),
            lead: false,
        }));
    }
    let entries = others.iter().map(|(id, title)| Entry {
        line: doc::link(id, title),
        children: Vec::new(),
    });
    blocks.push(Block::Heading("More pages".to_owned()));
    blocks.push(Block::List(entries.collect()));
    Page {
        id: doc::CATALOG.to_owned(),
        title: title.to_owned(),
        record: None,
        blocks,
    }
}

/// A value of an attribute as text, or nothing for a value that is null or
/// empty.
fn shown(value: &Value) -> Option<String> {
    match value {
        Value::Null => None,
        Value::String(text) => Some(text.clone()).filter(|text| !text.is_empty()),
        Value::Array(items) => {
            let parts: Vec<String> = items.iter().filter_map(shown).collect();
            Some(parts.join("; ")).filter(|text| !text.is_empty())
        },
        Value::Object(members) if members.is_empty() => None,
        other => Some(other.to_string()),
    }
}

/// A heading and a list of links to records, or nothing for no records.
fn linked(heading: &str, lines: Vec<Line>) -> Vec<Block> {
    if lines.is_empty() {
        return Vec::new();
    }
    let entries = lines
        .into_iter()
        .map(|line| Entry {
            line,
            children: Vec::new(),
        })
        .collect();
    vec![Block::Heading(heading.to_owned()), Block::List(entries)]
}

/// The rows that head a record's page.
fn identity(model: &Model<'_>, record: &IndexRecord) -> Table {
    let mut rows = vec![
        ("Name".to_owned(), text(&record.name)),
        ("Notation".to_owned(), text(&record.notation)),
        ("Type".to_owned(), text(&record.entity_type)),
        ("Status".to_owned(), text(record.status.as_str())),
    ];
    if !record.earlier_notations.is_empty() {
        rows.push((
            "Earlier notations".to_owned(),
            text(record.earlier_notations.join(", ")),
        ));
    }
    if model.has_hierarchy(&record.entity_type) {
        let parent = record
            .parent
            .as_deref()
            .map_or_else(|| text("None"), |key| model.link(key));
        rows.push(("Parent".to_owned(), parent));
    }
    Table::fields(rows)
}

/// A record's contract attributes that have a value, in the contract's
/// order.
fn attributes(model: &Model<'_>, record: &IndexRecord) -> Vec<Block> {
    let contract = model
        .index
        .types
        .get(&record.entity_type)
        .map(|shape| shape.contract.as_slice());
    let rows: Vec<(String, Line)> = contract
        .unwrap_or_default()
        .iter()
        .filter_map(|name| Some((name.clone(), text(shown(record.attributes.get(name)?)?))))
        .collect();
    if rows.is_empty() {
        return Vec::new();
    }
    vec![
        Block::Heading("Attributes".to_owned()),
        Block::Table(Table::fields(rows)),
    ]
}

/// A record's relationships, as lists of links: what it binds, what binds
/// it, and its other relationships.
fn relationships(model: &Model<'_>, record: &IndexRecord) -> Vec<Block> {
    let key = record.key.as_str();
    let noted = |other: &str, note: String| {
        let mut line = model.link(other);
        line.extend(text(format!(" ({note})")));
        line
    };
    let (mut binds, mut bound_by, mut other) = (Vec::new(), Vec::new(), Vec::new());
    for relationship in &model.index.relationships {
        let rel_type = relationship.rel_type.as_str();
        match (relationship.from == key, relationship.binding) {
            (true, true) => binds.push(noted(&relationship.to, rel_type.to_owned())),
            (true, false) => other.push(noted(&relationship.to, format!("{rel_type}, outgoing"))),
            (false, _) => {},
        }
        match (relationship.to == key, relationship.binding) {
            (true, true) => bound_by.push(noted(&relationship.from, rel_type.to_owned())),
            (true, false) => other.push(noted(&relationship.from, format!("{rel_type}, incoming"))),
            (false, _) => {},
        }
    }
    let mut blocks = linked("Binds", binds);
    blocks.extend(linked("Bound by", bound_by));
    blocks.extend(linked("Other relationships", other));
    blocks
}

/// The page of one record.
fn record_page(model: &Model<'_>, record: &IndexRecord) -> Page {
    let mut blocks = vec![Block::Table(identity(model, record))];
    blocks.extend(attributes(model, record));
    if model.has_hierarchy(&record.entity_type) {
        let children = model
            .children(&record.key)
            .iter()
            .map(|child| model.link_with_status(child));
        blocks.extend(linked("Children", children.collect()));
    }
    let successors = record.successors.iter().map(|key| model.link(key));
    blocks.extend(linked("Successors", successors.collect()));
    blocks.extend(relationships(model, record));
    Page {
        id: doc::record_id(&record.key),
        title: label(record),
        record: Some(RecordRef {
            key: record.key.clone(),
            entity_type: record.entity_type.clone(),
            notation: record.notation.clone(),
            status: record.status.as_str(),
        }),
        blocks,
    }
}

/// A record and the records under it, as one entry of a nested list. A
/// record already placed is not placed again, so a loop of parents ends.
fn branch<'a>(
    model: &Model<'a>,
    record: &'a IndexRecord,
    placed: &mut BTreeSet<&'a str>,
) -> Option<Entry> {
    if !placed.insert(record.key.as_str()) {
        return None;
    }
    let below = model.children(&record.key).iter();
    let children = below
        .filter_map(|child| branch(model, child, placed))
        .collect();
    Some(Entry {
        line: model.link_with_status(record),
        children,
    })
}

/// The map of one entity type: its whole tree, roots first.
fn map(model: &Model<'_>, entity_type: &str, title: &str) -> Page {
    let records = model.of_type(entity_type);
    let mut placed = BTreeSet::new();
    let is_root = |record: &&&IndexRecord| {
        record
            .parent
            .as_deref()
            .and_then(|key| model.record(key))
            .is_none()
    };
    let mut entries: Vec<Entry> = records
        .iter()
        .filter(is_root)
        .filter_map(|record| branch(model, record, &mut placed))
        .collect();
    // A record whose parents form a loop has no root above it.
    entries.extend(
        records
            .iter()
            .filter_map(|record| branch(model, record, &mut placed)),
    );
    let blocks = if entries.is_empty() {
        vec![Block::Paragraph(text(
            "The release holds no record of this type.",
        ))]
    } else {
        vec![Block::List(entries)]
    };
    Page {
        id: doc::map_id(entity_type),
        title: format!("{title}: map of {entity_type}"),
        record: None,
        blocks,
    }
}

/// The cross table of one relationship type: a row for each record a
/// relationship starts at, a column for each record one ends at.
fn cross_table(model: &Model<'_>, rel_type: &str, title: &str) -> Page {
    let pairs: BTreeSet<(&str, &str)> = model
        .index
        .relationships
        .iter()
        .filter(|relationship| relationship.rel_type == rel_type)
        .map(|relationship| (relationship.from.as_str(), relationship.to.as_str()))
        .collect();
    let from = model.sorted(pairs.iter().map(|(from, _)| *from));
    let to = model.sorted(pairs.iter().map(|(_, to)| *to));
    let mut head = vec![text("")];
    head.extend(
        to.iter()
            .map(|record| doc::link(doc::record_id(&record.key), &record.notation)),
    );
    let row = |start: &&IndexRecord| {
        let mut cells = vec![model.link(&start.key)];
        let mark = |end: &&IndexRecord| {
            if pairs.contains(&(start.key.as_str(), end.key.as_str())) {
                "x"
            } else {
                ""
            }
        };
        cells.extend(to.iter().map(|end| text(mark(end))));
        cells
    };
    let about = format!(
        "Each row is a record a {rel_type} relationship starts at, and each column a record one ends at. An x marks a relationship."
    );
    let columns = to.iter().map(|record| Entry {
        line: model.link(&record.key),
        children: Vec::new(),
    });
    let blocks = vec![
        Block::Paragraph(text(about)),
        Block::Table(Table {
            head,
            rows: from.iter().map(row).collect(),
            lead: true,
        }),
        Block::Heading("Columns".to_owned()),
        Block::List(columns.collect()),
    ];
    Page {
        id: doc::relationships_id(rel_type),
        title: format!("{title}: {rel_type} relationships"),
        record: None,
        blocks,
    }
}

/// A member of the change list as text; `none` for null or absent.
fn member(value: &Value, name: &str) -> String {
    value
        .get(name)
        .and_then(shown)
        .unwrap_or_else(|| "none".to_owned())
}

/// The change list, from `changes.json`.
fn change_list(changes: &Value, title: &str) -> Page {
    let facts = Table::fields(vec![
        ("Version".to_owned(), text(member(changes, "version"))),
        (
            "Previous version".to_owned(),
            text(member(changes, "previousVersion")),
        ),
        ("Level".to_owned(), text(member(changes, "level"))),
    ]);
    let listed = changes
        .get("changes")
        .and_then(Value::as_array)
        .map(Vec::as_slice)
        .unwrap_or_default();
    let cell =
        |change: &Value, name: &str| text(change.get(name).and_then(shown).unwrap_or_default());
    let rows: Vec<Vec<Line>> = listed
        .iter()
        .map(|change| {
            ["kind", "level", "summary", "consumers"]
                .map(|name| cell(change, name))
                .to_vec()
        })
        .collect();
    let table = if rows.is_empty() {
        Block::Paragraph(text("The release lists no changes."))
    } else {
        let head = ["Kind", "Level", "Summary", "Consumers"].map(text).to_vec();
        Block::Table(Table {
            head,
            rows,
            lead: false,
        })
    };
    let blocks = vec![
        Block::Table(facts),
        Block::Heading("Changes".to_owned()),
        table,
    ];
    Page {
        id: doc::CHANGES.to_owned(),
        title: format!("{title}: changes"),
        record: None,
        blocks,
    }
}
