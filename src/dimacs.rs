//! DIMACS CNF format parser.
//!
//! The format is the standard input for every SAT competition since
//! the early 90s.  A typical file looks like:
//!
//! ```text
//! c this is a comment
//! c another comment
//! p cnf 3 2
//! 1 -2 0
//! -1 2 3 0
//! ```
//!
//! Header line: `p cnf <num_vars> <num_clauses>`.
//! Each clause is a whitespace-separated list of nonzero integers
//! terminated by `0`.  Lines starting with `c` are comments.
//!
//! Our parser is permissive: ignores blank lines, allows clauses to span
//! multiple lines (common in industrial benchmarks), and reports
//! useful errors with line numbers when something is malformed.

use std::fmt;

use crate::cnf::{Clause, Formula, Literal};

#[derive(Debug)]
pub enum ParseError {
    NoHeader,
    BadHeader { line: usize, found: String },
    BadToken  { line: usize, token: String },
    VarOutOfRange { line: usize, lit: i32, num_vars: u32 },
    UnterminatedClause,
}

impl fmt::Display for ParseError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            ParseError::NoHeader =>
                write!(f, "no `p cnf` header found"),
            ParseError::BadHeader { line, found } =>
                write!(f, "line {line}: bad header `{found}` (expected `p cnf N M`)"),
            ParseError::BadToken  { line, token } =>
                write!(f, "line {line}: cannot parse token `{token}`"),
            ParseError::VarOutOfRange { line, lit, num_vars } =>
                write!(f, "line {line}: variable {} out of range (1..={num_vars})", lit.unsigned_abs()),
            ParseError::UnterminatedClause =>
                write!(f, "last clause is not terminated by `0`"),
        }
    }
}

impl std::error::Error for ParseError {}

pub fn parse(input: &str) -> Result<Formula, ParseError> {
    let mut num_vars: Option<u32> = None;
    let mut clauses: Vec<Clause>   = Vec::new();
    let mut current: Clause        = Vec::new();
    let mut header_seen = false;

    for (line_idx, raw_line) in input.lines().enumerate() {
        let line_no = line_idx + 1;
        let trimmed = raw_line.trim();
        if trimmed.is_empty() || trimmed.starts_with('c') || trimmed.starts_with('%') {
            continue;
        }
        if trimmed.starts_with('p') {
            // Header
            let mut parts = trimmed.split_whitespace();
            // `p`, `cnf`, num_vars, num_clauses
            let p   = parts.next();
            let cnf = parts.next();
            let nv  = parts.next();
            if p != Some("p") || cnf != Some("cnf") || nv.is_none() {
                return Err(ParseError::BadHeader {
                    line: line_no,
                    found: trimmed.to_string(),
                });
            }
            let nv = nv.unwrap().parse::<u32>().map_err(|_| ParseError::BadHeader {
                line: line_no,
                found: trimmed.to_string(),
            })?;
            num_vars = Some(nv);
            header_seen = true;
            continue;
        }
        if !header_seen {
            return Err(ParseError::NoHeader);
        }
        // Body: parse whitespace-separated ints
        let nv = num_vars.unwrap();
        for tok in trimmed.split_whitespace() {
            let v: i32 = tok.parse().map_err(|_| ParseError::BadToken {
                line: line_no,
                token: tok.to_string(),
            })?;
            if v == 0 {
                clauses.push(std::mem::take(&mut current));
            } else {
                if v.unsigned_abs() > nv {
                    return Err(ParseError::VarOutOfRange {
                        line: line_no,
                        lit: v,
                        num_vars: nv,
                    });
                }
                current.push(Literal::from_i32(v));
            }
        }
    }

    if !current.is_empty() {
        return Err(ParseError::UnterminatedClause);
    }
    let num_vars = num_vars.ok_or(ParseError::NoHeader)?;
    Ok(Formula { num_vars, clauses })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn simple_two_clause() {
        let input = "\
c comment
p cnf 3 2
1 -2 0
-1 2 3 0
";
        let f = parse(input).unwrap();
        assert_eq!(f.num_vars, 3);
        assert_eq!(f.num_clauses(), 2);
        assert_eq!(f.clauses[0].len(), 2);
        assert_eq!(f.clauses[1].len(), 3);
    }

    #[test]
    fn multiline_clause() {
        // The clause spans two lines, with terminator on the second
        let input = "\
p cnf 4 1
1 2
3 4 0
";
        let f = parse(input).unwrap();
        assert_eq!(f.num_clauses(), 1);
        assert_eq!(f.clauses[0].len(), 4);
    }

    #[test]
    fn rejects_missing_header() {
        let input = "1 2 0\n";
        let err = parse(input).unwrap_err();
        matches!(err, ParseError::NoHeader);
    }

    #[test]
    fn rejects_var_out_of_range() {
        let input = "p cnf 2 1\n1 2 3 0\n";
        let err = parse(input).unwrap_err();
        match err {
            ParseError::VarOutOfRange { lit: 3, num_vars: 2, .. } => {}
            other => panic!("unexpected error: {other:?}"),
        }
    }

    #[test]
    fn rejects_unterminated_clause() {
        let input = "p cnf 2 1\n1 2\n"; // no zero terminator
        let err = parse(input).unwrap_err();
        matches!(err, ParseError::UnterminatedClause);
    }

    #[test]
    fn ignores_blank_lines_and_comments() {
        let input = "\
c hi

c comment
p cnf 1 1

1 0
";
        let f = parse(input).unwrap();
        assert_eq!(f.num_clauses(), 1);
    }
}
