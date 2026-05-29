# tinysat

A **Boolean satisfiability (SAT) solver** from scratch in **pure Rust**,
implementing the **DPLL** algorithm (Davis-Putnam-Logemann-Loveland 1962)
with unit propagation and pure literal elimination.  No external crates,
no `unsafe`.  Parses standard **DIMACS CNF** input and emits the
SAT-competition output format on stdout.

```
$ cargo test --release
running 14 tests           # lib unit tests
test result: ok. 14 passed

running 6 tests             # integration: pigeonhole, chain, random 3-SAT
test result: ok. 6 passed

running 1 test              # doctest
test result: ok. 1 passed

$ cargo run --release -- benchmarks/pigeonhole_5.cnf
c parsed: 30 vars, 81 clauses
c decisions      : 119
c propagations   : 1652
c pure_lit_elim  : 180
c backtracks     : 239
c elapsed        : 0.0011s
s UNSATISFIABLE
```

(Exit codes follow the SAT-Comp convention: `10` for SATISFIABLE,
`20` for UNSATISFIABLE.)

## Why DPLL?

DPLL is the algorithmic backbone of **every modern SAT solver**.  Build
this skeleton, then layer on conflict-driven clause learning (CDCL),
the VSIDS branching heuristic, restarts, and watched literals, and you
arrive at MiniSat / Glucose / CaDiCaL -- the engines that power Z3,
Boolector, Coq, the Linux kernel verification stack, and the Curve25519
formal correctness proofs.

This repo is the cleanest 400-line teaching reference:  no CDCL, no
clause learning, no watched literals.  Just the two classic
simplifications applied at every node of a depth-first search:

  1. **Unit propagation (BCP)** -- if a clause has exactly one unassigned
     literal and all others are FALSE, that literal MUST be TRUE.
     Propagate, then continue.  Cascades frequently.
  2. **Pure literal elimination** -- a variable appearing only with one
     polarity across the remaining clauses can be assigned that
     polarity without risk of conflict.

If both rules stall and not every clause is satisfied yet, branch on the
first unassigned variable: try TRUE, recurse; on failure, restore and try FALSE.

## DIMACS CNF format

Standard input for every SAT competition since the early 90s:

```text
c comment line, ignored
c another comment
p cnf <num_vars> <num_clauses>
1 -2 0
-1 2 3 0
```

  - Header line: `p cnf N M`
  - Each clause is whitespace-separated integers terminated by `0`
  - Positive `v` denotes variable `v` true; negative `v` denotes false
  - Comments start with `c` (or `%` -- tolerated)
  - Clauses can span multiple lines (common in industrial benchmarks)

Our parser is permissive and emits useful errors with line numbers
when something is malformed.

## Tests — 21/21 passing

```
src/cnf.rs           literal_basics, literal_zero_panics,
                     formula_satisfaction_simple
src/dimacs.rs        simple_two_clause, multiline_clause,
                     rejects_missing_header,
                     rejects_var_out_of_range,
                     rejects_unterminated_clause,
                     ignores_blank_lines_and_comments
src/solver.rs        trivial_sat, trivial_unsat,
                     requires_unit_propagation,
                     requires_branching,
                     classic_unsat_three_vars
tests/integration.rs pigeonhole_4_is_unsat       (PHP_4 -- 20 vars)
                     pigeonhole_5_is_unsat       (PHP_5 -- 30 vars)
                     long_chain_solves_via_propagation_only
                                                 (50-var chain, 0 decisions)
                     dimacs_roundtrip_simple_sat
                     dimacs_pigeonhole_3_via_text
                     random_3sat_25_vars_easy_regime
```

### The pigeonhole tests are the strong claim

Pigeonhole principle PHP_n says you cannot place `n+1` pigeons in `n`
holes without two pigeons sharing a hole.  Famously **exponential in
resolution proof length** (Haken 1985: any resolution refutation of
PHP_n has size 2^Ω(n)).

  - PHP_4 (5 pigeons, 4 holes):  20 vars, 64 clauses -- UNSAT in ~1 ms
  - PHP_5 (6 pigeons, 5 holes):  30 vars, 75 clauses -- UNSAT in ~1 ms

Both correctly reported UNSAT.  Without CDCL + clause learning the
solver does ~239 backtracks on PHP_5; production CDCL solvers cut this
to under 10 by learning conflict clauses on the way down.

### The "long chain" test

`(x1) ∧ (¬x1 ∨ x2) ∧ (¬x2 ∨ x3) ∧ … ∧ (¬x49 ∨ x50)` cascades through
50 unit propagations and assigns every variable to TRUE.  The test
asserts `stats.decisions == 0` -- the solver never even branches.
This verifies that BCP cascading is correct.

## Run it

Build once, then either invoke the binary or use cargo:

```bash
cargo test --release            # 21 passed
cargo run  --release -- benchmarks/pigeonhole_5.cnf

# Or after `cargo build --release`:
./target/release/tinysat benchmarks/trivial_sat.cnf
echo $?                          # 10 = SAT, 20 = UNSAT, 2 = parse error
```

API usage as a library:

```rust
use tinysat::{parse, Solver, SatResult};

let dimacs  = "p cnf 3 2\n1 -2 0\n-1 2 3 0\n";
let formula = parse(dimacs).unwrap();
let mut solver = Solver::new(formula);
match solver.solve() {
    SatResult::Sat { model } => println!("SAT, model = {:?}", model),
    SatResult::Unsat         => println!("UNSAT"),
}
```

## Layout

```
src/
  lib.rs          public re-exports + module declarations + doctest
  cnf.rs          Literal (sign + variable), Clause, Formula
  dimacs.rs       DIMACS CNF parser with line-numbered errors
  solver.rs      Solver, DPLL with BCP + pure literal elimination
  main.rs         CLI: parse, solve, print SAT-Comp format on stdout
tests/
  integration.rs  pigeonhole 4/5, long chain (BCP-only), DIMACS roundtrip,
                  random 3-SAT, classic UNSAT
benchmarks/
  trivial_sat.cnf, pigeonhole_5.cnf      (sample DIMACS instances)
```

## What's intentionally NOT here yet

This is the **teaching DPLL baseline**.  Production solver extensions
on the roadmap:

  - **v0.2.0  watched literals**: instead of scanning every clause for
    BCP, track 2 watched literals per clause and only inspect a clause
    when one of its watches becomes false.  Single most important
    speed-up in any DPLL-family solver.
  - **v0.2.0 alt  CDCL (conflict-driven clause learning)** with the
    standard "1-UIP" learning scheme.  Turns DPLL into a modern solver.
  - **v0.3.0  VSIDS branching heuristic** with periodic decay -- the
    industry-standard activity-based variable picker.
  - **v0.3.0 alt  restart strategy** (Luby sequence + activity decay).
  - **v0.4.0  pre-processing**: subsumption, blocked-clause elimination,
    bounded variable elimination.

## References

- **Davis, M., Logemann, G. & Loveland, D. (1962).** *A machine program
  for theorem-proving.*  Commun. ACM 5(7): 394-397.  The original
  DPLL paper.
- **Cook, S. (1971).** *The complexity of theorem-proving procedures.*
  STOC 1971.  Proves SAT is NP-complete; the founding paper of
  computational complexity.
- **Haken, A. (1985).** *The intractability of resolution.*
  Theoretical Computer Science 39(2-3): 297-308.  Exponential lower
  bound on pigeonhole resolution proofs.
- **Moskewicz, M. et al. (2001).** *Chaff: Engineering an Efficient
  SAT Solver.*  DAC.  Introduces VSIDS heuristic.
- **Eén, N. & Sörensson, N. (2003).** *An Extensible SAT-solver.*  SAT.
  MiniSat -- the modern reference implementation that this repo's
  v0.2.0 will move toward.
- **DIMACS CNF format** specification (originally distributed with the
  1993 DIMACS Second Implementation Challenge).

## Related repos

Five sub-domains of systems work in the portfolio now spread across
**three languages** (Python + C++ + **Rust**):

- [`tinylang`](https://github.com/sauloduttra/tinylang) -- C++ tree-walk
  interpreter.  Same family as DPLL (recursive descent over a tree
  structure), but the search is over an AST rather than an assignment
  space.
- [`tinytcp`](https://github.com/sauloduttra/tinytcp) -- C++ reliable
  transport.  Same testing pattern as here: simulated network with
  deterministic seed, byte-for-byte reproduction.
- [`nanozero`](https://github.com/sauloduttra/nanozero) -- Python MCTS.
  Another tree search with backtracking (UCB1 instead of DPLL splitting,
  but the recursion shape is the same).

Rust opens a third language pillar -- the language of choice for modern
systems code (TiKV, Polars, ScyllaDB, Discord, Cloudflare Workers,
Firecracker).
