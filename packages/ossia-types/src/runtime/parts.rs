use super::*;

/// Parts to notate after MIDI decoding or audio transcription.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize, JsonSchema, TS)]
#[serde(rename_all = "lowercase")]
pub enum PartSelection {
    #[default]
    All,
    /// Shorthand for including only the percussion family.
    Drums,
    #[serde(untagged)]
    Filter(PartFilter),
}

/// An omitted include selects everything. Matching exclusions always win.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize, JsonSchema, TS)]
#[serde(deny_unknown_fields)]
pub struct PartFilter {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub include: Option<PartCriteria>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub exclude: Option<PartCriteria>,
}

/// Match every specified field and any value within each field. Indices are zero-based.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize, JsonSchema, TS)]
#[serde(deny_unknown_fields)]
pub struct PartCriteria {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub tracks: Option<Vec<usize>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub channels: Option<Vec<u8>>,
    /// Melodic programs only. A missing program change means program 0.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub programs: Option<Vec<u8>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub families: Option<Vec<InstrumentFamily>>,
}

impl PartCriteria {
    fn matches(&self, track: usize, channel: u8, program: Option<u8>) -> bool {
        self.tracks.as_ref().is_none_or(|v| v.contains(&track))
            && self.channels.as_ref().is_none_or(|v| v.contains(&channel))
            && self.programs.as_ref().is_none_or(|v| {
                !is_percussion_channel(channel) && v.contains(&program.unwrap_or(0))
            })
            && self.families.as_ref().is_none_or(|v| {
                InstrumentFamily::from_midi(channel, program).is_some_and(|f| v.contains(&f))
            })
    }

    fn validate(&self) -> Result<(), AppError> {
        if *self == Self::default()
            || self.tracks.as_ref().is_some_and(Vec::is_empty)
            || self.channels.as_ref().is_some_and(Vec::is_empty)
            || self.programs.as_ref().is_some_and(Vec::is_empty)
            || self.families.as_ref().is_some_and(Vec::is_empty)
        {
            return Err(AppError::invalid(
                "partSelection criteria must contain nonempty lists",
            ));
        }
        if self.channels.iter().flatten().any(|&v| v > 15)
            || self.programs.iter().flatten().any(|&v| v > 127)
        {
            return Err(AppError::invalid(
                "partSelection requires channels 0–15 and programs 0–127",
            ));
        }
        Ok(())
    }
}

impl PartFilter {
    /// Test an attack before quantization or merging multiple tracks.
    pub fn includes(&self, track: usize, channel: u8, program: Option<u8>) -> bool {
        let matches = |criteria: &PartCriteria| criteria.matches(track, channel, program);
        self.include.as_ref().is_none_or(matches) && !self.exclude.as_ref().is_some_and(matches)
    }
}

impl PartSelection {
    /// Normalize protocol shortcuts once before matching individual attacks.
    pub fn into_filter(self) -> PartFilter {
        match self {
            Self::All => PartFilter::default(),
            Self::Filter(filter) => filter,
            Self::Drums => PartFilter {
                include: Some(PartCriteria {
                    families: Some(vec![InstrumentFamily::Percussion]),
                    ..Default::default()
                }),
                exclude: None,
            },
        }
    }

    /// Reject empty clauses and out-of-range MIDI values before reading input.
    pub fn validate(&self) -> Result<(), AppError> {
        if let Self::Filter(filter) = self {
            if filter.include.is_none() && filter.exclude.is_none() {
                return Err(AppError::invalid(
                    "partSelection requires include or exclude",
                ));
            }
            for criteria in filter.include.iter().chain(&filter.exclude) {
                criteria.validate()?;
            }
        }
        Ok(())
    }
}
