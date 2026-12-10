//! A Rust client for the Balikobot shipping API v2.
//!
//! The crate wraps the JSON API for packages, labels, tracking, pickups, and
//! carrier capabilities in a blocking client, and parses provider tracking
//! webhooks. Build a [`Client`] from a [`Config`] and call its methods; the
//! crate returns every failure as a typed [`Error`] that separates local
//! request validation, permanent refusals, temporary unavailability,
//! ambiguous mutating outcomes, and destination writer failures.

#![forbid(unsafe_code)]

pub mod client;
pub mod codes;
pub mod config;
pub mod error;
pub mod models;
pub mod webhook;
#[doc(hidden)]
pub mod wire;

pub use client::{Client, LabelDownload, resolve_branch_id};
pub use codes::{CarrierCode, CountryCode, CurrencyCode};
pub use config::Config;
pub use error::{Error, Result};
pub use models::{
    ActivatedServices, AddPackageRequest, AddPackageResult, Branch, CODCapability, Carrier,
    OrderResult, OverviewPackage, PickupRequest, PickupResult, Service, ServiceCOD,
    ServiceCountries, TrackStatusResult, TrackingNotification, WhoAmI, WhoAmICarrier,
};
pub use webhook::parse_tracking_notifications;
