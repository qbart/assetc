#![doc = include_str!("../README.md")]

pub mod build;
pub mod config;
pub mod manifest;
pub mod pack;
mod project;

// One module per format, for the assetc program only; see docs/features/build-crate.md#contents.
#[doc(hidden)]
pub mod aanim;
#[doc(hidden)]
pub mod acmat;
#[doc(hidden)]
pub mod acollider;
#[doc(hidden)]
pub mod agraph;
#[doc(hidden)]
pub mod amesh;
#[doc(hidden)]
pub mod amod;
#[doc(hidden)]
pub mod atex;
#[doc(hidden)]
pub mod atlas;
#[doc(hidden)]
pub mod atree;
#[doc(hidden)]
pub mod chunks;
#[doc(hidden)]
pub mod compiled;
#[doc(hidden)]
pub mod enrich;
#[doc(hidden)]
pub mod font;
#[doc(hidden)]
pub mod gradient;
#[doc(hidden)]
pub mod hash;
#[doc(hidden)]
pub mod hdr;
#[doc(hidden)]
pub mod imagefile;
#[doc(hidden)]
pub mod material;
#[doc(hidden)]
pub mod mipmap;
#[doc(hidden)]
pub mod model;
mod msdf;
#[doc(hidden)]
pub mod noise;
#[doc(hidden)]
pub mod palette;
#[doc(hidden)]
pub mod path;
#[doc(hidden)]
pub mod plan;
#[doc(hidden)]
pub mod presets;
#[doc(hidden)]
pub mod shader;
#[doc(hidden)]
pub mod texture;
#[doc(hidden)]
pub mod texture_paint;
#[doc(hidden)]
pub mod tree;
#[doc(hidden)]
pub mod vertex_colors;

// Schemas, data files and attached structs; see docs/features/schema-crate.md.
use assetc_schema::{adata, aschema, structs};

// Color logic is the assetc-colors crate's; see docs/features/colors.md.
use assetc_colors::lut;

pub use build::{Cache, Outcome};
pub use config::{Config, Project};
pub use project::{Error, Packed};
