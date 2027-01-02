use super::*;
#[test]
fn partial_and_nonadvancing_pages_do_not_authorize_removal() {
    let doc = DocumentId::new();
    for next_offset in [None, Some(0), Some(1)] {
        assert_eq!(
            versions(doc, |offset| Ok(VersionPage {
                items: vec![],
                total: 1,
                offset,
                next_offset
            })),
            Err(Error::VersionChanged)
        );
    }
    assert!(
        versions(doc, |offset| Ok(VersionPage {
            items: vec![],
            total: 0,
            offset,
            next_offset: None
        }))
        .unwrap()
        .is_empty()
    );
}
