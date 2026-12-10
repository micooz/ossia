//! Native homr image analysis and ONNX inference.
//!
//! Image analysis, symbol decoding and MusicXML generation are adapted from
//! homr-rs (AGPL-3.0-only), commit 5a781a1b77e9a767c1769209b5141fdf3a493630.

mod braces;
mod contours;
mod ellipse;
mod geom;
mod inference;
mod input;
pub use input::{recognize_raster_pages, recognize_raster_pages_with_model_files};
mod multipage;
mod musicxml;
mod npmath;
mod page;
mod polygon;
mod preprocess;
mod raster;
mod rational;
mod score;
mod sintable;
mod staff;
mod staff_image;
mod symbols;
mod systems;
mod tokens;
mod triplets;
mod warp;
