//! The metadata of many scores, searched and cached together: music21's
//! `metadata.bundles`.
//!
//! A [`MetadataBundle`] maps a key made from each score's corpus path to a
//! [`MetadataEntry`]: where the score is and its [`RichMetadata`]. music21
//! keeps the bundle of each corpus as a gzipped pickle; [`MetadataBundle::
//! from_cache`] reads the pickle music21 writes and [`MetadataBundle::
//! to_cache`] writes one music21 reads. Compressing is the caller's.
//!
//! ```
//! use music21::metadata::Metadata;
//! use music21::metadata::bundles::{MetadataBundle, MetadataEntry};
//! use music21::metadata::rich::{RichMetadata, RichQuery};
//!
//! let mut metadata = Metadata::new();
//! metadata.add_contributor("composer", "Arcangelo Corelli");
//! let mut bundle = MetadataBundle::new(None);
//! bundle.insert(MetadataEntry::new("corelli/opus3no1/1grave.xml", None, Some(RichMetadata::of(metadata))));
//!
//! let found = bundle.search(&RichQuery::Text("corelli"), Some("composer"), &[]);
//! assert_eq!(found.keys(), ["corelli_opus3no1_1grave_xml"]);
//!
//! let read = MetadataBundle::from_cache(&bundle.to_cache())?;
//! assert_eq!(read.len(), 1);
//! # Ok::<(), music21::Error>(())
//! ```

use std::collections::HashMap;
use std::path::Path;
use std::sync::Arc;

use super::primitives::{Contributor, Date, DateKind, DatePart, DatePrimitive, Relevance, Text};
use super::rich::{RichMetadata, RichQuery};
use super::{MetadataContent, MetadataValue};
use crate::common::numbertools::OffsetQL;
use crate::common::pickle::{Construction, Pickle, PickleValue, ValueId};
use crate::defaults::IntegerType;
use crate::error::Result;

/// The module music21 defines bundles in, which its cache names.
const BUNDLES_MODULE: &str = "music21.metadata.bundles";
/// The module music21 defines `RichMetadata` and `AmbitusShort` in.
const METADATA_MODULE: &str = "music21.metadata";
/// The module music21 defines its metadata primitives in.
const PRIMITIVES_MODULE: &str = "music21.metadata.primitives";

/// How a path was given to [`corpus_path_to_key`]: music21 reads a
/// `pathlib.Path` by its parts and a string by its text.
#[derive(Clone, Copy, Debug)]
pub enum KeySource<'a> {
    /// A path, and the corpus directory it is read relative to where it
    /// lies inside it.
    Path {
        /// The path.
        path: &'a Path,
        /// music21's `common.getSourceFilePath() / 'corpus'`.
        corpus: Option<&'a Path>,
    },
    /// A string.
    Text(&'a str),
}

/// One score in a bundle: music21's `MetadataEntry`.
#[derive(Clone, Debug, PartialEq)]
pub struct MetadataEntry {
    /// Where the score is, usually relative to the corpus directory.
    pub source_path: String,
    /// Which score of an opus it is, where it is one.
    pub number: Option<String>,
    /// Its metadata; nothing for the stand-in a whole opus is filed under.
    pub metadata: Option<RichMetadata>,
    /// The corpus it came from.
    pub corpus_name: String,
}

impl MetadataEntry {
    /// An entry of no named corpus.
    pub fn new(
        source_path: impl Into<String>,
        number: Option<String>,
        metadata: Option<RichMetadata>,
    ) -> Self {
        Self {
            source_path: source_path.into(),
            number,
            metadata,
            corpus_name: String::new(),
        }
    }
}

/// Which set of keys a combination of two bundles keeps.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SetOperation {
    /// Keys in either.
    Union,
    /// Keys in both.
    Intersection,
    /// Keys in the first alone.
    Difference,
    /// Keys in one alone.
    SymmetricDifference,
}

/// The metadata of many scores, filed by key in the order they were
/// filed: music21's `MetadataBundle`.
///
/// Entries are shared, not copied, between a bundle and what is searched
/// or combined out of it, so two bundles hold the same entries where
/// music21's would hold the same objects.
#[derive(Clone, Debug, Default)]
pub struct MetadataBundle {
    name: Option<String>,
    entries: Vec<(String, Arc<MetadataEntry>)>,
    index: HashMap<String, usize>,
}

impl PartialEq for MetadataBundle {
    /// The same entries under the same keys in the same order, as music21
    /// compares two bundles' `OrderedDict`s of the same objects.
    fn eq(&self, other: &Self) -> bool {
        self.entries.len() == other.entries.len()
            && self
                .entries
                .iter()
                .zip(&other.entries)
                .all(|(left, right)| left.0 == right.0 && Arc::ptr_eq(&left.1, &right.1))
    }
}

impl MetadataBundle {
    /// An empty bundle, of the corpus `name` or of none.
    pub fn new(name: Option<String>) -> Self {
        Self {
            name,
            ..Self::default()
        }
    }
}

/// Reads music21's pickled objects into the crate's.
struct CacheReader<'a> {
    pickle: &'a Pickle,
}

impl CacheReader<'_> {}

/// Writes the crate's objects as music21 pickles its own.
#[derive(Default)]
struct CacheWriter {
    pickle: Pickle,
    none: Option<ValueId>,
}

impl CacheWriter {}
