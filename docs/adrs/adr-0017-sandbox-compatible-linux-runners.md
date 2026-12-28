# Architectural decision record (ADR) 0017: Sandbox-compatible Linux runners

## Status

Accepted.

## Date

2026-12-28.

## Context and problem statement

The blocking CI and main coverage workflows run the real sandbox process suite.
The Linux witness in #297 launches `/usr/bin/env` through Birdcage and verifies
the command, environment, and parent process. A passing preflight or a test of
namespace mappings alone does not establish that this command starts.

The direct witness failed on the current Ubicloud CI runner with
`Operation not permitted` after the separate restoration case passed. A
previous diagnostic also failed on `ubuntu-latest`. On the `ubuntu-22.04`
hosted runner family, the witness and full coverage diagnostic passed. Runner
policies can change, so the real witness remains required.

## Decision drivers

- Run the complete process-level sandbox suite on a Linux host that supports
  Birdcage activation.
- Keep the direct command witness mandatory and unsuppressed.
- Preserve the complete lint, test, coverage, and baseline publication gates.
- Keep the baseline and compiler cache accessible to pull requests.
- Retain current permissions, timeout ceilings, and release runner policy.

## Decision

Use `ubuntu-22.04` for `ci.yml`'s `build-test` and the three
`coverage-main.yml` jobs: `coverage-upload`, `coverage-baseline`, and
`coverage-warmup`. Keeping the four jobs on the same hosted runner family keeps
CI and the cache publishers on the same store. Preserve all existing workflow
steps, coverage behaviour, permissions, and timeout values.

Keep the real `/usr/bin/env` process witness in the required test suite. A
Birdcage activation denial fails that witness. Do not treat preflight-only
coverage, skipping the process case, or a successful namespace probe as proof
that the loader and command execute.

Release jobs retain their event-based runner selection. This decision does not
route release builds or unrelated jobs.

## Consequences

- CI and the main coverage workflow execute the real process witness on the
  runner family where it passed.
- The measuring job still disables compiler caching. The warmup job seeds it.
- Runner labels select an image family and do not pin an immutable image
  revision. The direct witness continues to detect incompatible host changes.
- Existing coverage ratchets, publication boundaries, permissions, and timeout
  ceilings remain in force.

## Evidence

- PR #297 on Ubicloud failed the direct sandbox witness with `EPERM`.[^run]
- PR #301: the unchanged direct Birdcage test and namespace mapping diagnostic
  passed on `ubuntu-22.04`.
- PR #302: the full pinned coverage diagnostic passed on `ubuntu-22.04`.

[^run]: [PR #297 run 52317954181](https://github.com/leynos/weaver/actions/runs/52317954181)
