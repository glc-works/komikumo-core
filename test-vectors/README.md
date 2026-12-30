# Shared test vectors

One set of inputs and expected results for the logic that exists more than once: in this core, in the
Android app ([komikumo-android](https://github.com/glc-works/komikumo-android)) and in the web client
([komikumo](https://github.com/glc-works/komikumo)). These files are the original. The other two repositories
keep an unchanged copy and run it in their own unit tests.

| File | What it covers |
| --- | --- |
| `title-normalization.json` | Raw title to the key used for matching |
| `tag-canonicalization.json` | Raw tag to canonical id and display name |
| `chapter-number.json` | Chapter name to volume, number and extra flag |
| `sync-op-wire.json` | One JSONL operation through core and back into Kotlin |
| `manga-key.json` | The `source\|url` key an operation ends up under |
| `compaction.json` | Which operations survive compaction |
| `mse2-envelope.json` | Decrypting `MSE2` payloads, and what has to be rejected |
| `s3-sigv4.json` | S3 `Authorization` header |
| `webdav-listing.json`, `s3-listing.json` | Listing XML to device folders |

## Format

Every case has an `id`, an `input` and one of:

- `expected`: all implementations return this.
- `expectedBy`: a known difference, with the value each implementation returns today and a `why`. It
  records what happens, not what is right. Tests fail when a side changes, and also when the values have
  become equal, so a fixed difference has to be moved to `expected`.

`sync-op-wire.json` and the two listing files have extra fields, explained in their `about`.

## Where the values come from

Expected values are the output of the implementations themselves, not guesses. Independent checks:

- `s3-sigv4.json`: recomputed with a separate SigV4 implementation. The two `aws-documented` cases match
  the signatures published by AWS. Their key pair is the public example from the AWS documentation.
- `mse2-envelope.json`: envelopes were encrypted with Node's crypto module from made-up passphrases.

All other keys, passphrases, hosts and devices are made up. Never add real ones, this repository is public.

## Changing a vector

1. Change or add the case here and run `cargo test -p msync-ffi --test shared_vectors`.
2. Copy the JSON files over the existing copies: `packages/core-ts/test/vectors/` in komikumo, and
   `sync/src/test/resources/vectors/` or `app/src/test/resources/vectors/` in komikumo-android.
3. If a test fails there, fix the implementation or record the difference with `expectedBy`. Don't edit a
   copy on its own.
