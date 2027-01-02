//! The atomic index is the publication point for a downloaded edition.
use super::*;
impl Library {
    pub(super) fn records(&self) -> Result<Vec<Record>, Error> {
        match fs::read(self.root.join("index.json")) {
            Ok(data) => serde_json::from_slice(&data).map_err(|_| Error::Corrupt),
            Err(e) if e.kind() == io::ErrorKind::NotFound => Ok(Vec::new()),
            Err(e) => Err(e.into()),
        }
    }

    pub(super) fn persist(&self, records: &[Record]) -> Result<(), Error> {
        let mut index = NamedTempFile::new_in(&self.root)?;
        index.write_all(&serde_json::to_vec(records).map_err(|_| Error::Storage)?)?;
        index.as_file().sync_all()?;
        index
            .persist(self.root.join("index.json"))
            .map_err(|e| Error::from(e.error))?;
        Ok(())
    }

    pub(super) fn lookup(&self, id: &ContentHash) -> Result<Record, Error> {
        self.records()?
            .into_iter()
            .find(|r| &r.entry.id == id)
            .ok_or(Error::Corrupt)
    }
}
