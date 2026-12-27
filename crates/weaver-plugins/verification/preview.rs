//! Sequence model of diagnostics::preview. Each element is the complete
//! UTF-8 encoding of one escaped scalar. The model trusts lossy decoding,
//! escape_debug and UTF-8 encoding, and assumes mathematical lengths.

use vstd::prelude::*;

verus! {

/// Concatenate the complete units, without clipping.
spec fn flatten(units: Seq<Seq<u8>>) -> Seq<u8>
    decreases units.len(),
{
    if units.len() == 0 { Seq::empty() }
    else { units.first() + flatten(units.drop_first()) }
}

/// Select the longest prefix of whole units by the remaining byte budget.
spec fn admitted(units: Seq<Seq<u8>>, budget: nat) -> nat
    decreases units.len(),
{
    if units.len() == 0 || units.first().len() > budget { 0 }
    else { 1 + admitted(units.drop_first(), (budget - units.first().len()) as nat) }
}

/// The result fits, and the next complete unit would overflow if one exists.
proof fn maximal_preview(units: Seq<Seq<u8>>, budget: nat)
    ensures
        ({
            let n = admitted(units, budget) as int;
            let out = flatten(units.take(n));
            &&& 0 <= n <= units.len()
            &&& out.len() <= budget
            &&& n < units.len() ==> out.len() + units[n].len() > budget
        }),
    decreases units.len(),
{
    if units.len() == 0 || units.first().len() > budget {
        assert(units.take(0) =~= Seq::<Seq<u8>>::empty());
    } else {
        let rest = units.drop_first();
        let remaining = (budget - units.first().len()) as nat;
        maximal_preview(rest, remaining);
        let k = admitted(rest, remaining) as int;
        let prefix = units.take(k + 1);
        assert(prefix.first() == units.first());
        assert(prefix.drop_first() =~= rest.take(k));
        if k < rest.len() {
            assert(units[k + 1] == rest[k]);
        }
    }
}

} // verus!

fn main() {}
