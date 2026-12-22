## [0.4.0] - 2026-12-22

### Added

- `Client::download_label_to_writer` and
  `Client::download_batch_labels_to_writer` stream label bodies into any
  `std::io::Write` destination and return a `LabelDownload` with the file name
  and the declared media type. The label host allowlist and the magic prefix
  check run before the first byte, the fixed 4 MiB label limit is enforced
  while the body arrives, and a writer failure is returned as `Error::Write`.
- The `LabelDownload` type and the `Error::Write` variant, which carries the
  `std::io::ErrorKind` and the message of a destination failure.

### Changed

- `download_label` and `download_batch_labels` keep their signatures and read
  the body through the streaming path into an owned buffer.

## [0.3.1] - 2026-12-08

### Changed

- The README and the branch path helper document that `ZIPCODES` is not
  implemented. Balíkobot retires the method for all carriers on 2027-02-01;
  branch and postal-code data continues to come from `BRANCHES`.

## [0.3.0] - 2026-12-01

### Added

- `CarrierCode::DSV` for the `/dsv/*` URL set that replaces `/dbschenker/*`
  on 2027-09-18. `CarrierCode::DBSCHENKER` is a deprecated alias, and
  `CarrierCode::new("dbschenker")` normalizes to `dsv`.
- README notes for the Pošta bez hranic offer from 2027-01-01.

### Changed

- `resolve_branch_id` returns the stored branch ID for Česká pošta service
  `10`; the other Česká pošta services and Slovenská pošta keep the branch ZIP.

## [0.2.1] - 2026-11-16

- ADD reports a matching package's `carrier_error` as `Error::CarrierOutage`,
  including in HTTP error responses. `Error::is_ambiguous` returns `true` for
  it, so treat it like `Error::Ambiguous` and reconcile with `overview` before
  another attempt.
- OVERVIEW requires an explicit package array. A missing or null array reports
  `Error::InvalidResponse` instead of an empty list.

## [0.2.0] - 2026-10-13

- Batch label download through `Client::download_batch_labels`: a single
  package id returns a PDF or ZPL body, several package ids return a ZIP
  archive, and the call accepts up to 1000 ids.
- Tracking webhook parsing through `parse_tracking_notifications` and the
  `TrackingNotification` model: single objects and arrays of up to 1000
  entries with strict validation.
- Continuous integration and crates.io release workflows.

## 0.1.1

- Documentation and internal cleanup.

## 0.1.0

- Parity port of balikobot-go v0.2.0.
- Six error variants: invalid request, rejected, unavailable, not found,
  ambiguous and invalid response.
- Typed carrier, currency and country codes.
- Account mode with a five-minute cache.
- JSON and label response limits.
- Label host allowlist.
