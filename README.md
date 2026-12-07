<!-- repo-header:start -->
<img src="https://github.com/writerslogic.png?size=160" alt="c2pa-fonts logo" width="120" align="left">

<h1>c2pa-fonts</h1>

<p><strong>Project documentation and resources for C2PA Fonts.</strong></p>

<br clear="left">

[![CI](https://img.shields.io/github/actions/workflow/status/writerslogic/c2pa-fonts/ci.yml?style=flat-square&labelColor=20232a&branch=main&label=CI)](https://github.com/writerslogic/c2pa-fonts/actions/workflows/ci.yml) [![OpenSSF Scorecard](https://img.shields.io/ossf-scorecard/github.com/writerslogic/c2pa-fonts?style=flat-square&labelColor=20232a&label=OpenSSF)](https://securityscorecards.dev/viewer/?uri=github.com/writerslogic/c2pa-fonts) [![OpenSSF Best Practices](https://www.bestpractices.dev/projects/14410/badge)](https://www.bestpractices.dev/projects/14410) [![License](https://img.shields.io/github/license/writerslogic/c2pa-fonts?style=flat-square&labelColor=20232a&color=007ec6&label=license)](https://github.com/writerslogic/c2pa-fonts/blob/main/LICENSE-APACHE) [![Code of Conduct](https://img.shields.io/badge/code%20of%20conduct-Contributor%20Covenant%202.1-6a4c93?style=flat-square&labelColor=20232a)](https://github.com/writerslogic/c2pa-fonts/blob/main/CODE_OF_CONDUCT.md) [![C2PA](https://img.shields.io/badge/standard-C2PA%20related-6a4c93?style=flat-square&labelColor=20232a)](https://c2pa.org/) [![GitHub Sponsors](https://img.shields.io/badge/GitHub%20Sponsors-Sponsor-EA4AAA?style=flat-square&labelColor=20232a)](https://github.com/sponsors/dcondrey) <a href="https://crates.io/crates/c2pa-fonts"><img src="https://img.shields.io/crates/v/c2pa-fonts.svg?style=flat-square&labelColor=20232a&color=007ec6" alt="crates.io"></a> <a href="https://docs.rs/c2pa-fonts"><img src="https://img.shields.io/docsrs/c2pa-fonts?style=flat-square&labelColor=20232a&color=007ec6" alt="docs.rs"></a>
[![C2PA 2.5 | Compliant](https://img.shields.io/badge/C2PA_2.5-Compliant-2ea44f?style=flat-square)](https://spec.c2pa.org/specifications/specifications/2.5/specs/C2PA_Specification.html)
<!-- repo-header:end -->

## Overview

Implements the **font embedding** method ([C2PA Technical Specification 2.5, "Embedding manifests into fonts"](https://spec.c2pa.org/specifications/specifications/2.5/specs/C2PA_Specification.html#_embedding_manifests_into_fonts)) and its [`c2pa.hash.boxes` hard binding](https://spec.c2pa.org/specifications/specifications/2.5/specs/C2PA_Specification.html#_general_box_hash), for fonts that conform to the [OpenType](https://learn.microsoft.com/en-us/typography/opentype/spec/) or [OFF](https://www.iso.org/standard/52136.html) (ISO/IEC 14496-22) specification.

> [!WARNING]
> The specification marks this table format as **preliminary**: *"The `C2PA` table format is not yet defined in the OFF nor OTF specification; the following definition is preliminary."* The layout below tracks that definition and will follow it if it changes.

The manifest is stored in a dedicated SFNT table with the tag `C2PA`, which may carry an embedded Manifest Store, a remote manifest URI, or both:

| Field | Type | Description |
|---|---|---|
| `majorVersion` / `minorVersion` | `uint16` | Version of the C2PA font table |
| `activeManifestUri` | `Offset32` + `uint16` | URI of the active manifest (offset + length; `0` when absent) |
| `manifestStore` | `Offset32` + `uint32` | Embedded C2PA Manifest Store (offset + length; `0` when absent) |

> [!WARNING]
> **The `C2PA` font table is preliminary.** The C2PA specification states the table format "is not yet defined in the OFF nor OpenType specification; the following definition is preliminary." There is no stable, ratified conformance requirement for fonts. This crate tracks the preliminary definition and emits table version `0.1`.

## What this crate does — and does not

Validating a font's provenance is a fixed pipeline. Only two steps are font-specific; this crate owns exactly those:

| Step | Owner |
|---|---|
| 1. Locate + extract the Manifest Store | **c2pa-fonts** |
| 2. Parse the JUMBF/CBOR manifest | c2pa-rs |
| 3. Verify the COSE signature | c2pa-rs |
| 4. Evaluate the X.509 trust chain | c2pa-rs |
| 5. Hard binding: `c2pa.hash.boxes` over SFNT tables | **c2pa-fonts** |
| 6. Validate assertions / ingredients | c2pa-rs |

This crate does **not** build manifests, sign, or implement COSE/trust — that is the [official `c2pa` SDK](https://crates.io/crates/c2pa)'s job. With the `validation` feature it delegates steps 2–4 and 6 to c2pa-rs, so an application using both can act as a C2PA **generator and verifier** for fonts. (This crate is a building block; C2PA conformance certification is a separate program for products, which this crate makes no claim to.)

Font collections (`.ttc`/`ttcf`) and WOFF/WOFF2 are rejected explicitly; decompress WOFF to SFNT first.

## Quick Start

```toml
[dependencies]
c2pa-fonts = "0.3"
# Hard-binding hashers and the c2pa-rs validation bridge:
c2pa-fonts = { version = "0.3", features = ["validation"] }
```

Bindings for the zero-dependency core (embed, extract, hard-binding geometry) ship for JavaScript and Python:

```sh
npm install c2pa-fonts   # wasm-bindgen, camelCase API
pip install c2pa-fonts   # PyO3 abi3 wheel
```

### Embed an already-signed manifest

```rust
use c2pa_fonts::{embed_manifest, ManifestSource};

let font: &[u8] = /* .ttf / .otf bytes */;
let signed = embed_manifest(font, ManifestSource::embedded(manifest_store)).unwrap();
// or ManifestSource::remote("https://example.com/m.c2pa") / ManifestSource::both(uri, store)
```

### Generate with a hard binding (placeholder-then-fill)

The manifest signs over the font, so the font must be laid out before signing. Reserve the store, hash over the returned exclusions, sign a manifest that fits, then fill:

```rust
use c2pa_fonts::{reserve_manifest, fill_manifest, compute_box_hash};

// 1. Reserve space so the final C2PA table is present in the table sequence.
let reserved = reserve_manifest(font, 30_000, None).unwrap();

// 2. Build the general box hash and add it to the manifest with the c2pa SDK.
let box_hash = compute_box_hash(&reserved.font, "sha256").unwrap();
// builder.add_assertion("c2pa.hash.boxes", &box_hash)?; then sign.

// 3. Fill the reserved region with the signed manifest (<= reserved size).
let final_font = fill_manifest(&reserved.font, &signed_manifest).unwrap();
```

Every SFNT table appears as a box in table-directory order. The table directory
itself is not hashed, the `C2PA` table is explicitly excluded, and
`head.checkSumAdjustment` is treated as zero. Per [C2PA 2.5 box hash validation](https://spec.c2pa.org/specifications/specifications/2.5/specs/C2PA_Specification.html#_validating_a_general_box_hash), `verify_box_hash` rejects omitted, extra, or unknown tables with `assertion.boxesHash.unknownBox` and tables listed out of order with `assertion.boxesHash.mismatch`. The hash algorithm of each box is its own `alg`, else the enclosing `box-map` `alg`, else the claim `alg`, else `algorithm.unsupported`. `c2pa::assertions::BoxHash` does not retain the `box-map` `alg`, so pass it through `verify_box_hash_with_box_map_alg`; `validate` currently resolves only box-level `alg` and has no access to the claim `alg`.

The older `c2pa.hash.data` helpers are a crate extension, not part of the 2.5 font method: they remain available only for reading legacy manifests produced by earlier crate releases; new manifests should use the box hash API above.

The `font.info` and `font.actions` assertions defined in 2.5 are not implemented by this crate; build them with a manifest builder such as c2pa-rs.

### Read and verify

```rust
use c2pa_fonts::{read_manifest, read_manifest_uri, verify, validate};

let manifest = read_manifest(&final_font).unwrap();       // embedded store bytes
let uri = read_manifest_uri(&final_font).unwrap();        // Option<String>

let report = verify(&final_font).unwrap();                // structural, zero-dep
assert!(report.is_compliant());

// End-to-end (feature = "validation"): hard binding here, signature/trust via c2pa-rs.
let result = validate(&final_font).unwrap();
assert!(result.hard_binding_valid);
// result.state, result.success_codes, result.failure_codes, result.manifest_json
```

## Design

- The Manifest Store and/or active manifest URI live in a single `C2PA` SFNT table
- Embedding normalizes the font: the table directory is re-sorted by tag, offsets re-aligned to 4-byte boundaries, and per-table checksums plus `head.checkSumAdjustment` recomputed
- `verify` checks `C2PA` table well-formedness and SFNT checksum integrity; more than one `C2PA` table is rejected
- `validate` (feature) extracts the store and delegates COSE/trust/assertion validation to c2pa-rs; trust uses c2pa-rs default settings — inspect the returned state and status codes
- Single fonts only; collections and WOFF are rejected

## Related Crates

Part of a family of single-purpose crates, one per C2PA embedding method. Each
is standalone and independently versioned.

| Crate | Description |
|---|---|
| [c2pa-structured-text](https://crates.io/crates/c2pa-structured-text) | Structured text: ASCII-armoured manifest in a comment or front matter |
| [c2pa-unstructured-text](https://crates.io/crates/c2pa-unstructured-text) | Unstructured text: invisible Unicode variation-selector run |
| [c2pa-html](https://crates.io/crates/c2pa-html) | HTML: `script` and `link` elements in the document head |
| [c2pa-http](https://crates.io/crates/c2pa-http) | HTTP: the `c2pa-manifest` `Link` header, with a Tower middleware |
| [c2pa-text-binding](https://crates.io/crates/c2pa-text-binding) | Soft binding and content fingerprinting for text assets |
| [c2pa-vtt](https://crates.io/crates/c2pa-vtt) | WebVTT caption and subtitle embedding |
| [c2pa-zip](https://crates.io/crates/c2pa-zip) | ZIP-based documents: EPUB, DOCX, ODT, OXPS |
| [c2pa-warc](https://crates.io/crates/c2pa-warc) | WARC web archive embedding (ISO 28500) |
| [c2pa-ml](https://crates.io/crates/c2pa-ml) | ML model containers: GGUF, SafeTensors, ONNX |
| [c2pa](https://crates.io/crates/c2pa) | Official C2PA SDK |

## Security

Found a vulnerability? Please report it privately — see [SECURITY.md](./SECURITY.md).

## License

Licensed under either of [Apache License, Version 2.0](LICENSE-APACHE) or [MIT License](LICENSE-MIT) at your option.

Built by [WritersLogic](https://writerslogic.com)
