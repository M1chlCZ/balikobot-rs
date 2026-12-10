# balikobot

`balikobot` is a blocking Rust client for the Balíkobot shipping API v2. It
covers branches, packages, labels, tracking, pickup orders, account
capabilities and tracking webhooks. The default endpoint is
`https://apiv2.balikobot.cz`.

## Install

```sh
cargo add balikobot
```

Only a loopback test server can use the `http` scheme. Every other base URL
must use `https`.

## Quick start

Create a client with your API user and API key. The client sends the
credentials as HTTP Basic authentication. Then add a package, get a label URL
and read the tracking status.

```rust
use balikobot::{AddPackageRequest, CarrierCode, Client, Config, CountryCode, CurrencyCode};

fn main() -> balikobot::Result<()> {
    let config = Config::new("api-user", "api-key");
    let client = Client::new(config)?;

    let result = client.add_package(
        &CarrierCode::PPL,
        &AddPackageRequest {
            eid: "order-2026-000123-S1".to_owned(),
            service_type: "1".to_owned(),
            rec_name: "Example Recipient".to_owned(),
            rec_firm: String::new(),
            rec_street: "Example 1".to_owned(),
            rec_city: "Praha".to_owned(),
            rec_zip: "11000".to_owned(),
            rec_country: CountryCode::CZ,
            rec_phone: "+420777000000".to_owned(),
            rec_email: String::new(),
            branch_id: String::new(),
            weight: 1.5,
            length: 30.0,
            width: 20.0,
            height: 10.0,
            price: 1000.0,
            cod_price: 0.0,
            cod_currency: CurrencyCode::CZK,
            vs: None,
        },
    )?;

    let label_url = client.labels(&CarrierCode::PPL, &result.package_id)?;
    println!("{label_url}");

    let status = client.track_status(&CarrierCode::PPL, &result.carrier_id)?;
    println!("{}", status.status_text);

    Ok(())
}
```

### DSV replaces DB Schenker

Balíkobot retires `/dbschenker/*` on 2027-09-18. The `/dsv/*` URL set has the
same attributes and behavior. `CarrierCode::DSV` is the new code;
`CarrierCode::DBSCHENKER` is a deprecated alias of it, and
`CarrierCode::new("dbschenker")` normalizes to `dsv`, so requests use
`/dsv/*` without a separate mapping.

### Pošta bez hranic from 2027-01-01

- Use `branches` for pickup points; deleted places disappear within hours.
- `resolve_branch_id` returns the real branch ID for Česká pošta service `10`
  (Balík na poštu). Its other services and Slovenská pošta keep the branch ZIP.
- Unsupported service, country, COD and add-on combinations are rejected by
  the provider. Use `activated_services`, `countries` and `branches` for the
  current offer instead of caching it permanently.
- A pickup point must be in the recipient country.

### ZIPCODES retired on 2027-02-01

The client does not implement the `ZIPCODES` method. Balíkobot retires it for
all carriers on 2027-02-01, so do not add a call to
`/{carrier}/zipcodes/...`. Pickup points and their postal codes come from
`branches`.

## Methods

| Method | Endpoint | Purpose |
| --- | --- | --- |
| `branches` | `GET /{carrier}/branches/...` | Lists the branches of a service and country |
| `add_package` | `POST /{carrier}/add` | Creates one package. ADD is idempotent on `eid` |
| `overview` | `GET /{carrier}/overview` | Lists the packages that ORDER has not closed |
| `labels` | `POST /{carrier}/labels` | Gets a fresh label URL for one package |
| `order_view_labels` | `GET /{carrier}/orderview/{order_id}` | Gets the label URL of a closed order |
| `download_label` | `GET` the label URL | Downloads the label body |
| `download_label_to_writer` | `GET` the label URL | Streams the label body into a writer |
| `download_batch_labels` | `POST /{carrier}/labels` | Downloads one or more fresh labels in one step |
| `download_batch_labels_to_writer` | `GET` the label URLs | Streams every label body into a writer |
| `track_status` | `POST /{carrier}/trackstatus` | Reads the tracking status of one package |
| `order_batch` | `POST /{carrier}/order` | Hands one package to the carrier batch |
| `drop_package` | `POST /{carrier}/drop` | Removes one package before ORDER |
| `order_pickup` | `POST /{carrier}/orderpickup` | Books one physical collection |
| `who_am_i` | `GET /info/whoami` | Reads the account and carrier data |
| `activated_services` | `GET /{carrier}/activatedservices` | Lists the activated services |
| `countries` | `GET /{carrier}/countries4service` | Lists the destination countries |
| `cod` | `GET /{carrier}/cod4services` | Lists the cash-on-delivery destinations |
| `carrier_capabilities` | `GET` the discovery endpoints | Discovers the contracted carriers and services |
| `resolve_branch_id` | none | Chooses the branch id or the branch zip for an ADD request |
| `parse_tracking_notifications` | none | Parses a tracking webhook body |

## Batch labels

`download_batch_labels` requests fresh labels for up to 1000 packages in one
call. The method follows the same rules as `download_label`: the label host
allowlist, the declared media type, the matching magic bytes and the fixed
4 MiB limit. One package id returns a PDF or ZPL body, while several package
ids return a ZIP archive.

## Streaming labels

`download_label_to_writer` and `download_batch_labels_to_writer` stream label
bodies into any `std::io::Write` destination instead of returning a `Vec<u8>`.
They keep every safety property of the buffered calls: the label host
allowlist, the media type check, the PDF, ZPL and ZIP magic prefix check and
the fixed 4 MiB label limit. The host allowlist and the prefix check run before
the first byte reaches the writer, and each body stops at the limit while it is
streamed.

```rust
let mut file = std::fs::File::create("label.pdf")?;
let download = client.download_label_to_writer(&label_url, &mut file)?;
println!("{} ({})", download.filename, download.content_type);
```

The methods return a `LabelDownload` with the body file name and the declared
media type. The file name comes from the `Content-Disposition` header, from the
last path segment of the label URL or from the media type, and it never
contains a path separator or a control character. The batch URL form writes
every body in order and returns one `LabelDownload` per URL.

A rejected host or prefix writes nothing. A cap violation or a mid-stream
failure can leave partial output, so use `download_label` or
`download_batch_labels` when the output must be all-or-nothing. A failure of
the destination is returned as `Error::Write` with the `std::io::ErrorKind`.

## Codes

Carrier, currency and country values are typed, not plain strings:

| Type | Format | Common constants |
| --- | --- | --- |
| `CarrierCode` | `^[a-z0-9]{2,32}$` | `DSV`, `PPL`, `DPD`, `DPDCZ`, `DPDSK`, `GEIS`, `GLS`, `INTIME`, `CP`, `CESKAPOSTA`, `BALIKOVNA`, `ZASILKOVNA`, `SP`, `ULOZENKA` |
| `CurrencyCode` | ISO 4217 `^[A-Z]{3}$` | `CZK`, `EUR`, `USD`, `GBP`, `PLN`, `HUF`, `RON`, `BGN`, `HRK`, `CHF`, `NOK`, `SEK`, `DKK` |
| `CountryCode` | ISO 3166-1 alpha-2 `^[A-Z]{2}$` | EU member states plus `GB`, `CH`, `NO`, `IS`, `LI`, `UA`, `RS`, `BA`, `ME`, `MK`, `AL`, `TR`, `US`, `CA` |

Every type has a `new` constructor, an `is_valid` check and an `as_str`
accessor. `new` trims whitespace and normalizes the case, so custom carriers,
currencies and countries work:

```rust
let custom = CarrierCode::new("MyCarrier99")?;
let result = client.add_package(&custom, &request)?;
```

A function that expects a `CarrierCode` rejects a bare string, and a mistyped
constant fails the build. The JSON form stays a plain string, so the wire
contract does not change.

ADD still accepts only `CurrencyCode::CZK` and `CurrencyCode::EUR` as
`cod_currency`, because the carriers require one of those two values. The
client rejects other well-formed currency codes before the request.

## Errors

The client returns eight sentinel errors:

| Error | Meaning | Action |
| --- | --- | --- |
| `Error::InvalidRequest` | The arguments are not valid. The client sent no request. | Correct the input. Do not retry. |
| `Error::Rejected` | The provider refused the data permanently. | Correct the data. Do not retry. |
| `Error::Unavailable` | The provider is unavailable, or the request never left the client. | Retry later. |
| `Error::NotFound` | The carrier has no tracking data yet. | Poll again later. |
| `Error::Ambiguous` | A mutating call can have reached the provider. | Reconcile with `overview`. Then retry. |
| `Error::CarrierOutage` | The carrier reported an error for the `eid` during `ADD`, so the package may exist. | Reconcile with `overview`. Then retry. |
| `Error::InvalidResponse` | The answer violates the protocol. | Inspect the provider. Do not retry blindly. |
| `Error::Write` | The destination writer failed during a streaming download. | Inspect the destination. The writer owns the partial output. |

`Error::CarrierOutage` counts as ambiguous: `Error::is_ambiguous` returns
`true` for both variants.

`Error::Unavailable` carries an optional `retry_after` field. The field holds
the provider `Retry-After` hint. Read the hint with `Error::retry_after`:

```rust
if let balikobot::Error::Unavailable { retry_after: Some(wait) } = error {
    std::thread::sleep(wait);
}
```

`Client::new` returns `Error::Config` when the configuration is not valid.
Correct the configuration.

The client sends no automatic retry. The caller controls the retry policy.

## Response limits

The client reads every JSON body with a hard limit of 8 MiB. Set
`Config::with_max_response_bytes` to change the limit. Label downloads,
including batch downloads, use a fixed limit of 4 MiB. The streaming methods
apply the same label limit while the body arrives. The client refuses
redirects and compares the response `Content-Type` with the expected media
type before it decodes the body.

## Account mode

Set `Config::with_live_account(true)` or `Config::with_live_account(false)` to
verify the account before each mutating call. The client calls `who_am_i` and
compares the `live_account` flag. A mismatch blocks the write before the
client sends it. A successful result stays valid for five minutes. Without
this option, the client skips the check.

## Label hosts

The client accepts label URLs only from the Balíkobot label hosts, or from
the base URL origin for a loopback test server. The default allowlist is
`pdf.balikobot.cz` and every subdomain of `balikobot.cz`. Set
`Config::with_label_hosts` to replace the default allowlist with other hosts.
A leading dot selects a subdomain suffix match; it does not match the bare
domain.

## Tracking webhooks

`parse_tracking_notifications` parses the JSON body of a Balíkobot tracking
webhook. The body can be a single notification object or an array of up to
1000 objects. Every entry must identify the package through `package_id`,
`eid` or `carrier_id`, and carry a decimal `status_id` or `status_id_v2`
together with a description in `name` or `status_text`. A malformed body or a
missing required field returns `Error::InvalidResponse`.

```rust
let notifications = balikobot::parse_tracking_notifications(body)?;
for notification in notifications {
    println!("{}: {}", notification.carrier_id, notification.status_text);
}
```

## Development

Run the checks from the crate root:

```sh
cargo fmt --check
cargo clippy --all-targets -- -D warnings
cargo test
```

The tests use loopback TCP servers. They use no real credentials and no
external network.

## Support

If this project helps you, you can support its development.

[![Support me on Ko-fi](https://ko-fi.com/img/githubbutton_sm.svg)](https://ko-fi.com/m1chl)
<a href="https://buymeacoffee.com/xdujifyzvt"><img src="https://cdn.buymeacoffee.com/buttons/v2/default-yellow.png" alt="Buy me a coffee" height="30"></a>

## License

MIT. See [LICENSE](LICENSE).
