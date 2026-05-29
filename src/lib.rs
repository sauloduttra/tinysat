//! tinysat -- a DPLL Boolean SAT solver from scratch in pure Rust.
//!
//! Public API:
//!
//! ```rust
//! use tinysat::{parse, Solver, SatResult};
//!
//! let dimacs = "p cnf 3 2\n1 -2 0\n-1 2 3 0\n";
//! let formula = parse(dimacs).unwrap();
//! let mut solver = Solver::new(formula);
//! match solver.solve() {
//!     SatResult::Sat { model } => println!("SAT, model = {:?}", model),
//!     SatResult::Unsat         => println!("UNSAT"),
//! }
//! ```

pub mod cnf;
pub mod dimacs;
pub mod solver;

pub use cnf::{Clause, Formula, Literal};
pub use dimacs::parse;
pub use solver::{SatResult, Solver, Stats, Value};
