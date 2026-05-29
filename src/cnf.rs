//! Conjunctive Normal Form (CNF) types.
//!
//! A CNF formula is a conjunction of clauses, where each clause is a
//! disjunction of literals.  A literal is a (variable, sign) pair --
//! e.g. `x_3` (positive) or `¬x_3` (negative).
//!
//! We use 1-indexed variable numbers throughout to match the DIMACS
//! convention (variable 0 is reserved as the clause terminator).

use std::fmt;

/// A literal: a variable plus a sign.  Variables are 1-indexed.
#[derive(Copy, Clone, PartialEq, Eq, Hash)]
pub struct Literal(i32);

impl Literal {
    /// Build a literal from a signed integer (DIMACS convention):
    /// positive `v` means `+x_v`, negative `-v` means `¬x_v`.
    /// `value == 0` is invalid and panics.
    pub fn from_i32(value: i32) -> Self {
        assert!(value != 0, "literal value 0 is reserved");
        Literal(value)
    }

    /// Build from a (variable, sign) pair.
    pub fn new(var: u32, positive: bool) -> Self {
        let v = var as i32;
        Literal(if positive { v } else { -v })
    }

    /// Underlying variable (always positive, 1-indexed).
    #[inline]
    pub fn var(self) -> u32 {
        self.0.unsigned_abs()
    }

    /// True if this literal is the positive form of its variable.
    #[inline]
    pub fn is_positive(self) -> bool {
        self.0 > 0
    }

    /// Logical negation: flip the sign.
    #[inline]
    pub fn negate(self) -> Self {
        Literal(-self.0)
    }

    /// Raw signed integer (for DIMACS output).
    #[inline]
    pub fn as_i32(self) -> i32 {
        self.0
    }
}

impl fmt::Debug for Literal {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        if self.is_positive() {
            write!(f, "x{}", self.var())
        } else {
            write!(f, "¬x{}", self.var())
        }
    }
}

/// A clause: a disjunction of literals.
pub type Clause = Vec<Literal>;

/// A CNF formula: a conjunction of clauses.
#[derive(Debug, Clone, Default)]
pub struct Formula {
    /// 1-indexed: `num_vars` variables means valid vars are `1..=num_vars`.
    pub num_vars: u32,
    pub clauses:  Vec<Clause>,
}

impl Formula {
    pub fn new(num_vars: u32) -> Self {
        Self {
            num_vars,
            clauses: Vec::new(),
        }
    }

    pub fn add_clause(&mut self, clause: Clause) {
        self.clauses.push(clause);
    }

    pub fn num_clauses(&self) -> usize {
        self.clauses.len()
    }

    /// Verify a candidate assignment satisfies every clause.  `model[v]`
    /// is the truth value of variable `v` (1-indexed); `model[0]` is unused.
    pub fn is_satisfied_by(&self, model: &[bool]) -> bool {
        self.clauses.iter().all(|clause| {
            clause.iter().any(|lit| {
                let v = lit.var() as usize;
                if v >= model.len() {
                    false
                } else if lit.is_positive() {
                    model[v]
                } else {
                    !model[v]
                }
            })
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn literal_basics() {
        let l = Literal::from_i32(3);
        assert_eq!(l.var(), 3);
        assert!(l.is_positive());
        assert_eq!(l.negate().as_i32(), -3);

        let neg = Literal::from_i32(-7);
        assert_eq!(neg.var(), 7);
        assert!(!neg.is_positive());
        assert_eq!(neg.negate().as_i32(), 7);
    }

    #[test]
    #[should_panic]
    fn literal_zero_panics() {
        Literal::from_i32(0);
    }

    #[test]
    fn formula_satisfaction_simple() {
        // (x1 ∨ x2) ∧ (¬x1 ∨ x2)
        let mut f = Formula::new(2);
        f.add_clause(vec![Literal::from_i32(1), Literal::from_i32(2)]);
        f.add_clause(vec![Literal::from_i32(-1), Literal::from_i32(2)]);

        // model with x1=F, x2=T
        let model = vec![false, false, true]; // index 0 unused
        assert!(f.is_satisfied_by(&model));

        // model with x1=T, x2=F should violate the second clause
        let bad = vec![false, true, false];
        assert!(!f.is_satisfied_by(&bad));
    }
}
