use crate::*;
use std::path::PathBuf;

impl Runtime {
    /// Page/system/staff structure from a completed import or check snapshot.
    pub fn layout(&self, args: LayoutArgs) -> Result<LayoutOutcome> {
        let limit = args.limit.unwrap_or(5);
        if !(1..=50).contains(&limit) {
            return Err(invalid("layout limit must be 1..50"));
        }
        let (job, result) = self.library.checked_job(args.job_id)?;
        let snapshot = self
            .library
            .job_snapshot(job.job_id)?
            .ok_or_else(|| storage("layout source snapshot is missing"))?;
        let layout = self.score_layout(&snapshot, &result.render)?;
        let pages = layout
            .pages
            .iter()
            .map(|page| {
                let mapped = page
                    .systems
                    .iter()
                    .enumerate()
                    .map(|(system_index, _)| system_measure_range(&layout, page.page, system_index))
                    .collect::<Vec<_>>();
                let measure_mapping = if mapped.is_empty() {
                    MeasurementCapability::None
                } else if mapped.iter().all(Option::is_some) {
                    MeasurementCapability::Complete
                } else if mapped.iter().any(Option::is_some) {
                    MeasurementCapability::Partial
                } else {
                    MeasurementCapability::None
                };
                LayoutPage {
                    page: page.page,
                    view_box: page.view_box.map(|b| GeometryBounds {
                        x0: b.x0,
                        y0: b.y0,
                        x1: b.x1,
                        y1: b.y1,
                    }),
                    staff_space: page.staff_space,
                    systems: page
                        .systems
                        .iter()
                        .zip(mapped)
                        .map(|(system, range)| LayoutSystem {
                            top: system.top,
                            bot: system.bot,
                            bars: measure_count(system),
                            measure_start: range.map(|range| range.0),
                            measure_end: range.map(|range| range.1),
                            staves: system
                                .staves
                                .iter()
                                .map(|staff| LayoutStaff {
                                    top: staff.top,
                                    bot: staff.bot,
                                    x0: staff.x0,
                                    x1: staff.x1,
                                })
                                .collect(),
                        })
                        .collect(),
                    capability: page.capability,
                    measure_mapping,
                    reason: page.reason.clone(),
                }
            })
            .collect::<Vec<_>>();
        let measure_mapping = if pages.is_empty() {
            MeasurementCapability::None
        } else if pages
            .iter()
            .all(|page| page.measure_mapping == MeasurementCapability::Complete)
        {
            MeasurementCapability::Complete
        } else if pages
            .iter()
            .any(|page| page.measure_mapping != MeasurementCapability::None)
        {
            MeasurementCapability::Partial
        } else {
            MeasurementCapability::None
        };
        let page_count = pages.len();
        if args.offset > page_count {
            return Err(invalid("layout offset exceeds page count"));
        }
        let end = args.offset.saturating_add(limit).min(page_count);
        Ok(LayoutOutcome {
            job_id: args.job_id,
            document_id: snapshot.document_id(),
            source_hash: snapshot.source_hash().clone(),
            page_count,
            system_count: pages.iter().map(|page| page.systems.len()).sum(),
            staff_count: pages
                .iter()
                .flat_map(|page| &page.systems)
                .map(|system| system.staves.len())
                .sum(),
            measure_mapping,
            offset: args.offset,
            next_offset: (end < page_count).then_some(end),
            pages: pages.into_iter().skip(args.offset).take(limit).collect(),
        })
    }

    /// Compare immutable snapshots belonging to the same document.
    pub fn compare_renders(
        &self,
        left: ContentHash,
        right: ContentHash,
    ) -> Result<ScoreComparison> {
        let start = std::time::Instant::now();
        let mut phase = "snapshot";
        let mut fields = serde_json::json!({});
        let result = (|| -> Result<ScoreComparison> {
            let a = self.library.render_snapshot(&left)?;
            fields["documentId"] = serde_json::json!(a.document_id());
            let b = self.library.render_snapshot(&right)?;
            if a.document_id() != b.document_id() {
                return Err(invalid("comparison requires renders of the same score"));
            }
            let (status, differences, page_differences) = if a.source_hash() == b.source_hash() {
                (AnalysisStatus::Complete, Vec::new(), Vec::new())
            } else {
                let x = self.score_index(&a);
                let y = self.score_index(&b);
                let (status, differences) = ossia_score::compare_measures(&x, &y);
                phase = "layout";
                let left_layout = self.score_layout(&a, &self.library.render(&left)?.1)?;
                let right_layout = self.score_layout(&b, &self.library.render(&right)?.1)?;
                fields["leftPages"] = serde_json::json!(left_layout.pages.len());
                fields["rightPages"] = serde_json::json!(right_layout.pages.len());
                match ossia_score::compare_pages(
                    (&x, &left_layout),
                    (&y, &right_layout),
                    &differences,
                ) {
                    Some(pages) => (status, differences, pages),
                    None => {
                        fields["phase"] = serde_json::json!("pages");
                        (AnalysisStatus::Partial, differences, Vec::new())
                    }
                }
            };
            Ok(ScoreComparison {
                page_differences,
                left_key: left,
                right_key: right,
                status,
                differences,
            })
        })();
        let elapsed = start.elapsed().as_millis() as u64;
        fields["durationMs"] = serde_json::json!(elapsed);
        let level = match &result {
            Err(error) => {
                fields["phase"] = serde_json::json!(phase);
                fields["errorCode"] = serde_json::json!(error.code);
                "warn"
            }
            Ok(comparison) => {
                let mut left_count = 0u64;
                let mut right_count = 0u64;
                for diff in &comparison.differences {
                    if diff.kind != DifferenceKind::RightOnly {
                        left_count += u64::from(diff.left.end - diff.left.start) + 1;
                    }
                    if diff.kind != DifferenceKind::LeftOnly {
                        right_count += u64::from(diff.right.end - diff.right.start) + 1;
                    }
                }
                fields["leftMeasures"] = serde_json::json!(left_count);
                fields["rightMeasures"] = serde_json::json!(right_count);
                fields["pageOnlyCount"] = serde_json::json!(comparison
                    .page_differences
                    .iter()
                    .filter(|p| p.measure_index.is_none())
                    .count());
                fields["status"] = serde_json::json!(comparison.status);
                if elapsed >= 1000 || comparison.status != AnalysisStatus::Complete {
                    "warn"
                } else {
                    "debug"
                }
            }
        };
        crate::diagnostics::event(level, "comparison.finished", fields);
        result
    }

    pub fn geometry(&self, key: &ContentHash) -> Result<RenderGeometry> {
        let (_, manifest) = self.library.render(key)?;
        let snapshot = self.library.render_snapshot(key)?;
        Ok(RenderGeometry {
            render_key: key.clone(),
            source_hash: manifest.source_hash.clone(),
            pages: self.score_geometry(&snapshot, &manifest)?.pages.clone(),
        })
    }

    pub fn playback(&self, key: &ContentHash) -> Result<ScorePlayback> {
        self.cached_playback(key)
            .map(|playback| playback.as_ref().clone())
    }

    /// Resolve a recorded output, never a caller-supplied filesystem path.
    pub fn export_location(&self, job: JobId) -> Result<PathBuf> {
        self.verified_export(job).map(|(path, _, _)| path)
    }

    /// Read a recorded output after verifying its path, size and content hash.
    pub fn export_bytes(&self, job: JobId) -> Result<(OutputOutcome, Vec<u8>)> {
        self.verified_export(job)
            .map(|(_, outcome, bytes)| (outcome, bytes))
    }

    /// Resolve and verify one file from a crop batch.
    pub fn export_location_at(&self, job: JobId, index: usize) -> Result<PathBuf> {
        self.verified_export_at(job, index).map(|(path, _, _)| path)
    }

    /// Read and verify one file from a crop batch.
    pub fn export_bytes_at(&self, job: JobId, index: usize) -> Result<(String, Vec<u8>)> {
        self.verified_export_at(job, index)
            .map(|(_, media_type, bytes)| (media_type, bytes))
    }

    fn verified_export(&self, job: JobId) -> Result<(PathBuf, OutputOutcome, Vec<u8>)> {
        let job = self.library.get_job(job)?;
        if job.kind != "output" || job.state != JobState::Done {
            return Err(invalid(
                "only completed outputs can be downloaded or opened",
            ));
        }
        let outcome: OutputOutcome =
            decode(job.result.ok_or_else(|| storage("output result missing"))?)?;
        let path = PathBuf::from(&outcome.path);
        let meta = std::fs::symlink_metadata(&path).map_err(storage)?;
        if !path.is_absolute() || !meta.is_file() || meta.file_type().is_symlink() {
            return Err(storage("output is no longer a regular file"));
        }
        let bytes = std::fs::read(&path).map_err(storage)?;
        if bytes.len() as u64 != outcome.bytes || ContentHash::of(&bytes) != outcome.sha256 {
            return Err(storage("output changed since it was saved"));
        }
        Ok((path, outcome, bytes))
    }

    fn verified_export_at(&self, job: JobId, index: usize) -> Result<(PathBuf, String, Vec<u8>)> {
        let job = self.library.get_job(job)?;
        if job.kind != "output" || job.state != JobState::Done {
            return Err(invalid(
                "only completed outputs can be downloaded or opened",
            ));
        }
        let result = job.result.ok_or_else(|| storage("output result missing"))?;
        if result.get("files").is_none() {
            return Err(invalid("output is not a crop batch"));
        }
        let batch: OutputBatchOutcome =
            serde_json::from_value(result).map_err(|error| invalid(error.to_string()))?;
        let file = batch
            .files
            .get(index)
            .ok_or_else(|| invalid("output file index is outside the batch"))?;
        let path = PathBuf::from(&file.path);
        let meta = std::fs::symlink_metadata(&path).map_err(storage)?;
        if !path.is_absolute() || !meta.is_file() || meta.file_type().is_symlink() {
            return Err(storage("output is no longer a regular file"));
        }
        let bytes = std::fs::read(&path).map_err(storage)?;
        if bytes.len() as u64 != file.bytes || ContentHash::of(&bytes) != file.sha256 {
            return Err(storage("output changed since it was saved"));
        }
        Ok((path, file.media_type.clone(), bytes))
    }

    pub fn reveal_export(&self, job: JobId) -> Result<()> {
        let path = self.export_location(job)?;
        self.reveal_path(&path)
    }

    pub fn reveal_export_at(&self, job: JobId, index: usize) -> Result<()> {
        let path = self.export_location_at(job, index)?;
        self.reveal_path(&path)
    }

    fn reveal_path(&self, path: &std::path::Path) -> Result<()> {
        #[cfg(target_os = "macos")]
        let status = std::process::Command::new("/usr/bin/open")
            .arg("-R")
            .arg(path)
            .status();
        #[cfg(target_os = "windows")]
        let status = std::process::Command::new("explorer.exe")
            .arg(
                path.parent()
                    .ok_or_else(|| invalid("export has no parent"))?,
            )
            .status();
        #[cfg(not(any(target_os = "macos", target_os = "windows")))]
        let status = std::process::Command::new("xdg-open")
            .arg(
                path.parent()
                    .ok_or_else(|| invalid("export has no parent"))?,
            )
            .status();
        if !status.map_err(storage)?.success() {
            return Err(AppError::new(
                ErrorCode::RuntimeUnavailable,
                "file manager could not open the export location",
            ));
        }
        Ok(())
    }
}

fn system_measure_range(
    layout: &ossia_score::ScoreLayout,
    page: u32,
    system_index: usize,
) -> Option<(u32, u32)> {
    let mut range: Option<(u32, u32)> = None;
    for column in layout
        .columns
        .iter()
        .filter(|column| column.page == page && column.system_index == system_index)
    {
        let start = column.measure_start?;
        let end = column.measure_end?;
        match range {
            None => range = Some((start, end)),
            Some((_, previous_end)) if previous_end.checked_add(1) == Some(start) => {
                range = Some((range.unwrap().0, end));
            }
            Some(_) => return None,
        }
    }
    range
}

fn measure_count(system: &ossia_score::SystemGeometry) -> usize {
    system.bar_xs.len().saturating_sub(1)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn system(bar_xs: Vec<f64>) -> ossia_score::SystemGeometry {
        ossia_score::SystemGeometry {
            top: 0.,
            bot: 1.,
            staves: Vec::new(),
            bar_xs,
        }
    }

    #[test]
    fn barline_counts_become_measure_intervals() {
        for (barlines, expected) in [(2, 1), (3, 2), (4, 3), (5, 4)] {
            let xs = (0..barlines).map(f64::from).collect();
            assert_eq!(measure_count(&system(xs)), expected);
        }
    }

    #[test]
    fn measure_ranges_require_contiguous_mapped_columns() {
        let column = |column_index, measure_start, measure_end| ossia_score::MeasureColumn {
            page: 1,
            system_index: 0,
            column_index,
            x0: column_index as f64,
            x1: column_index as f64 + 1.,
            measure_start,
            measure_end,
        };
        let mut layout = ossia_score::ScoreLayout {
            source_hash: ContentHash::of(b"layout"),
            pages: Vec::new(),
            columns: vec![
                column(0, Some(1), Some(1)),
                column(1, Some(2), Some(2)),
                column(2, Some(3), Some(3)),
            ],
            capability: LocationCapability::Measure,
            reason: None,
        };
        assert_eq!(system_measure_range(&layout, 1, 0), Some((1, 3)));
        layout.columns[1].measure_start = None;
        assert_eq!(system_measure_range(&layout, 1, 0), None);
        layout.columns[1].measure_start = Some(4);
        assert_eq!(system_measure_range(&layout, 1, 0), None);
    }
}
