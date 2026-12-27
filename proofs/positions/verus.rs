//! Prove the relation between scalar boundaries and the UTF-8 prefix length.

use vstd::prelude::*;

verus! {
/// Byte length of the first n Unicode scalars.
spec fn prefix(widths: Seq<nat>, n: nat) -> nat
    recommends n <= widths.len()
    decreases n
{
    if n == 0 { 0 }
    else { prefix(widths, (n - 1) as nat) + widths[n - 1] }
}

/// Each successive boundary advances by one UTF-8 width. The final
/// boundary denotes the insertion point.
proof fn boundary(widths: Seq<nat>, offsets: Seq<nat>, i: nat)
    requires
        offsets.len() == widths.len() + 1,
        offsets[0] == 0,
        forall|j: int| 0 <= j < widths.len() ==>
            #[trigger] offsets[j + 1] == offsets[j] + widths[j],
        i <= widths.len(),
    ensures offsets[i as int] == prefix(widths, i),
    decreases i
{
    if i > 0 {
        boundary(widths, offsets, (i - 1) as nat);
        assert(offsets[(i - 1) + 1] == offsets[i - 1] + widths[i - 1]);
    }
}
}
fn main() {}
