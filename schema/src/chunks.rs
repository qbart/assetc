//! The chunked container the compiled forms are written in; see docs/spec/chunks.md. Reading
//! built files is the SDK's: the reader here only serves the tests.

const HEADER_SIZE: usize = 32;
const ENTRY_SIZE: usize = 32;
const ALIGN: usize = 16;

/// An 8-byte, zero-padded ASCII name.
fn name8(name: &str) -> [u8; 8] {
    assert!(
        (1..=8).contains(&name.len())
            && name
                .bytes()
                .all(|b| b.is_ascii_uppercase() || b.is_ascii_digit()),
        "bad chunk or format name {name:?}"
    );
    let mut out = [0; 8];
    out[..name.len()].copy_from_slice(name.as_bytes());
    out
}

/// Collects chunks in order and writes the file.
pub(crate) struct Writer {
    format: [u8; 8],
    version: u32,
    chunks: Vec<([u8; 8], Vec<u8>)>,
}

impl Writer {
    pub fn new(format: &str, version: u32) -> Self {
        Self {
            format: name8(format),
            version,
            chunks: Vec::new(),
        }
    }

    pub fn chunk(&mut self, name: &str, payload: Vec<u8>) -> &mut Self {
        let name = name8(name);
        assert!(
            self.chunks.iter().all(|(n, _)| *n != name),
            "duplicate chunk"
        );
        self.chunks.push((name, payload));
        self
    }

    pub fn finish(&self) -> Vec<u8> {
        let table_end = HEADER_SIZE + ENTRY_SIZE * self.chunks.len();
        let mut offsets = Vec::with_capacity(self.chunks.len());
        let mut end = table_end;
        for (_, payload) in &self.chunks {
            let offset = end.next_multiple_of(ALIGN);
            offsets.push(offset);
            end = offset + payload.len();
        }
        let mut out = Vec::with_capacity(end);
        out.extend_from_slice(&self.format);
        out.extend_from_slice(&self.version.to_le_bytes());
        out.extend_from_slice(&(self.chunks.len() as u32).to_le_bytes());
        out.extend_from_slice(&[0; 16]);
        for ((name, payload), offset) in self.chunks.iter().zip(&offsets) {
            out.extend_from_slice(name);
            out.extend_from_slice(&[0; 8]);
            out.extend_from_slice(&(*offset as u64).to_le_bytes());
            out.extend_from_slice(&(payload.len() as u64).to_le_bytes());
        }
        for ((_, payload), offset) in self.chunks.iter().zip(&offsets) {
            out.resize(*offset, 0);
            out.extend_from_slice(payload);
        }
        out
    }
}

/// A chunk payload being built, little-endian.
#[derive(Default)]
pub(crate) struct Bytes(pub Vec<u8>);

impl Bytes {
    pub fn u32(&mut self, v: u32) -> &mut Self {
        self.0.extend_from_slice(&v.to_le_bytes());
        self
    }

    pub fn u64(&mut self, v: u64) -> &mut Self {
        self.0.extend_from_slice(&v.to_le_bytes());
        self
    }

    pub fn f32s(&mut self, v: &[f32]) -> &mut Self {
        for f in v {
            self.0.extend_from_slice(&f.to_le_bytes());
        }
        self
    }

    pub fn take(&mut self) -> Vec<u8> {
        std::mem::take(&mut self.0)
    }
}

/// The `STRINGS` chunk being built: text back to back.
#[derive(Default)]
pub(crate) struct Strings(pub Vec<u8>);

impl Strings {
    /// Adds `text`; returns its offset and length.
    pub fn add(&mut self, text: &str) -> (u32, u32) {
        let at = self.0.len() as u32;
        self.0.extend_from_slice(text.as_bytes());
        (at, text.len() as u32)
    }
}

/// A chunk of a built file by name, after checking its format name.
#[cfg(test)]
pub(crate) fn chunk<'a>(bytes: &'a [u8], format: &str, name: &str) -> Option<&'a [u8]> {
    let u32_at = |at: usize| u32::from_le_bytes(bytes[at..at + 4].try_into().unwrap());
    let u64_at = |at: usize| u64::from_le_bytes(bytes[at..at + 8].try_into().unwrap()) as usize;
    if bytes[..8] != name8(format) {
        return None;
    }
    (0..u32_at(12) as usize)
        .map(|i| HEADER_SIZE + ENTRY_SIZE * i)
        .find(|&at| bytes[at..at + 8] == name8(name))
        .map(|at| &bytes[u64_at(at + 16)..u64_at(at + 16) + u64_at(at + 24)])
}
