use core::fmt;

/// A point stored in an [`Index`](crate::Index).
#[derive(Debug, Clone, Copy, PartialEq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub struct Point {
    /// Caller-chosen identifier. Inserting the same id again moves the point.
    pub id: u64,
    /// Latitude in degrees, `-90..=90`.
    pub lat: f64,
    /// Longitude in degrees, `-180..=180`.
    pub lon: f64,
}

impl Point {
    /// Create a point. Validation happens on insert.
    pub const fn new(id: u64, lat: f64, lon: f64) -> Self {
        Self { id, lat, lon }
    }
}

/// A search result.
#[derive(Debug, Clone, Copy, PartialEq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
#[cfg_attr(feature = "serde", serde(rename_all = "camelCase"))]
pub struct Hit {
    /// Id of the matching point.
    pub id: u64,
    /// Latitude of the matching point.
    pub lat: f64,
    /// Longitude of the matching point.
    pub lon: f64,
    /// Haversine distance from the query point, in meters.
    pub distance_m: f64,
}

pub(crate) fn valid_coord(lat: f64, lon: f64) -> bool {
    lat.is_finite()
        && lon.is_finite()
        && (-90.0..=90.0).contains(&lat)
        && (-180.0..=180.0).contains(&lon)
}

/// Why a point could not be inserted.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum InsertError {
    /// Latitude is NaN, infinite or outside `-90.0..=90.0`.
    InvalidLatitude,
    /// Longitude is NaN, infinite or outside `-180.0..=180.0`.
    InvalidLongitude,
}

impl fmt::Display for InsertError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            InsertError::InvalidLatitude => {
                f.write_str("latitude must be a finite number in -90..=90")
            }
            InsertError::InvalidLongitude => {
                f.write_str("longitude must be a finite number in -180..=180")
            }
        }
    }
}

impl std::error::Error for InsertError {}

/// Why a geohash string could not be decoded.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DecodeError {
    /// The string was empty.
    Empty,
    /// More than 12 characters.
    TooLong,
    /// A character outside the geohash base-32 alphabet.
    InvalidChar(char),
}

impl fmt::Display for DecodeError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            DecodeError::Empty => f.write_str("geohash is empty"),
            DecodeError::TooLong => f.write_str("geohash is longer than 12 characters"),
            DecodeError::InvalidChar(c) => write!(f, "invalid geohash character {c:?}"),
        }
    }
}

impl std::error::Error for DecodeError {}
