//! Isolate the test process from real system credentials.
use super::*;
use std::{
    collections::HashMap,
    sync::{LazyLock, Mutex},
};
static MEM: LazyLock<Mutex<HashMap<Uuid, Vec<u8>>>> = LazyLock::new(Default::default);

pub(super) fn read(id: Uuid) -> Result<Option<Credential>, Error> {
    Ok(MEM
        .lock()
        .unwrap()
        .get(&id)
        .map(|data| serde_json::from_slice(data).unwrap()))
}
pub(super) fn save(id: Uuid, value: &Credential) -> Result<(), Error> {
    MEM.lock()
        .unwrap()
        .insert(id, serde_json::to_vec(value).unwrap());
    Ok(())
}
