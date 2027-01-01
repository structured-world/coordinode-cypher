#![doc = include_str!("../README.md")]
#![forbid(unsafe_code)]
#![cfg_attr(not(feature = "std"), no_std)]
extern crate alloc;
pub mod cypher;
pub mod function;
pub mod syntax;
pub use cypher::{ParseError, Query, analyze, parse};
