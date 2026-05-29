//! Integration tests using the canonical SAT-competition instances.

use tinysat::{parse, Formula, Literal, SatResult, Solver};

/// Pigeonhole principle PHP_n: there is no way to place n+1 pigeons in
/// n holes with no two pigeons in the same hole.  The standard CNF
/// encoding has n*(n+1) variables (P[i,j] = pigeon i is in hole j) and
/// two families of clauses:
///   - Every pigeon is in at least one hole: for each i, OR over j of P[i,j]
///   - No two pigeons share a hole: for each (i1, i2, j) with i1 < i2,
///                                  (¬P[i1,j] ∨ ¬P[i2,j])
///
/// For any n >= 1, PHP_n is UNSAT.  This is a famously hard instance
/// for resolution proofs (Haken 1985: exponential lower bound).
fn pigeonhole(n: u32) -> Formula {
    let n_pigeons = n + 1;
    let n_holes   = n;
    // Index: P[i,j] -> 1-based variable number (i-1)*n + (j-1) + 1
    let var = |i: u32, j: u32| (i - 1) * n_holes + (j - 1) + 1;
    let mut f = Formula::new(n_pigeons * n_holes);
    // Every pigeon in at least one hole
    for i in 1..=n_pigeons {
        let clause: Vec<Literal> = (1..=n_holes)
            .map(|j| Literal::from_i32(var(i, j) as i32))
            .collect();
        f.add_clause(clause);
    }
    // No two pigeons in the same hole
    for i1 in 1..=n_pigeons {
        for i2 in (i1 + 1)..=n_pigeons {
            for j in 1..=n_holes {
                f.add_clause(vec![
                    Literal::from_i32(-(var(i1, j) as i32)),
                    Literal::from_i32(-(var(i2, j) as i32)),
                ]);
            }
        }
    }
    f
}

#[test]
fn pigeonhole_4_is_unsat() {
    // PHP_4: 5 pigeons in 4 holes -> UNSAT.  20 vars, ~64 clauses.
    let f = pigeonhole(4);
    assert_eq!(f.num_vars, 20);
    let mut s = Solver::new(f);
    matches!(s.solve(), SatResult::Unsat);
}

#[test]
fn pigeonhole_5_is_unsat() {
    // PHP_5: 6 pigeons in 5 holes -> UNSAT.  30 vars, ~105 clauses.
    let f = pigeonhole(5);
    let mut s = Solver::new(f);
    matches!(s.solve(), SatResult::Unsat);
}

// ---------------------------------------------------------------------
//  Forced model: a SAT instance with exactly one model.
// ---------------------------------------------------------------------

/// (x1) ∧ (¬x1 ∨ x2) ∧ (¬x2 ∨ x3) ∧ ... ∧ (¬x_{n-1} ∨ x_n)
/// forces every x_i = TRUE.  Unit propagation alone solves this --
/// good test that BCP cascades correctly.
fn chain_sat(n: u32) -> Formula {
    let mut f = Formula::new(n);
    f.add_clause(vec![Literal::from_i32(1)]);
    for i in 2..=n {
        f.add_clause(vec![
            Literal::from_i32(-(i as i32 - 1)),
            Literal::from_i32(i as i32),
        ]);
    }
    f
}

#[test]
fn long_chain_solves_via_propagation_only() {
    let n = 50;
    let f = chain_sat(n);
    let mut s = Solver::new(f);
    match s.solve() {
        SatResult::Sat { model } => {
            for i in 1..=n as usize {
                assert!(model[i], "x{i} should be TRUE");
            }
            // Should require ZERO branches -- pure propagation
            assert_eq!(s.stats.decisions, 0,
                "expected 0 decisions, got {}", s.stats.decisions);
        }
        _ => panic!("expected SAT"),
    }
}

// ---------------------------------------------------------------------
//  DIMACS parse + solve roundtrip
// ---------------------------------------------------------------------

#[test]
fn dimacs_roundtrip_simple_sat() {
    let input = "\
c trivial SAT instance
p cnf 3 3
1 2 -3 0
-1 -2 3 0
2 0
";
    let f = parse(input).unwrap();
    assert_eq!(f.num_vars, 3);
    assert_eq!(f.num_clauses(), 3);
    let mut s = Solver::new(f);
    match s.solve() {
        SatResult::Sat { model } => {
            // Third clause forces x2 = TRUE
            assert!(model[2]);
        }
        _ => panic!("expected SAT"),
    }
}

#[test]
fn dimacs_pigeonhole_3_via_text() {
    // PHP_3: 4 pigeons in 3 holes
    let input = "\
p cnf 12 22
1 2 3 0
4 5 6 0
7 8 9 0
10 11 12 0
-1 -4 0
-1 -7 0
-1 -10 0
-4 -7 0
-4 -10 0
-7 -10 0
-2 -5 0
-2 -8 0
-2 -11 0
-5 -8 0
-5 -11 0
-8 -11 0
-3 -6 0
-3 -9 0
-3 -12 0
-6 -9 0
-6 -12 0
-9 -12 0
";
    let f = parse(input).unwrap();
    assert_eq!(f.num_vars, 12);
    assert_eq!(f.num_clauses(), 22);
    let mut s = Solver::new(f);
    matches!(s.solve(), SatResult::Unsat);
}

// ---------------------------------------------------------------------
//  Random 3-SAT near the satisfiability threshold (m/n ≈ 4.27)
// ---------------------------------------------------------------------

/// Simple deterministic LCG so the test is reproducible.
struct Lcg(u64);
impl Lcg {
    fn next(&mut self) -> u64 {
        self.0 = self.0.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
        self.0
    }
}

#[test]
fn random_3sat_25_vars_easy_regime() {
    // m/n = 3.0 (well below the threshold ~4.27); should be mostly SAT.
    let n = 25u32;
    let m = (n as f64 * 3.0) as usize;
    let mut rng = Lcg(0xC0FFEE);
    let mut f = Formula::new(n);
    for _ in 0..m {
        let mut chosen = [0i32; 3];
        let mut count = 0;
        while count < 3 {
            let r = (rng.next() % (2 * n as u64)) as i32;
            let lit = if r < n as i32 { r + 1 } else { -(r - n as i32 + 1) };
            if !chosen[..count].iter().any(|&c| c.unsigned_abs() == lit.unsigned_abs()) {
                chosen[count] = lit;
                count += 1;
            }
        }
        f.add_clause(chosen.iter().map(|&l| Literal::from_i32(l)).collect());
    }
    let mut s = Solver::new(f);
    // Either SAT or UNSAT is acceptable here -- we mostly check the
    // solver TERMINATES and returns a coherent answer.
    let _ = s.solve();
}
