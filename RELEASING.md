# Releasing

## Release verification

The [oracle workflow](https://github.com/moradology/cmaps/actions/workflows/oracle.yml) replays recorded rio-tiler 9.4.14 and
color-operations 0.4.0 outputs against the crate. Before a release, run it manually on
the candidate commit. Its **Verify release candidate** job must pass on that commit and
its `v*` tag. The job runs `cargo publish --dry-run` and does not publish.
