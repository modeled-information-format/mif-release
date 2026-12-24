---
diataxis_type: reference
title: The opa loader
description: The loader that packages the policy data of a release as an Open Policy Agent bundle in a directory.
---

# The `opa` loader

Loader version: 0.4.0

Packages the policy data of a release as an Open Policy Agent (OPA) bundle
and writes the OPA bundle file into a directory. The OPA bundle holds data and no
rules: the rules stay with whoever writes the checks. Serving the file to
OPA instances is the adopter's choice.

It reads the [`policy` output](../outputs/policy.md). The OPA bundle format is
decided in [ADR-007](../../adr/ADR-007-opa-bundle-format.md) and is
verified against OPA 1.23.0.

## Target and items

The target is one OPA bundle file in a directory. The OPA bundle is a snapshot
OPA bundle: a gzipped tar. Each item is one entry of the OPA bundle, identified by
its path within the OPA bundle.

| Item | Content |
|---|---|
| `.manifest` | A JSON object. `revision` is the release version. `roots` holds one entry, the path the data sits under, with forward slashes, such as `org/model`. `metadata` repeats the release version as `release` and gives the `profile` of the release: its name, version, and interface version. |
| `data.json` | `policy/data.json` of the release, byte for byte. |
| `.signatures.json` | Present only when the signing key is set. See [Signing](#signing). |

The root in `roots` is taken from `data.json` itself: the names of the
nested objects above the object that holds `release` and `records`. It is
the path the profile's `roots` option gave the policy output. OPA replaces
only the data under that root when it loads the OPA bundle.

`plan` compares each entry with the same entry of the OPA bundle file already in
the directory.

| Action | When |
|---|---|
| `create` | The directory holds no OPA bundle file, or the OPA bundle does not hold the entry. |
| `update` | The OPA bundle holds the entry and its bytes differ. |
| `unchanged` | The bytes are the same. |

`apply` writes the whole OPA bundle when any entry is to be created or updated.
It writes the OPA bundle under the name `.<file>.tmp` in the same directory and
then renames it, so a reader never sees half an OPA bundle. It touches nothing
else in the directory. When every entry is unchanged it writes nothing.

The same release always gives the same OPA bundle bytes. The entries are written
in the order `.manifest`, `data.json`, `.signatures.json`. Every tar header
has modification time 0, owner and group 0, mode 0644, and no user or group
name. The gzip header has modification time 0 and no file name.

An OPA bundle file that exists and cannot be read as a gzipped tar is a failure
with exit code 5. The loader does not overwrite it.

### Retired records

This loader has no record items, so it never plans a `retire`. The policy
output carries only the records whose status the profile lists under
`statuses`, by default `accepted` and `retiring`. A record the release
marks retired is therefore not in `data.json`, and it leaves the policy data
when the OPA bundle of that release is loaded. A rule matches a record on its
permanent key, so a rule that names a retired record finds nothing under
that key; write the rule to say what that means. To keep retired records in
the policy data, add `retired` to `statuses` in the profile; each record
then carries its `status`.

## Configuration

```yaml
directory: /srv/model/policy
file: bundle.tar.gz
```

| Field | Required | Meaning |
|---|---|---|
| `directory` | Yes | The directory to write the OPA bundle into. It is created if it does not exist. A relative path is taken from the directory the command is run in. |
| `file` | No | The name of the OPA bundle file within the directory. It holds no slash. The default is `bundle.tar.gz`. |

## Environment

| Variable | Required | Secret | Meaning |
|---|---|---|---|
| `MIF_RELEASE_OPA_SIGNING_KEY` | No | Yes | The key the OPA bundle is signed with. When it is not set, the OPA bundle is not signed. Its value is used only as the signing key and is written nowhere. |
| `MIF_RELEASE_OPA_SIGNING_KID` | No | No | A name for the signing key. It is written to the signature as the claim `keyid`. |

## Signing

When `MIF_RELEASE_OPA_SIGNING_KEY` is set, the OPA bundle holds
`.signatures.json` in OPA's format:

```json
{ "signatures": ["<JSON Web Token>"] }
```

The token is signed with HMAC SHA-256 (HS256), with the value of the
variable as the shared secret. This build supports HS256 only. It does not
sign with RS256, ES256, or any other algorithm, and it writes no `scope`,
`iat`, or `iss` claim.

The token's payload lists the other two entries:

```json
{
  "files": [
    { "name": ".manifest", "hash": "<hex>", "algorithm": "SHA-256" },
    { "name": "data.json", "hash": "<hex>", "algorithm": "SHA-256" }
  ],
  "keyid": "<the value of MIF_RELEASE_OPA_SIGNING_KID, when set>"
}
```

Each hash is computed as OPA computes it for a JSON file: not over the
file's bytes, but over the parsed value written with no white space, the
members of every object sorted by name, every number as the file wrote it,
and every string as Go's JSON encoder writes it with HTML escaping off.

The token is the same every time for the same release and key, so a signed
OPA bundle is also the same bytes every time.

To verify a signed OPA bundle with OPA:

```bash
opa build --bundle /srv/model/policy/bundle.tar.gz \
  --verification-key "$MIF_RELEASE_OPA_SIGNING_KEY" --signing-alg HS256 \
  --output /tmp/verified.tar.gz
```

`opa run` takes the same three flags. Both fail with
`failed to verify JWT signature` when the key is not the one the OPA bundle was
signed with, and refuse an OPA bundle with no `.signatures.json` when a
verification key is given. In OPA 1.23.0 `opa eval` has no verification
flags. With these command-line flags OPA 1.23.0 accepts the token whatever
the `keyid` claim says; the key decides.

When the key is set for one release and not for a later one, the later
OPA bundle is written without `.signatures.json`. When the key is removed and
the release is the same, nothing is written, and `drift` reports the
signatures entry as `unexpected`.

## Release version

The `revision` member of `.manifest` in the OPA bundle. OPA reports it as the
OPA bundle's revision, so a decision can name the release it was made against.
The same version is in the data, at `release.version` under the root.

## Drift

| Difference | Meaning |
|---|---|
| `missing` | The directory holds no OPA bundle file, or the OPA bundle lacks an entry the release gives. |
| `changed` | An entry of the OPA bundle differs from the release. |
| `unexpected` | The OPA bundle holds an entry the release does not give. It is reported and left alone until the next change rewrites the OPA bundle. |
| `version-mismatch` | The manifest's `revision` names another release. |

Other files in the directory are not the loader's and are not reported.

## Reading the data from a rule

The data sits under the root, so with the root `org/model` a rule reads
`data.org.model`. Records are keyed by permanent key. Match on the key: the
notation and the name are labels and change when a record moves or is
renamed.

<!-- markdownlint-disable MD010 -->

```rego
package example

import rego.v1

model := data.org.model

# input.capability is a permanent key.
known if model.records[input.capability]

deny contains message if {
	not known
	message := sprintf("%s is not a record in force in release %s", [input.capability, model.release.version])
}

deny contains message if {
	record := model.records[input.capability]
	record.status == "retiring"
	message := sprintf("%s (%s) is retiring", [record.name, record.notation])
}
```

<!-- markdownlint-enable MD010 -->

`model.bound[key]` lists the permanent keys of the records that bind the
record `key`, and `model.bindings` lists every binding. See
[the policy output](../outputs/policy.md).

## Pointing OPA at the OPA bundle

Evaluate a query against the OPA bundle and a rule file:

```bash
opa eval --bundle /srv/model/policy/bundle.tar.gz --data example.rego \
  --input input.json 'data.example.deny'
```

Run OPA as a server with the OPA bundle loaded:

```bash
opa run --server --bundle /srv/model/policy/bundle.tar.gz
```

Show the revision and the roots:

```bash
opa inspect /srv/model/policy/bundle.tar.gz
```

To have running OPA instances fetch the OPA bundle, serve the directory over
HTTP and name the file as an OPA bundle resource in OPA's configuration. Rules
loaded beside the OPA bundle must sit outside its root: the OPA bundle owns
everything under `roots`.
