---
diataxis_type: explanation
title: How change levels are decided
description: How diff turns two releases into a level and a lowest next version, and why the rules say what they say.
---

# How change levels are decided

`diff` compares the MIF bundle with the previous release and answers three
questions: what changed, how much it matters, and to whom. The second answer
is a level, which sets the lowest version the next release may take. This
page gives the reasoning; [Version rules](../reference/version-rules.md)
lists the rules.

## A level is a message to consumers

Patch says nothing you rely on has changed. Minor says something you may
rely on has changed, and you can keep working. Major says something you rely
on may be gone. The level is computed and not chosen, because a person
choosing a number tends to choose the smaller one. `build` refuses a version
lower than `diff` computes. A higher one is allowed; the rules set a floor.
The level of a release is the highest level among its changes: ten
corrections and one retirement make a major release.

Every release carries an index: each type's contract, every record with its
status, parent, and contract attributes, every relationship, and the
outputs. `diff` builds the same index from the MIF bundle and compares the two on
the permanent key, so the question is about meaning and not file layout.

## Where the lines fall

A change that touches no contract attribute is a `correction`, at the patch
level. The contract is the list of attributes a profile promises to
consumers, so a spelling fix in a record's body text breaks no promise.

A change with the record still in use is minor: a record added, renamed,
redefined, or moved, a status changed, a binding added or removed. A change
that takes something away is major: a record retired, split, or merged; an
attribute dropped from a contract; an output dropped or reshaped.

## Why retiring is breaking and renaming is not

After a rename the record is there, under the same permanent key, bound by
the same constraints. A consumer that matched on the key finds it. The
change list names the consumers that list the attribute, and nothing they
built stops working.

After a retirement the record is still in the release, marked `retired`, but
it is no longer in use. A policy check that tested designs against a retired
constraint now tests against nothing. The record is kept so that it can
still be found; its meaning to a consumer is withdrawn. A split or a merge
is a retirement with successors named, and is major for the same reason: the
consumer has to decide which successor its references now mean.

## When a consumer raises the level

The default levels describe the general case. In the consumer registry a
consumer can say that a check of its own rests on the value of an attribute,
or on which records a relationship binds. A change to that value or binding
is then major, and names the consumer.

In the fixture, `policy-checks` lists the `hardness` of a constraint under
`values`. Softening the crew rest constraint from hard to firm is
`strength-changed`, minor by default. For this registry it is major: a
pipeline that blocked on that constraint would stop blocking. In the same
way, a status change that takes a record out of the statuses a consumer
takes is, for that consumer, a removal.

A consumer is named only for what its entry depends on, because a notice
that is usually irrelevant stops being read. A profile can raise the level
of a kind for its whole MIF bundle. Neither a profile nor a registry can lower
one: a promise the owner could weaken in a file would not be a promise.

## Corrections are what is left over

A record's index entry carries a checksum of its whole projection. If the
checksum differs and no other change accounts for the record, the record has
one `correction`. A record that was moved, and whose body text was tidied in
the same edit, is reported once, as `moved`.

## Renaming a contract attribute, and the limit of detecting it

When a profile renames an attribute in a type's contract, the two indexes
show one attribute gone and another arrived. Read literally that is a
removal. The classifier looks further: if an attribute that entered the
contract holds, on every record of the type, the value the departed one
held, it reports `contract-attribute-renamed` and states both names. Both
kinds are major, since a consumer reading the old name finds nothing either
way. The gain is in the message: "renamed to X" tells a consumer what to do.

The detection is a heuristic. It needs at least one record that holds a
value. It cannot tell a rename from two attributes that hold equal values on
every record, one dropped and one added in the same release. And if the
values were edited in the release that renames the attribute, it sees a
removal.

## Refusals are not a fourth level

Three edits are refused at every version: a permanent key changed, a key
reused for another record, and a record removed from the MIF bundle. The scale
measures how much a consumer must adapt, and these cannot be adapted to.
`diff` lists them beside every other change; `build` stops.

## Why a major change raises the minor number below 1.0

From 1.0 on, the three levels map to the three numbers. Below 1.0, a major
change raises the minor number: after 0.6.2, a breaking change gives 0.7.0.
A model below 1.0 is still in development. If every retirement forced the
major number up, the number would climb with ordinary work and say nothing
about maturity. This rule keeps 1.0 for the day the owner declares it stable.
The change list still gives the level as `major` and marks the release
`breaking`. The cost is that below 1.0 the number alone cannot tell a minor
change from a major one. A consumer who needs to know reads the change list.

## Related

- [Version rules](../reference/version-rules.md): every kind, level, and refusal, in tables
- [Consumer registry](../reference/consumer-registry.md): how a change is matched to consumers
- [Permanent key and notation](permanent-key-and-notation.md): why the key cannot change
- [Decision 010](../adr/ADR-010-change-classification-rules.md): renames, corrections, and consumers
