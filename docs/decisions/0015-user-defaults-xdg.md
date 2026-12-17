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
updated: 2026-12-16
author: zircote
project: mif-release
audience:
  - developers
  - architects
related:
  - 0001-seven-versioned-interfaces.md
---

# ADR-0015: User Defaults in the XDG Configuration Folder

## Status

Accepted

## Context

### Background and Problem Statement

The MIF tools are to follow one rule for a user's files: defaults in the XDG folders, overridden by a configuration file and then by the command line. `mif-release` kept nothing per user, so a user who always works on one vault named it in every command.

## Decision Drivers

- The same rule in every MIF tool.
- The same source must give the same release on every machine.

## Considered Options

### Option 1: No user settings

Nothing hidden can change what a command reads. The tool then differs from the others.

### Option 2: Defaults for the options that say where the source is and how to print (chosen)

Consistent with the other tools. A setting can change which source a command reads when none is named.

## Decision

`$XDG_CONFIG_HOME/mif-release/config.toml` sets the defaults of `--format`, `--source`, `--profile`, and `--consumers`. The command definitions mark them with `userDefault`. The version, where a release is written, what it is compared with, and where it is loaded are not settings. An unknown setting is an error. `check`, `diff`, and `build` name the settings they used in their output.

## Consequences

### Positive

- A user names a vault once.
- `--help` shows the defaults in effect.

### Negative

- A command without `--source` may read another folder than the current one. A pipeline passes its options or sets `XDG_CONFIG_HOME`.

### Neutral

- Without the file, nothing changes.

## Decision Outcome

Met when the test `interface_command_line_user_defaults_come_before_the_built_in_ones_only` holds the order of precedence and refuses every other setting.

## Related Decisions

- [ADR-0001](0001-seven-versioned-interfaces.md) - the command line is a versioned interface; this is version 0.2.0 of it.

## Links

- [Command line](../reference/command-line.md#user-defaults)
- [XDG Base Directory Specification](https://specifications.freedesktop.org/basedir-spec/latest/)

## More Information

- **Date:** 2026-12-16
- **Source:** The owner's decision on 2026-12-16.
- **Related ADRs:** 0001

## Audit

### 2026-12-16

**Status:** Compliant

**Findings:**

| Finding | Files | Lines | Assessment |
|---------|-------|-------|------------|
| Only the marked options have user defaults | `crates/mif-release-cli/src/settings.rs`, `crates/mif-release-core/schemas/cli-commands.json` | - | compliant |

**Action Required:** None.
