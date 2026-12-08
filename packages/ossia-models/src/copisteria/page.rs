//! Run the local detector and context model for one grayscale page.
//! Copisteria: Copyright 2026 KobiMusic, Apache-2.0; MusicOCR: MIT.
use super::{
    assign_staff, box_staves, build_box_systems, build_ink_systems, fill_box_gaps, ink_mask,
    ink_staves, interpret_context, merge_detections, missed_bar_lines, page_features, read_context,
    snap_box_bars, systems::build_ink_systems_with_cuts, unframe_page, BoxStaff, BoxSystem,
    Evidence, ModelMetadata, Reading, Symbol, SymbolDetector,
};
use anyhow::{Context, Result};
use std::{collections::BTreeMap, path::Path};

/// Model sessions shared between pages of one recognition job.
pub struct PageRecognizer {
    detector: SymbolDetector,
    evidence: Evidence,
    metadata: ModelMetadata,
}

/// Positioned symbols and context readings for a page.
pub struct RecognizedPage {
    pub ink_layout: bool,
    /// Whether a second layout pass inserted missed measure boundaries.
    pub revised: bool,
    pub symbols: Vec<Symbol>,
    pub staves: Vec<BoxStaff>,
    pub systems: Vec<BoxSystem>,
    pub readings: BTreeMap<usize, Reading>,
}

impl PageRecognizer {
    /// Load the pinned detector, context model and taxonomy from a local directory.
    pub fn load(models: &Path) -> Result<Self> {
        Ok(Self {
            detector: SymbolDetector::load(models)?,
            evidence: Evidence::load(models)?,
            metadata: ModelMetadata::load(models)?,
        })
    }

    /// Recognize a grayscale page, choosing ink or measure-box layout.
    pub fn recognize_page(
        &mut self,
        gray: &[u8],
        width: usize,
        height: usize,
    ) -> Result<RecognizedPage> {
        self.recognize(gray, width, height, false)
    }

    /// Recognize a grayscale page using the measure-box layout path.
    pub fn recognize_box_page(
        &mut self,
        gray: &[u8],
        width: usize,
        height: usize,
    ) -> Result<RecognizedPage> {
        self.recognize(gray, width, height, true)
    }

    fn recognize(
        &mut self,
        gray: &[u8],
        width: usize,
        height: usize,
        force_box: bool,
    ) -> Result<RecognizedPage> {
        let (detections, _) = profile!(
            "detect-page",
            self.detector.detect_page(gray, width, height)
        )?;
        let mut symbols = merge_detections(&detections, &self.metadata)?;
        let unframed = unframe_page(gray, width, height)?;
        let mask = ink_mask(&unframed, width, height)?;
        let selected = if force_box {
            None
        } else {
            ink_staves(&unframed, width, height, &symbols, &self.metadata)?
        };
        let (staves, systems, ink_layout) = if let Some(mut staves) = selected {
            let systems =
                build_ink_systems(&mut symbols, &mut staves, &mask, &unframed, &self.metadata)?;
            (staves, systems, true)
        } else {
            let mut staves = box_staves(&symbols, &self.metadata)?;
            fill_box_gaps(&mut symbols, &mut staves, &self.metadata)?;
            snap_box_bars(&mut symbols, &mut staves, &self.metadata)?;
            let systems =
                build_box_systems(&mut symbols, &mut staves, &mask, &unframed, &self.metadata)?;
            (staves, systems, false)
        };
        assign_staff(&mut symbols, &staves, &self.metadata)?;
        let batch = page_features(&symbols, &staves, &systems, &self.metadata)?;
        let context = profile!(
            "context",
            read_context(&mut self.evidence, &batch, systems.len())
        )?;
        let readings = interpret_context(&symbols, &context, &self.metadata)?;
        if ink_layout {
            let cuts = missed_bar_lines(&symbols, &staves, &systems, &readings, &mask)?;
            if !cuts.is_empty() {
                let mut revised_symbols = merge_detections(&detections, &self.metadata)?;
                let mut revised_staves =
                    ink_staves(&unframed, width, height, &revised_symbols, &self.metadata)?
                        .context("Copisteria ink layout changed during revision")?;
                let revised_systems = build_ink_systems_with_cuts(
                    &mut revised_symbols,
                    &mut revised_staves,
                    &mask,
                    &unframed,
                    &self.metadata,
                    &cuts,
                )?;
                assign_staff(&mut revised_symbols, &revised_staves, &self.metadata)?;
                let batch = page_features(
                    &revised_symbols,
                    &revised_staves,
                    &revised_systems,
                    &self.metadata,
                )?;
                let context = profile!(
                    "context-revised",
                    read_context(&mut self.evidence, &batch, revised_systems.len())
                )?;
                let revised_readings =
                    interpret_context(&revised_symbols, &context, &self.metadata)?;
                return Ok(RecognizedPage {
                    ink_layout,
                    revised: true,
                    symbols: revised_symbols,
                    staves: revised_staves,
                    systems: revised_systems,
                    readings: revised_readings,
                });
            }
        }
        Ok(RecognizedPage {
            ink_layout,
            revised: false,
            symbols,
            staves,
            systems,
            readings,
        })
    }

    /// Model taxonomy used to interpret recognised pages.
    pub fn metadata(&self) -> &ModelMetadata {
        &self.metadata
    }
}
