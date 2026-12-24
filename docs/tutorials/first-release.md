---
diataxis_type: tutorial
title: Build and verify a first release
description: A first lesson. Build mif-release from source, release the fixture MIF bundle, verify the release, make one change, release again, and load the result into a directory.
---

# Build and verify a first release

In this tutorial you build two releases of a small MIF bundle and carry the second
one to a directory. The MIF bundle is the invented fixture that ships with the
repository: nine capabilities and five constraints of an imaginary ferry
harbour.

You need a checkout of the `mif-release` repository, Rust 1.95 or later, and
git with your name and email set. Type each command as shown. After each one,
compare what you see with the output printed here.

Checksums, commit identifiers, and dates will differ on your machine. They
depend on the moment you make your commits. Everything else should match.

## 1. Build the binary

From the root of your `mif-release` checkout:

```console
$ cargo build -p mif-release-cli
    Finished `dev` profile [unoptimized + debuginfo] target(s) in 0.03s
```

The first build compiles every crate and prints a line for each. It ends with
the `Finished` line.

Put the binary on your path for this terminal session, and check that it runs:

```console
$ export PATH="$PWD/target/debug:$PATH"
$ mif-release --version
mif-release 0.4.0
```

## 2. Copy the fixture MIF bundle

Still in the root of the checkout, make a directory to work in and copy the
MIF bundle into it:

```console
$ mkdir ~/mif-release-tutorial
$ cp -R fixtures/vault ~/mif-release-tutorial/bundle
$ cd ~/mif-release-tutorial
$ ls bundle
consumers.yaml
ontologies
records
release-profile.yaml
```

Every command from here on is run in `~/mif-release-tutorial`.

## 3. Make the MIF bundle a git repository

A release names the commit it was built from, so the MIF bundle needs one:

```console
$ git -C bundle init -q
$ git -C bundle add -A
$ git -C bundle commit -q -m "The fixture bundle"
$ git -C bundle log --oneline
a44849e The fixture bundle
```

Your commit identifier will be different.

## 4. Check the MIF bundle

```console
$ mif-release check --source bundle
check ok: profile enterprise-architecture
  9 business-capability
  5 constraint
```

`check ok` means the profile, the consumer registry, and all fourteen records
are fit to release.

## 5. Build release 0.1.0

```console
$ mif-release build --source bundle --version 0.1.0 --out releases/0.1.0
built 0.1.0 in releases/0.1.0: 48 files, manifest sha256 8cacc465dcfd31e6784bb8297694453d6d42aac8519d607c13e6d85970911f22
```

You have a release. Your checksum will be different.

## 6. Look inside the release

<!-- markdownlint-disable MD010 MD014 -->

```console
$ ls releases/0.1.0
CHANGES.md	graph		manifest.json	tables
archimate	index.json	policy		vocab
changes.json	knowledge	schema
```

<!-- markdownlint-enable MD010 MD014 -->

Four files at the root describe the release. Each directory is one output.

The manifest states what the release is:

```console
$ head -n 8 releases/0.1.0/manifest.json
{
  "formatVersion": "0.2.0",
  "release": {
    "version": "0.1.0",
    "previousVersion": null,
    "date": "2026-12-12T15:31:35Z",
    "sourceCommit": "a44849ed9bb171cebf3a159569fb1efc622e66e4"
  },
```

`sourceCommit` is the commit you made in step 3, and `date` is its date.

The change list for people says this is the first release:

```console
$ cat releases/0.1.0/CHANGES.md
# Changes in 0.1.0

This is the first release.
```

Now look at one output. The `tables` output holds a table for each type:

```console
$ head -n 3 releases/0.1.0/tables/business-capability.csv
key,notation,name,level,parent,definition,outcome,tier,status
12132760-98b9-5625-a402-9727301f6e95,PS.1,Ticket Sales,2,8d0fcc26-f377-5435-b372-59bc98cbc609,Sell tickets for crossings at the quay and in advance.,Each passenger holds a valid ticket before boarding.,core,accepted
2fb1765f-ff29-5858-873c-0e50e30c1bab,HM.2,Tide Signalling,2,5b7e9466-c2bb-5124-bba7-670de95a2b21,Show the state of the tide to approaching vessels.,Masters know the depth at the harbour mouth before they enter.,enabling,proposed
```

The first column, `key`, is the record's permanent key. Notice the key of
Ticket Sales, which begins `12132760`. You will see it again.

## 7. Verify the release

```console
$ mif-release verify releases/0.1.0
verify ok: release 0.1.0, manifest sha256 8cacc465dcfd31e6784bb8297694453d6d42aac8519d607c13e6d85970911f22
  layout: ok
  checksums: ok
  archimate: ok
  graph: ok
  knowledge: ok
  policy: ok
  schema: ok
  tables: ok
  vocab: ok
```

`verify` read only the release directory. It did not look at the MIF bundle.

## 8. Damage a file and see `verify` fail

Keep a copy of one file, then add one byte to the original:

<!-- markdownlint-disable MD010 MD014 -->

```console
$ cp releases/0.1.0/policy/data.json data.json.keep
$ printf 'x' >> releases/0.1.0/policy/data.json
```

<!-- markdownlint-enable MD010 MD014 -->

Verify again:

```console
$ mif-release verify releases/0.1.0
verify FAILED: release 0.1.0, manifest sha256 8cacc465dcfd31e6784bb8297694453d6d42aac8519d607c13e6d85970911f22
  layout: ok
  checksums: FAILED
  - checksum mismatch: policy/data.json does not match the size and checksum in the manifest [policy/data.json]
  archimate: ok
  graph: ok
  knowledge: ok
  policy: FAILED
  - unreadable file: policy/data.json is not JSON: trailing characters at line 178 column 1 [policy/data.json]
  schema: ok
  tables: ok
  vocab: ok
$ echo $?
1
```

One added byte is found twice: the file no longer matches its checksum, and
the `policy` output can no longer read it. The exit code is 1.

Put the file back and verify once more:

```console
$ cp data.json.keep releases/0.1.0/policy/data.json
$ mif-release verify releases/0.1.0
verify ok: release 0.1.0, manifest sha256 8cacc465dcfd31e6784bb8297694453d6d42aac8519d607c13e6d85970911f22
  layout: ok
  checksums: ok
  archimate: ok
  graph: ok
  knowledge: ok
  policy: ok
  schema: ok
  tables: ok
  vocab: ok
```

## 9. Rename a record

Rename the capability Ticket Sales to Fare Sales in the MIF bundle, and commit:

<!-- markdownlint-disable MD010 MD014 -->

```console
$ sed -i.bak 's/Ticket Sales/Fare Sales/' bundle/records/capabilities/ticket-sales.md
$ rm bundle/records/capabilities/ticket-sales.md.bak
$ git -C bundle commit -q -am "Rename Ticket Sales to Fare Sales"
```

<!-- markdownlint-enable MD010 MD014 -->

## 10. See what changed

Compare the MIF bundle with the release you built:

```console
$ mif-release diff --source bundle --previous releases/0.1.0
compared with 0.1.0: level minor; lowest next version 0.2.0
  - renamed (minor): PS.1 Fare Sales: name changed from 'Ticket Sales' to 'Fare Sales'. Affects: crew-assistant, harbour-handbook.
```

`diff` found one change, a rename. It is a minor change, so the next release
is 0.2.0 at the lowest. It also names the two registered consumers that
depend on a capability's name.

## 11. Build release 0.2.0

```console
$ mif-release build --source bundle --previous releases/0.1.0 --version 0.2.0 --out releases/0.2.0
built 0.2.0 in releases/0.2.0: 48 files, manifest sha256 5608e1e62f93419b6ef585e591e3abaf537a9acd54d72d3aab7abd2f6ccbc221
```

Read its change list:

```console
$ cat releases/0.2.0/CHANGES.md
# Changes in 0.2.0

Compared with 0.1.0. Level: minor.

| Change | Level | What happened | Consumers affected |
|---|---|---|---|
| renamed | minor | PS.1 Fare Sales: name changed from 'Ticket Sales' to 'Fare Sales'. | crew-assistant, harbour-handbook |
```

The name changed. The permanent key did not:

```console
$ grep -c 12132760-98b9-5625-a402-9727301f6e95 releases/0.2.0/tables/business-capability.csv
1
```

Verify the new release:

```console
$ mif-release verify releases/0.2.0
verify ok: release 0.2.0, manifest sha256 5608e1e62f93419b6ef585e591e3abaf537a9acd54d72d3aab7abd2f6ccbc221
  layout: ok
  checksums: ok
  archimate: ok
  graph: ok
  knowledge: ok
  policy: ok
  schema: ok
  tables: ok
  vocab: ok
```

## 12. Load the release into a directory

A loader carries a release to a target. The `tables` loader copies the tables
into a directory. Write its configuration file, which names that directory:

<!-- markdownlint-disable MD010 MD014 -->

```console
$ printf 'directory: shared-tables\n' > tables.yaml
```

<!-- markdownlint-enable MD010 MD014 -->

Ask the loader what it would do:

```console
$ mif-release load tables plan --release releases/0.2.0 --config tables.yaml
plan for release 0.2.0 to shared-tables (holds none): 7 to create, 0 to update, 0 to retire, 0 unchanged
  create .mif-release.json
  create business-capability.csv
  create business-capability.json
  create constraint.csv
  create constraint.json
  create relationships.csv
  create relationships.json
```

`plan` wrote nothing. Now carry the plan out:

```console
$ mif-release load tables apply --release releases/0.2.0 --config tables.yaml
apply ok for release 0.2.0 to shared-tables: 7 created, 0 updated, 0 retired, 0 unchanged
  create .mif-release.json: done
  create business-capability.csv: done
  create business-capability.json: done
  create constraint.csv: done
  create constraint.json: done
  create relationships.csv: done
  create relationships.json: done
```

Finally, ask whether the directory still holds what the release holds:

```console
$ mif-release load tables drift --release releases/0.2.0 --config tables.yaml
drift for release 0.2.0 against shared-tables (holds 0.2.0): in sync
```

The directory holds release 0.2.0 and nothing differs.

## What you did

You built release 0.1.0 from a MIF bundle, looked inside it, and verified it. You
saw `verify` catch one added byte. You renamed a record, saw `diff` name the
change, its level, and the consumers it affects, and built release 0.2.0
with the change list inside. You carried that release to a directory with a
loader and confirmed the directory matches it.

## Related

- [Command line](../reference/command-line.md): every command and option
- [Release format](../reference/release-format.md): what each file of a release holds
- [Version rules](../reference/version-rules.md): why the rename made the next release 0.2.0
- [Exit codes](../reference/exit-codes.md): the code each command exits with
- [The tables loader](../reference/loaders/tables.md): the loader used in step 12
- [Permanent key and notation](../explanation/permanent-key-and-notation.md): why the key stayed the same through the rename
- [One master, one direction](../explanation/one-master-one-direction.md): why a release is loaded and never edited in place
