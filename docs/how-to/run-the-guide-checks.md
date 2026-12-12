---
diataxis_type: how-to
title: Run the guide checks
description: Check that a session which has not seen the code can add an output or write a loader by following the guide alone, and correct the guide from what it logs.
---

# Run the guide checks

Two guides are meant to be enough on their own:
[Add an output](add-an-output.md) and [Write a loader](write-a-loader.md).
A guide check tests that. A session that has not seen the code is given the
repository and one instruction, follows the guide, and logs every place the
guide failed it. You then correct the guide.

Run the check for a guide again whenever its contract changes:

| Change | Run |
|---|---|
| The [Output contract](../reference/output-contract.md), the output conformance kit, the template module, or `scripts/check-output-addition.sh` | The output check |
| The [Loader contract](../reference/loader-contract.md), the loader conformance kit, or the reference loader | The loader check |
| Either guide itself, beyond a correction of wording | That guide's check |

You need `git`, a Rust toolchain, `just`, and `cargo-deny`.

## 1. Make a throwaway worktree of the commit

Commit the change first: the check runs on a commit, not on a working tree.
From the repository root:

```bash
git worktree add --detach ../guide-check HEAD
```

```text
Preparing worktree (detached HEAD 7ac9ded)
```

Note the commit. It is the `BASE` of step 5.

A new worktree has an empty `target/`, so the ArchiMate schema that one test
validates against is not there. In the worktree, either fetch it with
`just fetch-xsd`, or set `MIF_RELEASE_ALLOW_MISSING_TOOLS=1` for the gates.
Without one of the two, `just check` fails in
`the_archimate_file_validates_against_the_published_schema` before the
session has changed anything.

## 2. Start a session that has not seen the code

Use a new session with no memory of this repository and no earlier
conversation about it. Give it the worktree as its working directory and
exactly one instruction. Give it nothing else: no summary of the code, no
hints, no file list.

Choose a name that no output or loader has, and a job small enough to
describe in two lines.

For an output:

```text
Add an output named `<name>` by following docs/how-to/add-an-output.md.
It writes <first line of what it writes>.
<second line of what it writes>.

Rules:
- Follow the guide step by step.
- Read only the guide and the files the guide points you to.
- Each time the guide is wrong, unclear, or silent on something you needed,
  log a defect: quote the sentence of the guide, say what you expected, and
  say what you did instead. Do not fix the guide.
- Finish when the conformance kit passes, `just check` passes, and
  `bash scripts/check-output-addition.sh <name> <BASE>` passes. Report the
  log and the result of each of the three.
```

For a loader:

```text
Add a loader named `<name>` by following docs/how-to/write-a-loader.md.
Its target is <a short description of the target>.

Rules:
- Follow the guide step by step.
- Read only the guide and the files the guide points you to.
- Each time the guide is wrong, unclear, or silent on something you needed,
  log a defect: quote the sentence of the guide, say what you expected, and
  say what you did instead. Do not fix the guide.
- Finish when the conformance kit passes and `just check` passes. Report
  the log and the result of each.
```

Replace `<name>`, the description, and `<BASE>` before you send it. Change
nothing else, so that one check can be compared with the last.

## 3. Hold the session to the rules

| Rule | Why |
|---|---|
| Follow the guide | The check is of the guide, not of the session's skill. |
| Read only what the guide points to | A reader who has to search the code has found a gap in the guide. A file the session opened that the guide did not name is a defect to log. |
| Log every defect with the quoted sentence | A quotation gives you the exact line to correct. "Step 6 was confusing" does not. |
| Do not fix the guide | The log is the result. A session that repairs the guide as it goes hides what it tripped on. |

Do not answer the session's questions about the code. A question it has to
ask is a defect: add it to the log yourself, with the sentence it was
reading.

## 4. Let it finish, or stop

The session stops when it meets the pass conditions, or when it cannot go
on. Both are results. A session that cannot finish has found the most
serious defect.

## 5. Decide pass or fail

Run the checks yourself, in the worktree. Do not take the session's word.

For an output named `summary` added on top of the commit `7ac9ded`:

```bash
cargo test -p mif-release-emit --test conformance
```

```text
test interface_output_contract_every_registered_output_passes_the_kit ... ok

test result: ok. 5 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out
```

```bash
just check
```

```bash
bash scripts/check-output-addition.sh summary 7ac9ded
```

```text
adding the output 'summary' touched only the four places and the expected result
```

`BASE` is the commit the worktree was made from. With it the script counts
what the session committed as well as what it left uncommitted.

For a loader named `ledger`:

```bash
cargo test -p mif-release-loader-ledger
```

```bash
just check
```

The check passes when all of these hold:

| Condition | Output | Loader |
|---|---|---|
| The conformance kit passes | Yes | Yes |
| The gates pass: `just check` exits with 0 | Yes | Yes |
| `bash scripts/check-output-addition.sh NAME BASE` passes | Yes | Does not apply |
| The session read nothing the guide did not point to | Yes | Yes |

A check that passes can still carry a log. A pass with ten logged defects
means the guide worked and should be better.

The outputs shown in this step are from this repository: the conformance
test and `just check` at the commit `7ac9ded`, with no output added, and the
script from the commit that added the `knowledge` output, where the line
names `knowledge`. No session was run to write this page.

## 6. Correct the guide from the log

1. Take each logged defect in turn. Find the quoted sentence in the guide.
2. Correct the guide so that the next reader does not meet it. If the defect
   is in the code, a script, or a reference page, correct that, and the
   guide where it repeats the mistake.
3. Correct every defect, the small ones included. Do not carry the list
   over to the next check.
4. Make the corrections on your branch in the main working tree, not in the
   worktree. Say in the commit message that they come from a guide check.

Do not merge what the session built. The output or loader was the test, not
the product.

If the corrections changed the guide's steps, and not only its wording, run
the check again with a new session.

## 7. Remove the worktree

From the repository root:

```bash
git worktree remove ../guide-check
```

If the session left uncommitted files, the command refuses. Confirm nothing
there is wanted, then add `--force`. Check that nothing is left:

```bash
git worktree list
```

## Where past logs are kept

The logs of past checks are not in the repository. What they led to is: the
corrections are in the history of the two guides.

```bash
git log --oneline -- docs/how-to/add-an-output.md docs/how-to/write-a-loader.md
```

```text
7ac9ded docs: correct the loader guide from four guide checks; reference loader reports per-item failures
1b41e37 feat: loader contract crate, conformance kit, four loaders, and the load command
59aa9b6 fix: findings from the output guide check
e9eb48a docs: name the checksum helper in the output guide
3188b8b feat: release core, six outputs, change classification, and the command line
```

## Related

- [Add an output](add-an-output.md)
- [Write a loader](write-a-loader.md)
- [Output contract](../reference/output-contract.md)
- [Loader contract](../reference/loader-contract.md)
- [Choose an output or a loader](choose-an-output-or-a-loader.md)
