//! Deterministic compilation of IR to SMT-LIB 2 and Lean 4, and strict reading of solver/prover output.
//! Running the tools is the host's job (sandboxed); this crate never executes anything.

pub mod candidates;
pub mod investigation;
pub mod lean;
pub mod smt;
