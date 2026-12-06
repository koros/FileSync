// SPDX-License-Identifier: Apache-2.0
use super::*;
use proptest::{
    prelude::*,
    test_runner::{Config, RngSeed},
};

fn wire(length: u64, chunks: serde_json::Value) -> serde_json::Value {
    serde_json::json!({"schema_version":1,"chunk_size":CHUNK_SIZE,"file_length":length,
        "file_sha256":ContentHash::of(&[]).to_hex(),"chunks":chunks})
}
fn descriptor(length: usize) -> serde_json::Value {
    serde_json::json!({"sha256":ContentHash::of(&[]).to_hex(),"length":length})
}
fn parse_value(value: &serde_json::Value) -> Result<Manifest, ManifestError> {
    Manifest::parse(&serde_json::to_vec(value).map_err(|_| ManifestError::Encoding)?)
}

#[test]
fn empty_fixture_is_exact_and_round_trips() -> Result<(), Box<dyn std::error::Error>> {
    let manifest = Manifest::scan_reader(&b""[..])?;
    let fixture = include_bytes!("../../../tests/fixtures/manifests/empty-v1.json");
    assert_eq!(
        manifest.canonical_bytes()?,
        fixture.strip_suffix(b"\n").ok_or("fixture newline")?
    );
    assert_eq!(Manifest::parse(fixture)?, manifest);
    assert_eq!(manifest.file_length(), 0);
    assert!(manifest.chunks().is_empty());
    assert_eq!(
        manifest.file_sha256().to_hex(),
        "e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855"
    );
    let reordered = br#"{ "chunks":[], "file_sha256":"e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855", "file_length":0,"chunk_size":1048576,"schema_version":1 }"#;
    assert_eq!(Manifest::parse(reordered)?, manifest);
    Ok(())
}

#[test]
fn boundaries_repetitions_and_corruption() -> Result<(), Box<dyn std::error::Error>> {
    for length in [
        1,
        CHUNK_SIZE - 1,
        CHUNK_SIZE,
        CHUNK_SIZE + 1,
        2 * CHUNK_SIZE + 17,
    ] {
        let bytes = vec![b'x'; length];
        let manifest = Manifest::scan_reader(bytes.as_slice())?;
        assert_eq!(manifest.file_length(), length as u64);
        assert_eq!(manifest.file_sha256(), ContentHash::of(&bytes));
        assert_eq!(manifest.chunks().len(), length.div_ceil(CHUNK_SIZE));
        for (chunk, part) in manifest.chunks().iter().zip(bytes.chunks(CHUNK_SIZE)) {
            assert_eq!(chunk.length() as usize, part.len());
            assert_eq!(chunk.sha256(), ContentHash::of(part));
            chunk.verify(part)?;
            assert_eq!(chunk.verify(&[]), Err(ManifestError::Integrity));
            assert_eq!(
                chunk.verify(&vec![b'y'; part.len()]),
                Err(ManifestError::Integrity)
            );
        }
        if length > 2 * CHUNK_SIZE {
            assert_eq!(manifest.chunks()[0], manifest.chunks()[1]);
        }
        assert_eq!(Manifest::parse(&manifest.canonical_bytes()?)?, manifest);
        manifest.verify_reader(bytes.as_slice())?;
        assert_eq!(
            manifest.verify_reader(&b"corrupt"[..]),
            Err(ManifestError::Integrity)
        );
    }
    Ok(())
}

#[test]
fn malformed_and_unsupported_input_is_rejected() {
    for bytes in [
        b"".as_slice(),
        b"null",
        b"[]",
        b"{}",
        b"{",
        b"{}{}",
        b"\xff",
        b"[[[[[]]]]]",
    ] {
        assert!(Manifest::parse(bytes).is_err());
    }
    let empty = wire(0, serde_json::json!([]));
    for (key, value, error) in [
        (
            "schema_version",
            serde_json::json!(2),
            ManifestError::Unsupported,
        ),
        (
            "chunk_size",
            serde_json::json!(7),
            ManifestError::Unsupported,
        ),
        (
            "file_length",
            serde_json::json!(MAX_FILE_LENGTH + 1),
            ManifestError::Limit,
        ),
        (
            "file_length",
            serde_json::json!(1),
            ManifestError::Structure,
        ),
        (
            "file_sha256",
            serde_json::json!("0".repeat(64)),
            ManifestError::Integrity,
        ),
        (
            "file_sha256",
            serde_json::json!("A".repeat(64)),
            ManifestError::Encoding,
        ),
        (
            "file_sha256",
            serde_json::json!("a".repeat(63)),
            ManifestError::Encoding,
        ),
        (
            "file_sha256",
            serde_json::json!("é".repeat(32)),
            ManifestError::Encoding,
        ),
        ("extra", serde_json::json!(1), ManifestError::Encoding),
    ] {
        let mut invalid = empty.clone();
        invalid[key] = value;
        assert_eq!(parse_value(&invalid), Err(error));
    }
    let duplicate = br#"{"schema_version":1,"schema_version":1,"chunk_size":1048576,"file_length":0,"file_sha256":"e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855","chunks":[]}"#;
    assert_eq!(Manifest::parse(duplicate), Err(ManifestError::Encoding));
    assert_eq!(
        Manifest::parse(&vec![b' '; MAX_MANIFEST_BYTES + 1]),
        Err(ManifestError::Limit)
    );
    for chunks in [
        serde_json::json!([descriptor(0)]),
        serde_json::json!([descriptor(2)]),
        serde_json::json!([descriptor(1), descriptor(1)]),
    ] {
        assert_eq!(parse_value(&wire(1, chunks)), Err(ManifestError::Structure));
    }
    let mut invalid = wire(1, serde_json::json!([descriptor(1)]));
    invalid["chunks"][0]["extra"] = serde_json::json!(true);
    assert_eq!(parse_value(&invalid), Err(ManifestError::Encoding));
    assert_eq!(
        ManifestError::Encoding.to_string(),
        "manifest operation failed"
    );
}

#[test]
fn maximum_descriptor_fixture_is_bounded_and_not_an_upload_claim()
-> Result<(), Box<dyn std::error::Error>> {
    // Synthetic metadata only: no claim that these digests describe a real GiB.
    let chunks = vec![descriptor(CHUNK_SIZE); MAX_CHUNKS];
    let manifest = parse_value(&wire(MAX_FILE_LENGTH, serde_json::json!(chunks)))?;
    assert_eq!(manifest.chunks().len(), MAX_CHUNKS);
    assert!(manifest.canonical_bytes()?.len() < MAX_MANIFEST_BYTES);
    assert_eq!(Manifest::parse(&manifest.canonical_bytes()?)?, manifest);
    let too_many = vec![descriptor(CHUNK_SIZE); MAX_CHUNKS + 1];
    assert_eq!(
        parse_value(&wire(MAX_FILE_LENGTH, serde_json::json!(too_many))),
        Err(ManifestError::Encoding)
    );
    let short_nonfinal = vec![descriptor(1), descriptor(1)];
    assert_eq!(
        parse_value(&wire(
            CHUNK_SIZE as u64 + 1,
            serde_json::json!(short_nonfinal)
        )),
        Err(ManifestError::Structure)
    );
    Ok(())
}

struct Choppy<'a> {
    bytes: &'a [u8],
    interrupt: bool,
}
impl Read for Choppy<'_> {
    fn read(&mut self, buffer: &mut [u8]) -> io::Result<usize> {
        self.interrupt = !self.interrupt;
        if self.interrupt {
            return Err(io::ErrorKind::Interrupted.into());
        }
        let count = buffer.len().min(self.bytes.len()).min(13);
        buffer[..count].copy_from_slice(&self.bytes[..count]);
        self.bytes = &self.bytes[count..];
        Ok(count)
    }
}
struct Broken(io::ErrorKind);
impl Read for Broken {
    fn read(&mut self, _: &mut [u8]) -> io::Result<usize> {
        Err(self.0.into())
    }
}
#[test]
fn short_reads_and_errors_never_return_partial_success() -> Result<(), Box<dyn std::error::Error>> {
    let bytes = vec![3; CHUNK_SIZE + 3];
    assert_eq!(
        Manifest::scan_reader(Choppy {
            bytes: &bytes,
            interrupt: false
        })?,
        Manifest::scan_reader(bytes.as_slice())?
    );
    for kind in [io::ErrorKind::Interrupted, io::ErrorKind::PermissionDenied] {
        assert_eq!(
            Manifest::scan_reader(Broken(kind)),
            Err(ManifestError::Read(kind))
        );
    }
    struct Invalid;
    impl Read for Invalid {
        fn read(&mut self, b: &mut [u8]) -> io::Result<usize> {
            Ok(b.len() + 1)
        }
    }
    assert_eq!(
        Manifest::scan_reader(Invalid),
        Err(ManifestError::Read(io::ErrorKind::InvalidData))
    );
    Ok(())
}

proptest! {
    #![proptest_config(Config { cases:64, rng_seed:RngSeed::Fixed(13), ..Config::default() })]
    #[test]
    fn arbitrary_bytes_round_trip(bytes in prop::collection::vec(any::<u8>(),0..65536)) {
        let manifest=Manifest::scan_reader(bytes.as_slice())?;
        prop_assert_eq!(manifest.file_sha256(),ContentHash::of(&bytes));
        prop_assert_eq!(manifest.file_length(),bytes.len() as u64);
        let canonical=manifest.canonical_bytes()?;
        prop_assert_eq!(Manifest::parse(&canonical)?,manifest);
    }
    #[test]
    fn hostile_wire_input_is_total(bytes in prop::collection::vec(any::<u8>(),0..4096)) {
        if let Ok(manifest)=Manifest::parse(&bytes) {
            prop_assert_eq!(Manifest::parse(&manifest.canonical_bytes()?)?,manifest);
        }
    }
    #[test]
    fn mismatched_lengths_fail(length in 1u64..MAX_FILE_LENGTH) {
        prop_assert_eq!(parse_value(&wire(length,serde_json::json!([]))),Err(ManifestError::Structure));
    }
}

#[test]
fn bounded_stream_peeks_once_and_checks_whole_file() -> Result<(), Box<dyn std::error::Error>> {
    let bytes = vec![1; 2 * CHUNK_SIZE + 1];
    let mut reader = io::Cursor::new(bytes.as_slice());
    assert_eq!(
        Manifest::scan_reader_bounded(&mut reader, 2),
        Err(ManifestError::Limit)
    );
    assert_eq!(reader.position(), (2 * CHUNK_SIZE + 1) as u64);
    assert!(Manifest::scan_reader_bounded(&bytes[..2 * CHUNK_SIZE], 2).is_ok());
    let good = Manifest::scan_reader(&b"synthetic"[..])?;
    let mut wire: serde_json::Value = serde_json::from_slice(&good.canonical_bytes()?)?;
    wire["file_sha256"] = serde_json::json!(ContentHash::of(b"different").to_hex());
    let structurally_valid = parse_value(&wire)?;
    assert_eq!(
        structurally_valid.verify_reader(&b"synthetic"[..]),
        Err(ManifestError::Integrity)
    );
    assert_eq!(
        good.verify_reader(Broken(io::ErrorKind::PermissionDenied)),
        Err(ManifestError::Read(io::ErrorKind::PermissionDenied))
    );
    Ok(())
}

#[test]
fn order_and_midstream_failure_are_verified() -> Result<(), Box<dyn std::error::Error>> {
    let mut bytes = vec![b'a'; CHUNK_SIZE];
    bytes.extend(vec![b'b'; CHUNK_SIZE]);
    let manifest = Manifest::scan_reader(bytes.as_slice())?;
    let mut value: serde_json::Value = serde_json::from_slice(&manifest.canonical_bytes()?)?;
    value["chunks"].as_array_mut().ok_or("array")?.swap(0, 1);
    assert_eq!(
        parse_value(&value)?.verify_reader(bytes.as_slice()),
        Err(ManifestError::Integrity)
    );
    let broken =
        io::Cursor::new(vec![1; CHUNK_SIZE + 2]).chain(Broken(io::ErrorKind::UnexpectedEof));
    assert_eq!(
        Manifest::scan_reader(broken),
        Err(ManifestError::Read(io::ErrorKind::UnexpectedEof))
    );
    assert!(Manifest::parse("[".repeat(200).as_bytes()).is_err());
    Ok(())
}

#[test]
fn standalone_chunk_verification_enforces_the_profile() -> Result<(), Box<dyn std::error::Error>> {
    for length in [0, CHUNK_SIZE + 1] {
        let chunk: Chunk = serde_json::from_value(descriptor(length))?;
        assert_eq!(chunk.verify(&[]), Err(ManifestError::Integrity));
    }
    assert_eq!(
        ContentHash::of(b"abc").to_hex(),
        "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad"
    );
    let mut padded = Manifest::scan_reader(&b""[..])?.canonical_bytes()?;
    padded.resize(MAX_MANIFEST_BYTES, b' ');
    assert!(Manifest::parse(&padded).is_ok());
    padded.push(b' ');
    assert_eq!(Manifest::parse(&padded), Err(ManifestError::Limit));
    Ok(())
}
