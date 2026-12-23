//! The typed data of [assetc](https://github.com/qbart/assetc): `.aschema` schemas, `.adata`
//! data files and attached structs, read, checked, written back and compiled; see
//! docs/features/schema-crate.md.
#![doc = include_str!("../README.md")]

pub mod adata;
pub mod aschema;
pub mod bin;
mod chunks;
pub mod structs;

pub use adata::DataFile;
pub use aschema::{DIALECT, Schema};
