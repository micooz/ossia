//! Parse and relocate supported score links without contacting the source.
use super::*;
use url::{Host, Url};
impl Link {
    /// Parse a scanned score URL without any network or disk access.
    pub(crate) fn parse(input: &str) -> Result<Self, Error> {
        let input = input.trim();
        if input.len() > 1024 || !input.is_ascii() {
            return Err(Error::Invalid);
        }
        let url = Url::parse(input).map_err(|_| Error::Invalid)?;
        if !matches!(url.scheme(), "http" | "https") {
            return Err(Error::Unsupported);
        }
        match url.host() {
            Some(Host::Ipv4(ip)) if ip.is_loopback() => return Err(Error::Loopback),
            Some(Host::Ipv6(ip)) if ip.is_loopback() => return Err(Error::Loopback),
            Some(Host::Domain("localhost" | "localhost.")) => return Err(Error::Loopback),
            _ => {}
        }
        // Reject credentials, path traversal and alternate numeric host spellings
        // that the URL parser would silently normalize before validation.
        if !url.as_str().eq_ignore_ascii_case(input)
            || !url.username().is_empty()
            || url.password().is_some()
            || url.fragment().is_some()
        {
            return Err(Error::Invalid);
        }
        match (url.scheme(), url.host()) {
            ("https", Some(Host::Domain(WEBSITE))) if url.port().is_none() => {
                let slug = url.path().strip_prefix("/zh").unwrap_or(url.path());
                let slug = slug.strip_prefix("/scores/").ok_or(Error::Invalid)?;
                let slug = slug.strip_suffix('/').unwrap_or(slug);
                if url.query().is_some()
                    || slug.is_empty()
                    || slug.len() > 128
                    || slug.split('-').any(|word| {
                        word.is_empty()
                            || !word
                                .bytes()
                                .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit())
                    })
                {
                    return Err(Error::Invalid);
                }
                Ok(Self(Target::Website(slug.into())))
            }
            ("http" | "https", Some(Host::Ipv4(ip))) if ip.is_private() => {
                let port = url.port().filter(|port| *port != 0).ok_or(Error::Invalid)?;
                let id = url
                    .query()
                    .and_then(|q| q.strip_prefix("documentId="))
                    .ok_or(Error::Invalid)?;
                let document: DocumentId = id.parse().map_err(|_| Error::Invalid)?;
                if url.path() != "/scores" || !document.to_string().eq_ignore_ascii_case(id) {
                    return Err(Error::Invalid);
                }
                Ok(Self(Target::Desktop(
                    SocketAddrV4::new(ip, port),
                    document,
                    None,
                )))
            }
            _ => Err(Error::Unsupported),
        }
    }

    /// Canonical page URL for deduplication and re-opening.
    pub(crate) fn url(&self) -> String {
        match &self.0 {
            Target::Website(slug) => format!("https://{WEBSITE}/scores/{slug}/"),
            Target::Desktop(address, id, _) => format!("http://{address}/scores?documentId={id}"),
        }
    }

    /// Public editions use a canonical URL instead of a desktop library and document.
    pub(crate) fn is_public(&self) -> bool {
        matches!(self.0, Target::Website(_))
    }

    /// The durable desktop identity, available only after resolving the address.
    pub(crate) fn library_id(&self) -> Option<Uuid> {
        match self.0 {
            Target::Desktop(_, _, id) => id,
            Target::Website(_) => None,
        }
    }

    /// The document within its source library, independent of LAN address.
    pub(crate) fn document_id(&self) -> Option<DocumentId> {
        match self.0 {
            Target::Desktop(_, id, _) => Some(id),
            Target::Website(_) => None,
        }
    }

    /// Reuse a verified host for another saved document from the same library.
    /// The caller matches the saved library ID before relocating an unresolved link.
    pub(crate) fn relocated_url(&self, new_address: &Link) -> Result<String, Error> {
        let Target::Desktop(address, _, Some(library)) = new_address.0 else {
            return Err(Error::Invalid);
        };
        let document = self.document_id().ok_or(Error::Invalid)?;
        if self.library_id().is_some_and(|id| id != library) {
            return Err(Error::SourceChanged);
        }
        Ok(Self(Target::Desktop(address, document, Some(library))).url())
    }
}
