---
diataxis_type: explanation
title: One master, one direction
description: Why the MIF bundle is the only place a record is edited, why data flows from it to each consuming system and never back, and what that costs.
---

# One master, one direction

`mif-release` rests on one rule about where the truth is kept. The MIF bundle is
the master. A release is built from the MIF bundle, and a loader carries the
release outward to each system that uses it. Nothing flows back. This page
explains why the tool is built that way, what the rule costs, and what to do
when the rule is inconvenient.

## What the rule says

A record is edited in one place, the MIF bundle. The tool reads the MIF bundle and
never edits a record, the profile, or the registry. It keeps no state of its
own: the MIF bundle, the releases, and each target hold all of it.

A release is a copy with a number. Once built it is not changed; a correction
is a new release. Consumers and loaders read the release and never the MIF bundle.

A loader writes to its target and to nothing else. It creates and updates.
It marks retired what the release retires. It has no delete. When the target
holds something the release does not, the loader's `drift` reports the item
as `unexpected` and leaves it alone. When an item in the target differs from
the release, `drift` reports it as `changed`, and the next `apply` writes the
release's version over it. The loader does not try to decide which side is
right, because that question has already been answered: the release is.

## Why one place to correct

Suppose a definition is wrong. If the handbook pages, the policy data, and
the planning workbook could each be corrected where they stand, the same
mistake would need three fixes, made by three people, at three times. Until
the last one landed, the systems would disagree, and nothing would say which
of them was current.

With one master the fix is made once. The next release carries it to every
target, and every target ends up holding the same text under the same
version number. The owner of a record knows where to go. The owner of a
consuming system knows that what they hold was not written by them and is
not theirs to repair.

## Why it makes a release reproducible

The same source commit, the same profile, and the same version of the tool
give the same bytes. That holds only because nothing else feeds a release.
If a target could push edits back, a release would depend on what each
target happened to hold on the day, and building it twice could give two
answers.

Reproducibility is what makes a release checkable. `verify` needs only the
release directory and the binary. Anyone can build the release again from
the commit its manifest names and compare.

## Why it makes a target auditable

Each loader records the release version in its target. Because nothing else
writes there on the tool's behalf, the question "what does this system
hold?" has a short answer: release 0.2.0, or release 0.2.0 with these
differences. `drift` gives that answer without changing anything.

The ban on deleting belongs to the same reasoning. A consuming system may
hold references to a record: a link to a page, a rule that names a key, a
row in someone's analysis. A record that is retired stays in every later
release with the status `retired`, and stays in the target marked retired.
What was once published can still be found and explained.

## What it costs

A fix made in a target does not last. Edit a file the `tables` loader wrote,
and `drift` reports it as `changed`; the next `apply` puts the release's file
back. Add a file of your own to that directory, and it stays, but every
`drift` reports it as `unexpected` until it is moved elsewhere.

A change takes a release to arrive. A typing mistake seen on a handbook page
cannot be fixed on the page. It is fixed in the MIF bundle, a release is built
and verified, and the loader runs.

A target cannot be richer than the release. If a consuming system needs an
attribute the release does not carry, it cannot add the attribute to its own
copy and keep it. The attribute has to enter the MIF bundle and the profile's
contract first.

## The alternatives, and why they were set aside

Two-way synchronization would let an edit in any system reach the others. It
needs a rule for conflicting edits and a way to map each target's shape back
to a record. Each loader would become a second editor of the MIF bundle, and a
target that merged its own edits with a release would match no release.
Letting each system keep local corrections is simpler and fails more
quietly: the copies drift apart, and no one can say which text is agreed.

One direction is a founding decision, recorded in
[decision 001](../adr/ADR-001-seven-versioned-interfaces.md). The loader
contract makes it a rule every loader is tested against.

## What to do instead of editing a target

Correct the record in the MIF bundle and release. If the change is urgent, build
a patch release; the version rules allow one for any correction that alters
no contract attribute.

If you do not own the record, tell the role that does. The consumer registry
names an owner for every consuming system, so the owner of a target is
already known to the people who release.

If a target needs something of its own, such as notes, local annotations, or
a derived column, keep it beside what the loader writes and not inside it.
Match it to the release by permanent key, so that it survives a rename.

## Related

- [Loader contract](../reference/loader-contract.md): the rules every loader follows, `never-deletes` among them
- [Release format](../reference/release-format.md): what a release holds and why it never changes
- [Source contract](../reference/source-contract.md): what the tool does and does not do to a MIF bundle
- [Permanent key and notation](permanent-key-and-notation.md): how a target's own data stays matched to a record
- [Decision 001](../adr/ADR-001-seven-versioned-interfaces.md): the founding decisions
