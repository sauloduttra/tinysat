//! CLI for tinysat.  Reads a DIMACS file and prints SAT/UNSAT plus
//! the model on one line (DIMACS output format):
//!
//!   s SATISFIABLE
//!   v 1 -2 3 -4 0
//!
//! or
//!
//!   s UNSATISFIABLE
//!
//! Plus a small stats block on stderr.

use std::env;
use std::fs;
use std::process::ExitCode;
use std::time::Instant;

use tinysat::{parse, SatResult, Solver};

fn main() -> ExitCode {
    let args: Vec<String> = env::args().collect();
    if args.len() != 2 {
        eprintln!("usage: tinysat <dimacs-file>");
        return ExitCode::from(2);
    }
    let path = &args[1];
    let text = match fs::read_to_string(path) {
        Ok(s) => s,
        Err(e) => {
            eprintln!("error: cannot read `{path}`: {e}");
            return ExitCode::from(2);
        }
    };
    let formula = match parse(&text) {
        Ok(f) => f,
        Err(e) => {
            eprintln!("error: parse failed: {e}");
            return ExitCode::from(2);
        }
    };
    eprintln!("c parsed: {} vars, {} clauses", formula.num_vars, formula.num_clauses());

    let num_vars = formula.num_vars;
    let mut solver = Solver::new(formula);
    let t0 = Instant::now();
    let result = solver.solve();
    let elapsed = t0.elapsed();

    let s = solver.stats;
    eprintln!("c decisions      : {}", s.decisions);
    eprintln!("c propagations   : {}", s.propagations);
    eprintln!("c pure_lit_elim  : {}", s.pure_assignments);
    eprintln!("c backtracks     : {}", s.backtracks);
    eprintln!("c elapsed        : {:.4}s", elapsed.as_secs_f64());

    match result {
        SatResult::Sat { model } => {
            println!("s SATISFIABLE");
            print!("v");
            for v in 1..=num_vars as usize {
                let lit = if model[v] { v as i32 } else { -(v as i32) };
                print!(" {lit}");
            }
            println!(" 0");
            ExitCode::from(10)        // standard SAT-Comp exit code for SAT
        }
        SatResult::Unsat => {
            println!("s UNSATISFIABLE");
            ExitCode::from(20)        // standard SAT-Comp exit code for UNSAT
        }
    }
}
