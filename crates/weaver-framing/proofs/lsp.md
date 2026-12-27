# LSP admission checks

Run these commands from the workspace root with Kani 0.68.0.

```sh
kani --harness decimal_admission --unwind 11 crates/weaver-framing/proofs/lsp.rs
kani --harness header_admission --unwind 11 crates/weaver-framing/proofs/lsp.rs
cargo test -p weaver-framing lsp --offline
```

The decimal harness checks the production `parse_length` over all byte strings
of length zero through nine against a separate 32-bit accumulator. The largest
nine-digit decimal fits in 32 bits. The header harness checks one transition
from every possible machine-word count with an arbitrary next line size,
including a full budget. The maximum accepted line is 8192 bytes and the
aggregate bound is 32768 bytes. Both harnesses passed on x86-64 Linux. Kani
reported no failed checks out of 130 and 73 respectively. One decimal check
was unreachable. The five codec tests passed, including a wider decimal
oracle and a check that a refused header leaves the separator and body unread.

The harnesses trust buffered I/O and do not verify an entire read loop or
arbitrary-length numeric strings. The separate arithmetic model
`lsp_verus.rs` covers the intended inductive step for decimal prefixes and
header budgets. Verus 0.2026.09.06.8dea4a2 could not execute Z3 (permission
denied). The model remains unverified. Track that gap under
[Weaver #533](https://github.com/leynos/weaver/issues/533) until the pinned
tooling in roadmap 19.3.1 can run it with the following command.

```sh
verus crates/weaver-framing/proofs/lsp_verus.rs
```
