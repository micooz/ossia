use super::*;

impl MetadataValue {
    pub(crate) fn role(&self) -> Option<&str> {
        self.role.as_deref()
    }
}

#[test]
fn repeated_titles_are_normalized_individually_and_joined_in_score_order() {
    let mut metadata = Metadata::new();
    metadata.add_text("title", "Planets, The");
    metadata.add_text("title", "Mars, the Bringer of War");
    assert_eq!(
        metadata.title_text("title").as_deref(),
        Some("The Planets, Mars, the Bringer of War")
    );
    metadata.set("title", vec![MetadataValue::new("Mars")]);
    assert_eq!(metadata.title_text("title").as_deref(), Some("Mars"));
    metadata.set("title", Vec::new());
    assert_eq!(metadata.title_text("title"), None);
}
