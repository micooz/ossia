use super::*;
use ossia_ly2xml::{ExportOptions, MAX_NOTATION_BYTES};
use std::fs;

impl Engine {
    /// Export one engravable score snapshot as uncompressed MusicXML 4.0.
    pub fn export_musicxml(
        &self,
        snapshot: &SourceSnapshot,
        context: &RunContext,
    ) -> Result<Vec<u8>, AppError> {
        self.export_musicxml_with_options(snapshot, context, false)
    }

    /// Optionally omit orphan slur endpoints and record each omission in XML metadata.
    pub fn export_musicxml_with_options(
        &self,
        snapshot: &SourceSnapshot,
        context: &RunContext,
        omit_unpaired_slurs: bool,
    ) -> Result<Vec<u8>, AppError> {
        Ok(self
            .export_musicxml_report(snapshot, context, omit_unpaired_slurs)?
            .musicxml)
    }

    /// Export the score and return its source-located notation warnings.
    pub fn export_musicxml_report(
        &self,
        snapshot: &SourceSnapshot,
        context: &RunContext,
        omit_unpaired_slurs: bool,
    ) -> Result<MusicXmlExport, AppError> {
        context.check()?;
        let original = snapshot.source();
        source::validate(original, &self.root, &self.version)?;
        let derived = source::unchanged(original);
        let scratch = Scratch::new(&self.scratch_root)?;
        fs::write(scratch.path().join("score.ly"), &derived.text).map_err(io_error)?;
        fs::write(
            scratch.path().join("extract.ily"),
            ossia_ly2xml::EXTRACT_ILY,
        )
        .map_err(io_error)?;
        fs::write(
            scratch.path().join("tablature.ily"),
            ossia_ly2xml::TABLATURE_ILY,
        )
        .map_err(io_error)?;
        // The extractor needs original source positions for warnings. Pass
        // automatic marks as coordinates instead of rewriting the input file.
        let mut wrapper = String::from("\\version \"2.26.0\"\n\\include \"extract.ily\"\n");
        let map = ossia_score::SourceMap::new(original);
        for byte in ossia_score::automatic_staccatos(original) {
            let pos = map.position(byte)?;
            wrapper.push_str(&format!(
                "#(hash-set! ossia-xml-auto-staccatos '({} {}) #t)\n",
                pos.line,
                pos.column - 1
            ));
        }
        wrapper.push_str("\\include \"score.ly\"\n");
        fs::write(scratch.path().join("export.ly"), wrapper).map_err(io_error)?;
        let output = self.run(
            "lilypond",
            &[
                "-dno-print-pages",
                "-dpoint-and-click=#f",
                "-o",
                "score",
                "export.ly",
            ],
            &scratch,
            context,
        )?;
        if !output.success {
            let diagnostics = diagnostics::parse(
                &output.log,
                scratch.path(),
                &self.root,
                Some(&derived),
                Some(original),
            );
            return Err(AppError {
                code: ErrorCode::CompileFailed,
                message: "LilyPond could not extract MusicXML notation".into(),
                detail: Some(serde_json::json!({"diagnostics": diagnostics})),
            });
        }

        let path = scratch.path().join("notation.jsonl");
        let metadata = fs::symlink_metadata(&path).map_err(io_error)?;
        if !metadata.is_file() || metadata.len() > MAX_NOTATION_BYTES {
            return Err(failure(
                "output-limit",
                "invalid or oversized MusicXML event stream",
            ));
        }
        let data = fs::read_to_string(path).map_err(io_error)?;
        ossia_ly2xml::convert_with_check(
            original,
            &data,
            ExportOptions {
                omit_unpaired_slurs,
            },
            || context.check(),
        )
    }
}
