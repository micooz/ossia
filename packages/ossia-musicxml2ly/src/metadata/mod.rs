//! Ordered MusicXML text values and contributor roles for score headers.

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct MetadataValue {
    text: String,
    role: Option<String>,
}

impl MetadataValue {
    pub fn new(text: impl Into<String>) -> Self {
        Self {
            text: text.into(),
            role: None,
        }
    }

    pub fn with_role(text: impl Into<String>, role: impl Into<String>) -> Self {
        Self {
            text: text.into(),
            role: Some(role.into()),
        }
    }

    pub fn text(&self) -> &str {
        &self.text
    }
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
#[must_use]
pub struct Metadata {
    entries: Vec<(String, Vec<MetadataValue>)>,
}

impl Metadata {
    /// Metadata with nothing in it.
    ///
    /// music21's own constructor starts with its version under `software`;
    /// this one starts empty, and a caller who wants a software line adds it.
    pub fn new() -> Self {
        Self::default()
    }

    /// Adds a value under a unique name, after any it already has.
    pub fn add(&mut self, unique_name: impl Into<String>, value: MetadataValue) {
        let unique_name = unique_name.into();
        match self
            .entries
            .iter_mut()
            .find(|(name, _)| *name == unique_name)
        {
            Some((_, values)) => values.push(value),
            None => self.entries.push((unique_name, vec![value])),
        }
    }

    /// Adds a value that is only text.
    pub fn add_text(&mut self, unique_name: impl Into<String>, text: impl Into<String>) {
        self.add(unique_name, MetadataValue::new(text));
    }

    /// Replaces every value under a unique name.
    pub fn set(&mut self, unique_name: impl Into<String>, values: Vec<MetadataValue>) {
        let unique_name = unique_name.into();
        self.entries.retain(|(name, _)| *name != unique_name);
        if !values.is_empty() {
            self.entries.push((unique_name, values));
        }
    }

    /// Every value under a unique name, in the order they were added.
    pub fn get(&self, unique_name: &str) -> &[MetadataValue] {
        self.entries
            .iter()
            .find(|(name, _)| name == unique_name)
            .map_or(&[], |(_, values)| values.as_slice())
    }

    /// Join title values, restoring articles written after a comma.
    pub fn title_text(&self, unique_name: &str) -> Option<String> {
        let values = self.get(unique_name);
        if values.is_empty() {
            return None;
        }
        let titles: Vec<_> = values
            .iter()
            .map(|value| {
                crate::text::prepend_article(value.text(), None)
                    .unwrap_or_else(|_| value.text().to_string())
            })
            .collect();
        Some(titles.join(", "))
    }
}

pub fn is_contributor_unique_name(unique_name: &str) -> bool {
    STANDARD_PROPERTIES
        .iter()
        .any(|(name, _, contributor)| *contributor && *name == unique_name)
}

pub const STANDARD_PROPERTIES: [(&str, &str, bool); 131] = [
    ("abstract", "dcterms:abstract", false),
    ("accessRights", "dcterms:accessRights", false),
    ("alternativeTitle", "dcterms:alternative", false),
    ("audience", "dcterms:audience", false),
    ("dateAvailable", "dcterms:available", false),
    (
        "bibliographicCitation",
        "dcterms:bibliographicCitation",
        false,
    ),
    ("conformsTo", "dcterms:conformsTo", false),
    ("dateCreated", "dcterms:created", false),
    ("otherDate", "dcterms:date", false),
    ("dateAccepted", "dcterms:dateAccepted", false),
    ("dateCopyrighted", "dcterms:dateCopyrighted", false),
    ("dateSubmitted", "dcterms:dateSubmitted", false),
    ("description", "dcterms:description", false),
    ("educationLevel", "dcterms:educationLevel", false),
    ("extent", "dcterms:extent", false),
    ("format", "dcterms:format", false),
    ("hasFormat", "dcterms:hasFormat", false),
    ("hasPart", "dcterms:hasPart", false),
    ("hasVersion", "dcterms:hasVersion", false),
    ("identifier", "dcterms:identifier", false),
    ("instructionalMethod", "dcterms:instructionalMethod", false),
    ("isFormatOf", "dcterms:isFormatOf", false),
    ("isPartOf", "dcterms:isPartOf", false),
    ("isReferencedBy", "dcterms:isReferencedBy", false),
    ("isReplacedBy", "dcterms:isReplacedBy", false),
    ("isRequiredBy", "dcterms:isRequiredBy", false),
    ("dateIssued", "dcterms:issued", false),
    ("isVersionOf", "dcterms:isVersionOf", false),
    ("language", "dcterms:language", false),
    ("license", "dcterms:license", false),
    ("medium", "dcterms:medium", false),
    ("dateModified", "dcterms:modified", false),
    ("provenance", "dcterms:provenance", false),
    ("publisher", "dcterms:publisher", true),
    ("references", "dcterms:references", false),
    ("relation", "dcterms:relation", false),
    ("replaces", "dcterms:replaces", false),
    ("requires", "dcterms:requires", false),
    ("copyright", "dcterms:rights", false),
    ("rightsHolder", "dcterms:rightsHolder", true),
    ("source", "dcterms:source", false),
    ("subject", "dcterms:subject", false),
    ("tableOfContents", "dcterms:tableOfContents", false),
    ("title", "dcterms:title", false),
    ("type", "dcterms:type", false),
    ("dateValid", "dcterms:valid", false),
    ("adapter", "marcrel:ADP", true),
    ("analyst", "marcrel:ANL", true),
    ("annotator", "marcrel:ANN", true),
    ("arranger", "marcrel:ARR", true),
    ("quotationsAuthor", "marcrel:AQT", true),
    ("afterwordAuthor", "marcrel:AFT", true),
    ("dialogAuthor", "marcrel:AUD", true),
    ("introductionAuthor", "marcrel:AUI", true),
    ("calligrapher", "marcrel:CLL", true),
    ("collaborator", "marcrel:CLB", true),
    ("collotyper", "marcrel:CLT", true),
    ("commentaryAuthor", "marcrel:CWT", true),
    ("compiler", "marcrel:COM", true),
    ("composer", "marcrel:CMP", true),
    ("conceptor", "marcrel:CCP", true),
    ("conductor", "marcrel:CND", true),
    ("otherContributor", "marcrel:CTB", true),
    ("editor", "marcrel:EDT", true),
    ("engraver", "marcrel:EGR", true),
    ("etcher", "marcrel:ETR", true),
    ("illuminator", "marcrel:ILU", true),
    ("illustrator", "marcrel:ILL", true),
    ("instrumentalist", "marcrel:ITR", true),
    ("librettist", "marcrel:LBT", true),
    ("lithographer", "marcrel:LTG", true),
    ("lyricist", "marcrel:LYR", true),
    ("metalEngraver", "marcrel:MTE", true),
    ("musician", "marcrel:MUS", true),
    ("proofreader", "marcrel:PFR", true),
    ("platemaker", "marcrel:PLT", true),
    ("printmaker", "marcrel:PRM", true),
    ("producer", "marcrel:PRO", true),
    ("responsibleParty", "marcrel:RPY", true),
    ("scribe", "marcrel:SCR", true),
    ("singer", "marcrel:SNG", true),
    ("transcriber", "marcrel:TRC", true),
    ("translator", "marcrel:TRL", true),
    ("woodEngraver", "marcrel:WDE", true),
    ("woodCutter", "marcrel:WDC", true),
    ("accompanyingMaterialWriter", "marcrel:WAM", true),
    ("distributor", "marcrel:DST", true),
    ("software", "musicxml:software", false),
    ("textOriginalLanguage", "humdrum:TXO", false),
    ("textLanguage", "humdrum:TXL", false),
    ("popularTitle", "humdrum:OTP", false),
    ("parentTitle", "humdrum:OPR", false),
    ("actNumber", "humdrum:OAC", false),
    ("sceneNumber", "humdrum:OSC", false),
    ("movementNumber", "humdrum:OMV", false),
    ("movementName", "humdrum:OMD", false),
    ("opusNumber", "humdrum:OPS", false),
    ("number", "humdrum:ONM", false),
    ("volumeNumber", "humdrum:OVM", false),
    ("dedicatedTo", "humdrum:ODE", false),
    ("commissionedBy", "humdrum:OCO", false),
    ("countryOfComposition", "humdrum:OCY", false),
    ("localeOfComposition", "humdrum:OPC", false),
    ("groupTitle", "humdrum:GTL", false),
    ("associatedWork", "humdrum:GAW", false),
    ("collectionDesignation", "humdrum:GCO", false),
    ("attributedComposer", "humdrum:COA", true),
    ("suspectedComposer", "humdrum:COS", true),
    ("composerAlias", "humdrum:COL", true),
    ("composerCorporate", "humdrum:COC", true),
    ("orchestrator", "humdrum:LOR", true),
    ("firstPublisher", "humdrum:PPR", true),
    ("dateFirstPublished", "humdrum:PDT", false),
    ("publicationTitle", "humdrum:PTL", false),
    ("placeFirstPublished", "humdrum:PPP", false),
    ("publishersCatalogNumber", "humdrum:PC#", false),
    ("scholarlyCatalogName", "humdrum:SCA", false),
    ("scholarlyCatalogAbbreviation", "humdrum:SCT", false),
    ("manuscriptSourceName", "humdrum:SMS", false),
    ("manuscriptLocation", "humdrum:SML", false),
    ("manuscriptAccessAcknowledgement", "humdrum:SMA", false),
    ("originalDocumentOwner", "humdrum:YOO", true),
    ("originalEditor", "humdrum:YOE", true),
    ("electronicEditor", "humdrum:EED", true),
    ("electronicEncoder", "humdrum:ENC", true),
    ("electronicPublisher", "humdrum:YEP", true),
    ("electronicReleaseDate", "humdrum:YER", false),
    ("fileFormat", "m21FileInfo:fileFormat", false),
    ("filePath", "m21FileInfo:filePath", false),
    ("corpusFilePath", "m21FileInfo:corpusFilePath", false),
    ("fileNumber", "m21FileInfo:fileNumber", false),
];

#[cfg(test)]
#[path = "../../tests/metadata/mod.rs"]
mod tests;
