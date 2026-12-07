use crate::error::Error;
use crate::sfnt::{read_u16, read_u32};

/// SFNT table tag identifying the C2PA table.
pub const C2PA_TAG: [u8; 4] = *b"C2PA";

/// Major version written into new C2PA tables. The format is preliminary in
/// the C2PA specification, so this crate emits version 0.1.
pub const MAJOR_VERSION: u16 = 0;
/// Minor version this crate writes into the `C2PA` table record.
pub const MINOR_VERSION: u16 = 1;

/// Fixed portion of the C2PA table record, preceding the URI and manifest data.
const HEADER_LEN: usize = 20;

/// A decoded C2PA font table.
///
/// Per the C2PA specification, the table may carry a URI to the active
/// manifest, an embedded Manifest Store, or both.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct C2paTable {
    /// Major version from the table record.
    pub major_version: u16,
    /// Minor version from the table record.
    pub minor_version: u16,
    /// URI of the active manifest, when the table carries one.
    pub active_manifest_uri: Option<String>,
    /// Embedded C2PA Manifest Store, when the table carries one.
    pub manifest_store: Option<Vec<u8>>,
}

impl C2paTable {
    /// Build a table at this crate's version from a URI, a store, or both.
    pub fn new(active_manifest_uri: Option<String>, manifest_store: Option<Vec<u8>>) -> Self {
        Self {
            major_version: MAJOR_VERSION,
            minor_version: MINOR_VERSION,
            active_manifest_uri,
            manifest_store,
        }
    }

    /// Encode the table record.
    ///
    /// Layout: a 20-byte header, followed by the URI bytes (if any), followed
    /// by the Manifest Store bytes (if any). All integers are big-endian.
    ///
    /// # Panics
    ///
    /// Panics if the URI is longer than 65535 bytes or the record does not fit
    /// 32-bit offsets, which the table format cannot represent. Use
    /// [`C2paTable::try_encode`] to get an error instead.
    #[deprecated(note = "use `try_encode`, which reports unrepresentable lengths as an error")]
    pub fn encode(&self) -> Vec<u8> {
        self.try_encode()
            .expect("C2PA table field exceeds its on-disk width")
    }

    /// Encode the table record, failing when a length does not fit its field.
    ///
    /// The URI length is a `uint16` and the offsets and store length are
    /// `uint32` in the table record, so a longer URI or an oversized record is
    /// rejected rather than silently truncated.
    pub fn try_encode(&self) -> Result<Vec<u8>, Error> {
        let uri = self.active_manifest_uri.as_deref().unwrap_or("").as_bytes();
        let store = self.manifest_store.as_deref().unwrap_or(&[]);
        let uri_len = u16::try_from(uri.len()).map_err(|_| {
            Error::InvalidTable(format!(
                "active manifest URI is {} bytes; the table stores at most {}",
                uri.len(),
                u16::MAX
            ))
        })?;
        let too_large = || Error::InvalidTable("C2PA table exceeds 4 GiB".into());
        let store_len = u32::try_from(store.len()).map_err(|_| too_large())?;
        u32::try_from(HEADER_LEN + uri.len() + store.len()).map_err(|_| too_large())?;

        let uri_offset = if uri.is_empty() { 0 } else { HEADER_LEN as u32 };
        let store_offset = if store.is_empty() {
            0
        } else {
            (HEADER_LEN + uri.len()) as u32
        };

        let mut out = Vec::with_capacity(HEADER_LEN + uri.len() + store.len());
        out.extend_from_slice(&self.major_version.to_be_bytes());
        out.extend_from_slice(&self.minor_version.to_be_bytes());
        out.extend_from_slice(&uri_offset.to_be_bytes());
        out.extend_from_slice(&uri_len.to_be_bytes());
        out.extend_from_slice(&0u16.to_be_bytes()); // reserved
        out.extend_from_slice(&store_offset.to_be_bytes());
        out.extend_from_slice(&store_len.to_be_bytes());
        out.extend_from_slice(uri);
        out.extend_from_slice(store);
        Ok(out)
    }

    /// Decode a `C2PA` table record from its raw bytes.
    pub fn decode(data: &[u8]) -> Result<Self, Error> {
        if data.len() < HEADER_LEN {
            return Err(Error::InvalidTable(
                "table shorter than 20-byte header".into(),
            ));
        }
        let major_version = read_u16(data, 0);
        let minor_version = read_u16(data, 2);
        let uri_offset = read_u32(data, 4) as usize;
        let uri_length = read_u16(data, 8) as usize;
        // bytes 10..12 reserved
        let store_offset = read_u32(data, 12) as usize;
        let store_length = read_u32(data, 16) as usize;

        let active_manifest_uri = if uri_offset == 0 {
            None
        } else {
            let bytes = slice(data, uri_offset, uri_length, "active manifest URI")?;
            let s = std::str::from_utf8(bytes).map_err(|_| {
                Error::InvalidTable("active manifest URI is not valid UTF-8".into())
            })?;
            Some(s.to_string())
        };

        let manifest_store = if store_offset == 0 {
            None
        } else {
            Some(slice(data, store_offset, store_length, "manifest store")?.to_vec())
        };

        Ok(Self {
            major_version,
            minor_version,
            active_manifest_uri,
            manifest_store,
        })
    }
}

fn slice<'a>(data: &'a [u8], offset: usize, length: usize, what: &str) -> Result<&'a [u8], Error> {
    let end = offset
        .checked_add(length)
        .ok_or_else(|| Error::InvalidTable(format!("{what} length overflow")))?;
    if end > data.len() {
        return Err(Error::InvalidTable(format!(
            "{what} extends past end of table"
        )));
    }
    Ok(&data[offset..end])
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn encode_decode_embedded_only() {
        let table = C2paTable::new(None, Some(b"\x00\x01\x02\x03".to_vec()));
        let decoded = C2paTable::decode(&table.try_encode().unwrap()).unwrap();
        assert_eq!(decoded, table);
        assert_eq!(decoded.active_manifest_uri, None);
        assert_eq!(decoded.manifest_store.unwrap(), b"\x00\x01\x02\x03");
    }

    #[test]
    fn encode_decode_remote_only() {
        let table = C2paTable::new(Some("https://example.com/m.c2pa".into()), None);
        let decoded = C2paTable::decode(&table.try_encode().unwrap()).unwrap();
        assert_eq!(decoded, table);
        assert_eq!(decoded.manifest_store, None);
    }

    #[test]
    fn encode_decode_both() {
        let table = C2paTable::new(
            Some("urn:c2pa:manifest".into()),
            Some(b"\xCA\xFE\xBA\xBE".to_vec()),
        );
        let bytes = table.try_encode().unwrap();
        let decoded = C2paTable::decode(&bytes).unwrap();
        assert_eq!(decoded, table);
    }

    #[test]
    fn null_offsets_when_absent() {
        let bytes = C2paTable::new(None, None).try_encode().unwrap();
        assert_eq!(read_u32(&bytes, 4), 0); // uri offset
        assert_eq!(read_u32(&bytes, 12), 0); // store offset
    }

    #[test]
    fn rejects_truncated_header() {
        assert!(matches!(
            C2paTable::decode(&[0u8; 8]),
            Err(Error::InvalidTable(_))
        ));
    }

    #[test]
    fn rejects_out_of_bounds_offset() {
        let mut bytes = C2paTable::new(None, Some(b"data".to_vec()))
            .try_encode()
            .unwrap();
        // Corrupt the store length to exceed the table.
        bytes[16..20].copy_from_slice(&9999u32.to_be_bytes());
        assert!(matches!(
            C2paTable::decode(&bytes),
            Err(Error::InvalidTable(_))
        ));
    }

    #[test]
    fn uri_length_boundary_is_an_error_not_a_truncation() {
        let at_limit = C2paTable::new(Some("a".repeat(65535)), None);
        let decoded = C2paTable::decode(&at_limit.try_encode().unwrap()).unwrap();
        assert_eq!(decoded.active_manifest_uri.unwrap().len(), 65535);

        for len in [65536, 70000] {
            let over = C2paTable::new(Some("a".repeat(len)), Some(b"data".to_vec()));
            assert!(
                matches!(over.try_encode(), Err(Error::InvalidTable(_))),
                "{len}"
            );
        }
    }
}
