//! DPLL (Davis-Putnam-Logemann-Loveland 1962) SAT solver.
//!
//! The algorithm is a depth-first search over the assignment space,
//! enhanced with two classical simplifications applied at every node:
//!
//!   1. **Unit propagation (BCP)**: if some clause has exactly one
//!      unassigned literal and all the others are FALSE, that
//!      unassigned literal MUST be TRUE.  Propagate, then continue.
//!      This often cascades and assigns many variables in one sweep.
//!
//!   2. **Pure literal elimination**: if a variable appears only with
//!      one polarity across all remaining clauses, we can assign it
//!      that polarity for free -- there is no risk of conflict because
//!      no clause needs it to be the other sign.
//!
//! If both fail, we branch on an unassigned variable, trying the
//! positive sign first, then on failure the negative.
//!
//! This is the simplest "clean" DPLL: no watched literals, no CDCL,
//! no learning, no VSIDS heuristic.  It solves textbook instances
//! (pigeonhole on small N, hand-crafted SAT/UNSAT instances) cleanly
//! and is meant as a teaching reference.  Production solvers
//! (MiniSat, Glucose, CaDiCaL) add CDCL + clause learning + VSIDS +
//! restarts on top of this same skeleton.

use crate::cnf::{Formula, Literal};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Value {
    Unassigned,
    True,
    False,
}

#[derive(Debug, Clone)]
pub enum SatResult {
    /// Formula is satisfiable.  `model[v]` is the truth value of
    /// variable `v` (1-indexed); `model[0]` is unused.
    Sat { model: Vec<bool> },
    Unsat,
}

#[derive(Debug, Default, Clone, Copy)]
pub struct Stats {
    pub decisions: u64,
    pub propagations: u64,
    pub pure_assignments: u64,
    pub backtracks: u64,
}

pub struct Solver {
    formula: Formula,
    assignment: Vec<Value>,        // indexed 0..=num_vars
    pub stats: Stats,
}

impl Solver {
    pub fn new(formula: Formula) -> Self {
        let n = formula.num_vars as usize;
        Self {
            formula,
            assignment: vec![Value::Unassigned; n + 1],
            stats: Stats::default(),
        }
    }

    pub fn solve(&mut self) -> SatResult {
        // Try the search; if successful, materialize the model.
        if self.search() {
            // Any remaining Unassigned variable can be either truth value;
            // pick `true` arbitrarily.
            let model: Vec<bool> = self
                .assignment
                .iter()
                .map(|v| matches!(v, Value::True) || matches!(v, Value::Unassigned))
                .collect();
            // Sanity-check: should always satisfy
            debug_assert!(self.formula.is_satisfied_by(&model));
            SatResult::Sat { model }
        } else {
            SatResult::Unsat
        }
    }

    /// Recursive DPLL search.  Returns true iff the current partial
    /// assignment can be extended to a satisfying assignment.
    fn search(&mut self) -> bool {
        // Snapshot assignment for backtracking
        let saved = self.assignment.clone();

        // 1. Unit propagation -- repeat until fixed point or conflict
        if !self.bcp_to_fixed_point() {
            self.assignment = saved;
            self.stats.backtracks += 1;
            return false;
        }

        // 2. Pure literal elimination
        self.eliminate_pure_literals();

        // 3. Check if every clause is satisfied
        match self.clause_status() {
            ClauseStatus::AllSatisfied => return true,
            ClauseStatus::AnyEmpty => {
                self.assignment = saved;
                self.stats.backtracks += 1;
                return false;
            }
            ClauseStatus::StillUnknown => {}
        }

        // 4. Branch on the first unassigned variable
        let branch_var = match self.pick_branch_var() {
            Some(v) => v,
            None => return true,        // no unassigned -- everything must be satisfied
        };
        self.stats.decisions += 1;

        // Try TRUE first
        self.assignment[branch_var as usize] = Value::True;
        if self.search() {
            return true;
        }

        // Restore and try FALSE
        self.assignment = saved.clone();
        self.assignment[branch_var as usize] = Value::False;
        if self.search() {
            return true;
        }

        // Both branches failed
        self.assignment = saved;
        self.stats.backtracks += 1;
        false
    }

    // ----- BCP --------------------------------------------------------

    /// Run unit propagation until no more progress.  Returns `false`
    /// if a conflict (empty clause) is discovered.
    fn bcp_to_fixed_point(&mut self) -> bool {
        loop {
            let mut progress = false;
            // Find any clause that's a unit under the current partial
            // assignment, or detect a conflict.
            for ci in 0..self.formula.clauses.len() {
                // Avoid borrow during mutable assignment update
                let clause = self.formula.clauses[ci].clone();
                let mut unassigned: Option<Literal> = None;
                let mut satisfied = false;
                for lit in &clause {
                    match self.lit_value(*lit) {
                        Value::True => { satisfied = true; break; }
                        Value::Unassigned => {
                            if unassigned.is_some() {
                                // Two or more unassigned: not unit
                                unassigned = None;
                                break;
                            } else {
                                unassigned = Some(*lit);
                            }
                        }
                        Value::False => {}
                    }
                }
                if satisfied {
                    continue;
                }
                if unassigned.is_none() {
                    // every lit is False -> conflict
                    if clause.iter().all(|lit| self.lit_value(*lit) == Value::False) {
                        return false;
                    }
                    // there were multiple unassigned -- skip
                    continue;
                }
                // exactly one unassigned literal -- propagate
                let lit = unassigned.unwrap();
                self.assign_literal(lit);
                self.stats.propagations += 1;
                progress = true;
            }
            if !progress { return true; }
        }
    }

    // ----- Pure literal elimination -----------------------------------

    fn eliminate_pure_literals(&mut self) {
        // Counts of how many ACTIVE clauses use each variable positively / negatively.
        let n = self.formula.num_vars as usize;
        let mut pos = vec![0u32; n + 1];
        let mut neg = vec![0u32; n + 1];

        for clause in &self.formula.clauses {
            // Skip clauses already satisfied
            if clause.iter().any(|l| self.lit_value(*l) == Value::True) {
                continue;
            }
            for lit in clause {
                if self.assignment[lit.var() as usize] != Value::Unassigned {
                    continue;
                }
                if lit.is_positive() {
                    pos[lit.var() as usize] += 1;
                } else {
                    neg[lit.var() as usize] += 1;
                }
            }
        }

        for v in 1..=n {
            if self.assignment[v] != Value::Unassigned {
                continue;
            }
            if pos[v] > 0 && neg[v] == 0 {
                self.assignment[v] = Value::True;
                self.stats.pure_assignments += 1;
            } else if neg[v] > 0 && pos[v] == 0 {
                self.assignment[v] = Value::False;
                self.stats.pure_assignments += 1;
            }
        }
    }

    // ----- Clause status under current partial assignment -------------

    fn clause_status(&self) -> ClauseStatus {
        let mut all_sat = true;
        for clause in &self.formula.clauses {
            let mut sat = false;
            let mut any_unassigned = false;
            for lit in clause {
                match self.lit_value(*lit) {
                    Value::True => { sat = true; break; }
                    Value::Unassigned => any_unassigned = true,
                    Value::False => {}
                }
            }
            if sat { continue; }
            if !any_unassigned {
                return ClauseStatus::AnyEmpty;
            }
            all_sat = false;
        }
        if all_sat { ClauseStatus::AllSatisfied } else { ClauseStatus::StillUnknown }
    }

    // ----- Helpers ----------------------------------------------------

    fn pick_branch_var(&self) -> Option<u32> {
        // Simple: first unassigned variable.  Production: VSIDS / DLIS.
        for v in 1..self.assignment.len() {
            if self.assignment[v] == Value::Unassigned {
                return Some(v as u32);
            }
        }
        None
    }

    fn lit_value(&self, lit: Literal) -> Value {
        match self.assignment[lit.var() as usize] {
            Value::Unassigned => Value::Unassigned,
            Value::True       => if lit.is_positive() { Value::True  } else { Value::False },
            Value::False      => if lit.is_positive() { Value::False } else { Value::True  },
        }
    }

    fn assign_literal(&mut self, lit: Literal) {
        self.assignment[lit.var() as usize] =
            if lit.is_positive() { Value::True } else { Value::False };
    }
}

#[derive(Debug)]
enum ClauseStatus {
    AllSatisfied,
    AnyEmpty,
    StillUnknown,
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::cnf::{Formula, Literal};

    fn make(num_vars: u32, clauses: &[&[i32]]) -> Formula {
        let mut f = Formula::new(num_vars);
        for c in clauses {
            f.add_clause(c.iter().map(|&l| Literal::from_i32(l)).collect());
        }
        f
    }

    #[test]
    fn trivial_sat() {
        let f = make(1, &[&[1]]);                    // x1
        let mut s = Solver::new(f);
        matches!(s.solve(), SatResult::Sat { .. });
    }

    #[test]
    fn trivial_unsat() {
        let f = make(1, &[&[1], &[-1]]);             // x1 ∧ ¬x1
        let mut s = Solver::new(f);
        matches!(s.solve(), SatResult::Unsat);
    }

    #[test]
    fn requires_unit_propagation() {
        // x1, (¬x1 ∨ x2), (¬x2 ∨ x3) -> forces x1=T, x2=T, x3=T
        let f = make(3, &[&[1], &[-1, 2], &[-2, 3]]);
        let mut s = Solver::new(f);
        match s.solve() {
            SatResult::Sat { model } => {
                assert!(model[1]);
                assert!(model[2]);
                assert!(model[3]);
            }
            _ => panic!("expected SAT"),
        }
    }

    #[test]
    fn requires_branching() {
        // x1∨x2, ¬x1∨¬x2  -> any model where exactly one is T
        let f = make(2, &[&[1, 2], &[-1, -2]]);
        let mut s = Solver::new(f);
        match s.solve() {
            SatResult::Sat { model } => assert!(model[1] != model[2]),
            _ => panic!("expected SAT"),
        }
    }

    #[test]
    fn classic_unsat_three_vars() {
        // (x1 ∨ x2) ∧ (x1 ∨ ¬x2) ∧ (¬x1 ∨ x3) ∧ (¬x1 ∨ ¬x3) -> UNSAT
        let f = make(3, &[
            &[1, 2],
            &[1, -2],
            &[-1, 3],
            &[-1, -3],
        ]);
        let mut s = Solver::new(f);
        matches!(s.solve(), SatResult::Unsat);
    }
}
