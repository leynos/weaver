# Architectural decision record (ADR) 0015: Handler-local adapter ports for graph-slice

## Status

Accepted, 2026-12-08. The `observe graph-slice` handler isolates URI
resolution, filesystem reads, and backend provisioning behind two ports that
are private to the handler, keeping the slice policy testable without
infrastructure.

## Date

2026-12-08.

## Context and problem statement

The `observe graph-slice` handler interleaved policy with infrastructure.
`handle` parsed the request URI, resolved it to a path, read the file, and
reached the fused backend registry directly. Review of PR #106 identified this
as a domain-architecture concern: the slice policy could not be exercised
without a filesystem and a real backend, and `url` and `std::io` failures
entered the handler's control flow as dispatch errors.

Sibling observe handlers (`get-card`, `get-definition`) make the same direct
calls. A shared abstraction would need at least three consumers and a stable
error vocabulary; neither exists yet.

## Decision drivers

- Keep dependencies pointing from orchestration toward infrastructure.
- Make the slice policy testable with in-memory stubs.
- Leave sibling handlers and the router contract unchanged.
- Respect `weaverd`'s capability-based filesystem policy.

## Options considered

### Option A: Leave the handler as it was

Keep URI parsing, file reads, and backend access inline. This is the smallest
change, but it leaves the policy untestable without infrastructure and repeats
the concern raised in review.

### Option B: Introduce a shared dispatch port

Define one source port and one backend port for every observe handler. This
reduces duplication in principle, but forces `get-card` and `get-definition`
through an untested abstraction and fixes an error vocabulary before a second
consumer has expressed its needs.

### Option C: Handler-local ports

Define `SourceAdapter` and `BackendAdapter` inside `graph_slice`, with
`FileSourceAdapter` and `FusionBackendAdapter` as implementations. Keep the
public `handle` function as the router entry point and composition root.

## Decision

Use option C. `SourceAdapter::resolve_source` owns URI parsing, `file`-scheme
validation, workspace-boundary validation, path conversion, and the
capability-scoped read, returning `ResolvedSource` or `SourceError`.
`BackendAdapter::card_extractor` and `BackendAdapter::try_enrich_card` own
access to `FusionBackends<SemanticBackendProvider>`.
`From<SourceError> for DispatchError` converts client-attributable failures to
`DispatchError::InvalidArguments` at one boundary; a stale workspace binding
remains an internal fault. The ports isolate filesystem operations and
backend-registry access: the orchestration below `handle_with_adapters` names
neither `std::io`, `url`, nor `FusionBackends`, while the composition root
`handle` still accepts the response writer and the fused backend registry
because that is where the production adapters are constructed.

The ports are private to `graph_slice`. Promoting them to a shared dispatch
abstraction requires a second consumer.

`FileSourceAdapter` canonicalizes the target for the workspace-boundary check
and reads it through the retained `WorkspaceBoundary` capability. The
URI-derived path is kept for extraction and symbol identity, so an alias yields
the same `symbol_id` as `observe get-card`. Client-facing errors name only the
final path component.

## Consequences

- The slice policy is covered by stub-adapter tests with no filesystem or
  backend.
- Filesystem, URL, and backend-registry operations are confined to the adapter
  modules; the composition root only accepts the writer and registry as inputs.
- The daemon carries one deliberate handler-local exception rather than a
  half-adopted shared abstraction.
- A future observe handler that needs the same seam must revisit this decision
  and promote the ports together with a shared error vocabulary.

## References

- Issue #121: extract an adapter layer from the graph-slice handler.
- PR #106 review, where the concern was raised.
