//! Arithmetic model of the prefix and line guards in src/lsp/limits.rs.
//! The Rust parser and I/O are outside this model.

use vstd::prelude::*;

verus! {

/// Each next digit fits exactly when the prefix and final digit are within
/// the quotient and remainder of the body cap. A refused numeric prefix
/// cannot be repaired by appending more digits.
proof fn decimal_step(prefix: nat, digit: nat)
    requires digit < 10,
    ensures
        (10 * prefix + digit <= 67108864) <==>
            (prefix < 6710886 || (prefix == 6710886 && digit <= 4)),
        prefix > 67108864 ==> 10 * prefix + digit > 67108864,
        prefix <= 67108864 ==> 10 * prefix + digit <= u32::MAX,
{
}

/// Taking the smaller available budget preserves both bounds and admits
/// every positive line satisfying them, including the final separator.
proof fn header_step(used: nat, bytes: nat)
    requires used < 32768, bytes > 0,
    ensures
        (bytes <= (if 32768 - used < 8192 { 32768 - used } else { 8192 }))
            <==> (bytes <= 8192 && used + bytes <= 32768),
        used + bytes <= 32768 ==> 32768 - (used + bytes) < 32768 - used,
{
}
}

fn main() {}
