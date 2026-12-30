# Migration guide: v0.1.0 to v0.2.0

## Who should read this

Read this guide before upgrading to Weaver v0.2.0 if any of the following
applies:

- a script or service sets `WEAVER_CONFIG_PATH` or passes `--config-path`;
- environment variables set a scalar configuration value, such as
  `WEAVER_DAEMON_SOCKET`, as well as nested values for the same object;
- a configuration file uses an `extends` chain;
- a script parses the human output of `weaver definitions get`, or relies on
  its previous layout.

Weaver v0.2.0 adopts the OrthoConfig v0.12.0 configuration contract. Three
rules become stricter: an explicit selector must load, a scalar and nested
environment value for one object cannot coexist, and an `extends` chain cannot
exceed 64 files. Installations that use only defaults or one well-formed file
need no action.

## Impact at a glance

| Priority    | Area                       | What to do                                                                                       |
| ----------- | -------------------------- | ------------------------------------------------------------------------------------------------ |
| Required    | Explicit selectors         | Make every `--config-path` or `WEAVER_CONFIG_PATH` value name a loadable file, or unset it.      |
| Required    | Environment values         | Remove either the scalar value or the nested values for the same object.                         |
| Required    | `extends` chains           | Keep the chain at 64 files or fewer.                                                             |
| Required    | `observe graph-slice` URIs | Make each `--uri` resolve inside the daemon's workspace root; symlinks that escape are rejected. |
| Recommended | Definitions presentation   | Review the `definitions get` flags and defaults if a script parses its human output.             |
| None        | Defaults and single file   | Upgrade normally.                                                                                |
| Recommended | Verification               | Run the migration checklist before restarting the daemon.                                        |

_Table 1: Obligations when moving from v0.1.0 to v0.2.0._

## 1. Make every explicit selector loadable

A non-empty `--config-path` or `WEAVER_CONFIG_PATH` is now a required selector.
The named file must exist, be readable, use an enabled format, and parse as
valid TOML. If it does not, Weaver exits non-zero and does not fall back to an
XDG configuration or another discovered candidate.

### Before

```sh
# The missing file used to be skipped when another candidate was discovered.
WEAVER_CONFIG_PATH=/etc/weaver/missing.toml weaver --capabilities
```

### After

```sh
# Point the selector at a file that exists.
WEAVER_CONFIG_PATH=/etc/weaver/weaver.toml weaver --capabilities

# Or unset the selector and let discovery choose the configuration.
unset WEAVER_CONFIG_PATH
weaver --capabilities
```

Setting the selector to an empty string also selects nothing.

On Windows, a drive-relative `WEAVER_CONFIG_PATH` value such as `C:config.toml`
is rejected by OrthoConfig v0.12.0 because it cannot be anchored to the
environment source's working directory. A `--config-path` value is
process-provided and may resolve against that drive's current directory
instead. Use a fully qualified path such as `C:\weaver\config.toml` for both
inputs.

## 2. Resolve conflicting environment settings

Nested environment variables under one prefix now merge into one object. For
example, these three variables combine into one daemon socket endpoint:

```sh
export WEAVER_DAEMON_SOCKET__TRANSPORT=tcp
export WEAVER_DAEMON_SOCKET__HOST=127.0.0.1
export WEAVER_DAEMON_SOCKET__PORT=6200
```

A scalar parent and a nested child for the same object cannot both be set. The
following pair is a configuration error.

### Before: both spellings set

```sh
export WEAVER_DAEMON_SOCKET=tcp://127.0.0.1:6200
export WEAVER_DAEMON_SOCKET__HOST=127.0.0.1
```

### After: one spelling only

```sh
# Keep one spelling. The nested form is:
unset WEAVER_DAEMON_SOCKET
export WEAVER_DAEMON_SOCKET__TRANSPORT=tcp
export WEAVER_DAEMON_SOCKET__HOST=127.0.0.1
export WEAVER_DAEMON_SOCKET__PORT=6200
```

Alternatively, unset the nested variables and keep the scalar value.

## 3. Keep `extends` chains within the limit

OrthoConfig v0.12.0 follows at most 64 files in one `extends` chain. The loader
stops before reading the file that would exceed the limit, so Weaver names the
chain resolved so far and the rejected file. Flatten or consolidate the chain
while preserving the merge order; each file names at most one parent, so a
separate chain is not a substitute for an overlong one unless the configuration
is loaded independently.

## 4. Keep graph-slice source URIs inside the workspace

`weaver observe graph-slice --uri` now requires the URI to resolve to a file
inside the daemon's workspace root. The handler canonicalises the target,
rejects symlinks and `..` components that escape the root, and reads the file
through a capability retained from daemon start-up. A rejection is an
`InvalidArguments` error whose message names only the final path component;
absolute filesystem paths are not returned to the client.

### Before: escaping symlink

```sh
# A symlink inside the workspace could reach a file outside it.
ln -s /etc/hosts ./hosts-link
weaver observe graph-slice --uri "file://$PWD/hosts-link" --position 1:1
```

### After: workspace-local URI

```sh
# Pass a URI that resolves inside the workspace root.
weaver observe graph-slice --uri "file://$PWD/src/main.rs" --position 1:1
```

Run the daemon from the target workspace, or pass a URI whose canonical target
is inside the workspace it serves.

## 5. Review the human presentation changes

`weaver definitions get` now renders human output through one presentation
policy. On a terminal it uses a width-aware table and decorated context blocks,
with labelled-block and ASCII fallbacks; it adds colour when the terminal
permits it, writes progress only to a terminal's standard error, and pages long
output only when standard input, output, and error are all terminals. New
`--plain`, `--width`, `--color`, and `--no-pager` flags and matching `plain`,
`width`, `color`, and `no_pager` settings in `weaver.toml` and `WEAVER_*`
environment variables control the policy. Command-line values override the
environment, which overrides the configuration file; only the command-line
`--color always` forces colour, and `--plain` removes it.

`--output json`, and `--output auto` when standard output is redirected, still
forward the daemon payload unchanged; the daemon request is unchanged. Scripts
that parse the default human output should pass `--plain` or `--output json`.
Human definitions rendering also holds up to 16 MiB before rendering, rejects a
single daemon response line above 64 MiB, and replaces a malformed payload with
neutralized text plus a localized notice; scripts that need the raw payload for
large or malformed answers should pass `--output json`. Paging uses `PAGER`
(split on whitespace without a shell), defaults to `less`, and sends `LESS=FRX`
when `LESS` is unset; `--no-pager`, `NO_COLOR`, and `WEAVER_NO_PAGER` are
honoured.

See [Human presentation for `definitions get`][presentation] in the user's
guide for the full rules and examples.

[presentation]: users-guide.md#human-presentation-for-definitions-get

## What does not need to change

- Configuration files that omit `extends` and contain valid TOML.
- Defaults, CLI flags, capability overrides, and localization.
- Machine output (`--output json`) and the daemon request.
- The generated command metadata and man page.

## Migration checklist

- [ ] List every non-empty `--config-path` and `WEAVER_CONFIG_PATH` value and
  confirm each file exists, is readable, and parses.
- [ ] Omit `--config-path` and unset `WEAVER_CONFIG_PATH` (or set it to an
  empty value) when automatic discovery should choose the configuration.
- [ ] Search the environment for a scalar parent and nested children under the
  same prefix, and remove one spelling.
- [ ] Count the files in each `extends` chain and reduce any chain longer than
  64 files.
- [ ] Confirm every `observe graph-slice --uri` value resolves inside the
  daemon's workspace root.
- [ ] Audit any script that parses the default human output of
  `weaver definitions get`; pass `--plain` or `--output json`, and check
  `PAGER`, `NO_COLOR`, and `WEAVER_*` presentation settings.
- [ ] Run `weaver --capabilities` with the production environment and confirm
  that it exits successfully.

## Common errors and fixes

A broken explicit selector reports the path in a configuration file error:

```text
failed to load configuration: Configuration file error in '<path>': required configuration file not found
```

Correct the file, or unset the selector when discovery should choose the
configuration.

A scalar and nested environment value for one object reports the conflicting
key in both spellings:

```text
environment key `daemon_socket` conflicts: found object and string for key
"DAEMON_SOCKET" in `WEAVER_` environment variable(s)
```

Remove either the scalar variable or the nested variables for that path.

An `extends` chain that is too deep reports:

```text
extends chain exceeds the maximum depth of 64 files: <chain>
```

Flatten or consolidate the chain while preserving the merge order; use separate
chains only for configurations loaded independently.

A graph-slice URI that resolves outside the workspace reports:

```text
error: invalid arguments: unable to access 'hosts-link': path resolves outside workspace boundary
```

Pass a URI that resolves inside the workspace root, or run the daemon from the
target workspace.

## References

- [Weaver user's guide](users-guide.md) for the current configuration
  behaviour.
- [OrthoConfig v0.12.0 migration guide](ortho-config-v0-12-0-migration-guide.md)
  for the upstream library changes.
- [OrthoConfig v0.12.0 migration
  ExecPlan](execplans/issue-479-migrate-from-ortho-config-v0-10-0-to-v0-12-0.md)
  for the adoption decision and validation record.
