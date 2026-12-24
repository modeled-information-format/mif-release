## Summary

<!-- What this pull request changes, and why. -->

## Related issues

<!-- Fixes #123, relates to #456 -->

## Type of change

- [ ] Bug fix
- [ ] New feature
- [ ] Breaking change
- [ ] Interface change (a schema, its reference page, and its version in `interfaces.json`)
- [ ] Documentation
- [ ] Refactoring, tests, or maintenance

## Testing

<!-- What you ran, and what you checked by hand. -->

```bash
just check
```

## Checklist

- [ ] `just check` passes: formatting, clippy, tests, documentation build, `cargo deny`, and the content scan
- [ ] New behavior has a test, and the page that describes it changes in this pull request
- [ ] An interface change updates the schema, the reference page, the version in `interfaces.json`, and the tests together
- [ ] No content from a real MIF bundle, and no credentials
- [ ] No `unwrap`, `expect`, or `panic!` in library code; every new public item has a doc comment
- [ ] A change a user will notice has an entry under `Unreleased` in `CHANGELOG.md`
- [ ] A change to `docs/` or `site/` builds (`cd site && npm ci && npm run build && npm run check-links`)
- [ ] A changed workflow passes `actionlint`, and every `uses:` is pinned to a full commit SHA
- [ ] Commits follow Conventional Commits
