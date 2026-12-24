---
title: "User Defaults in the XDG Configuration Folder"
description: "A user may set defaults for four options in $XDG_CONFIG_HOME/mif-release/config.toml. The command line comes before the file, and the output names the settings a command used."
type: adr
category: architecture
tags:
  - adr
  - command-line
  - configuration
status: accepted
created: 2026-12-16
updated: 2026-12-24
author: zircote
project: mif-release
audience:
  - developers
  - architects
related:
  - ADR-001-seven-versioned-interfaces.md
---

# ADR-015: User Defaults in the XDG Configuration Folder

## Status

Accepted

## Context

### Background and Problem Statement

The MIF tools are to follow one rule for a user's files: defaults in the XDG folders, overridden by a configuration file and then by the command line. `mif-release` kept nothing per user, so a user who always works on one MIF bundle named it in every command.

## Decision Drivers

### Primary Decision Drivers

1. **The same rule in every MIF tool.** A user's defaults are in the XDG folders, and a configuration file and then the command line come before them.
2. **The same source must give the same release on every machine.** Nothing a user keeps may change what a release holds.

### Secondary Decision Drivers

1. **A user names a MIF bundle once.** A user who always works on one MIF bundle should not name it in every command.

## Considered Options

### Option 1: No user settings

**Description**: No change. `mif-release` keeps nothing per user, and every command is given its options.

**Advantages**:

- Nothing hidden can change what a command reads.

**Disadvantages**:

- The tool then differs from the others.
- A user who always works on one MIF bundle names it in every command.

**Risk Assessment**:

- **Technical Risk**: Low. Nothing to build.
- **Schedule Risk**: Low.
- **Ecosystem Risk**: Medium. One MIF tool does not follow the rule the others follow.

### Option 2: Defaults for the options that say where the source is and how to print (chosen)

**Description**: A file in the XDG configuration folder sets the defaults of the options that say where the source is and how to print. No other option has a user default.

**Advantages**:

- Consistent with the other tools.
- A user names a MIF bundle once.

**Disadvantages**:

- A setting can change which source a command reads when none is named.

**Risk Assessment**:

- **Technical Risk**: Low. The file sets four defaults, and an unknown setting is an error.
- **Schedule Risk**: Low.
- **Ecosystem Risk**: Low. A pipeline passes its options or sets `XDG_CONFIG_HOME`, and the output names the settings a command used.

## Decision

`$XDG_CONFIG_HOME/mif-release/config.toml` sets the defaults of `--format`, `--source`, `--profile`, and `--consumers`. The command definitions mark them with `userDefault`. The version, where a release is written, what it is compared with, and where it is loaded are not settings. An unknown setting is an error. `check`, `diff`, and `build` name the settings they used in their output.

## Consequences

### Positive

- A user names a MIF bundle once.
- `--help` shows the defaults in effect.

### Negative

- A command without `--source` may read another folder than the current one. A pipeline passes its options or sets `XDG_CONFIG_HOME`.

### Neutral

- Without the file, nothing changes.

## Decision Outcome

Met when the test `interface_command_line_user_defaults_come_before_the_built_in_ones_only` holds the order of precedence and refuses every other setting.

## Related Decisions

- [ADR-001](ADR-001-seven-versioned-interfaces.md) - the command line is a versioned interface; this is version 0.2.0 of it.

## Links

- [Command line](../reference/command-line.md#user-defaults)
- [XDG Base Directory Specification](https://specifications.freedesktop.org/basedir-spec/latest/)

## More Information

- **Date:** 2026-12-16
- **Source:** The owner's decision on 2026-12-16.
- **Related ADRs:** 001

## Audit

### 2026-12-16

**Status:** Compliant

**Findings:**

| Finding | Files | Lines | Assessment |
|---------|-------|-------|------------|
| Only the marked options have user defaults | `crates/mif-release-cli/src/settings.rs`, `crates/mif-release-core/schemas/cli-commands.json` | - | compliant |

**Summary:** The command line reads user defaults for the four marked options only, and refuses any other setting.

**Action Required:** None.

### 2026-12-24

**Status:** Compliant

**Findings:**

| Finding | Files | Lines | Assessment |
|---------|-------|-------|------------|
| Terminology: "vault" became "MIF bundle". The record moved from `docs/decisions/0015-*.md` to this file, references to other records took their three-digit numbers, and blank lines were added around lists. The owner approved the terminology and spacing changes on 2026-12-24 | `docs/adr/ADR-015-user-defaults-xdg.md` | - | wording and layout only |

**Summary:** The decision is unchanged. Only the record's wording, name, and layout changed, to follow the organization's style guide. The status is carried over from the entry of 2026-12-16.

**Action Required:** None.
