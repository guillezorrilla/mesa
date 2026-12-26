//! Where a bucket can be kept, by the names of places, the nearest to this Mac first.

use super::provider::Provider;

/// A region's id, its place, and where that is on the map, in degrees.
type Place = (&'static str, &'static str, f64, f64);

/// All of these are on in a new account.
const AWS: &[Place] = &[
    ("us-east-1", "Virginia, United States", 38.9, -77.4),
    ("us-east-2", "Ohio, United States", 40.0, -83.0),
    ("us-west-1", "California, United States", 37.4, -121.9),
    ("us-west-2", "Oregon, United States", 45.8, -119.7),
    ("ca-central-1", "Montreal, Canada", 45.5, -73.6),
    ("sa-east-1", "Sao Paulo, Brazil", -23.5, -46.6),
    ("eu-west-1", "Dublin, Ireland", 53.3, -6.3),
    ("eu-west-2", "London, United Kingdom", 51.5, -0.1),
    ("eu-west-3", "Paris, France", 48.9, 2.4),
    ("eu-central-1", "Frankfurt, Germany", 50.1, 8.7),
    ("eu-north-1", "Stockholm, Sweden", 59.3, 18.1),
    ("ap-south-1", "Mumbai, India", 19.1, 72.9),
    ("ap-southeast-1", "Singapore", 1.4, 103.8),
    ("ap-southeast-2", "Sydney, Australia", -33.9, 151.2),
    ("ap-northeast-1", "Tokyo, Japan", 35.7, 139.7),
    ("ap-northeast-2", "Seoul, South Korea", 37.6, 127.0),
    ("ap-northeast-3", "Osaka, Japan", 34.7, 135.5),
];

const GCS: &[Place] = &[
    ("us-central1", "Iowa, United States", 41.3, -95.9),
    ("us-east1", "South Carolina, United States", 33.2, -80.0),
    ("us-east4", "Virginia, United States", 39.0, -77.5),
    ("us-west1", "Oregon, United States", 45.6, -121.2),
    ("us-west2", "Los Angeles, United States", 34.1, -118.2),
    ("northamerica-northeast1", "Montreal, Canada", 45.5, -73.6),
    ("southamerica-east1", "Sao Paulo, Brazil", -23.5, -46.6),
    ("europe-west1", "St. Ghislain, Belgium", 50.5, 3.8),
    ("europe-west2", "London, United Kingdom", 51.5, -0.1),
    ("europe-west3", "Frankfurt, Germany", 50.1, 8.7),
    ("europe-west4", "Eemshaven, Netherlands", 53.4, 6.8),
    ("europe-west9", "Paris, France", 48.9, 2.4),
    ("europe-north1", "Hamina, Finland", 60.6, 27.2),
    ("europe-southwest1", "Madrid, Spain", 40.4, -3.7),
    ("asia-south1", "Mumbai, India", 19.1, 72.9),
    ("asia-southeast1", "Singapore", 1.4, 103.8),
    ("asia-northeast1", "Tokyo, Japan", 35.7, 139.7),
    ("asia-northeast3", "Seoul, South Korea", 37.6, 127.0),
    ("australia-southeast1", "Sydney, Australia", -33.9, 151.2),
];

/// Cloudflare picks the place itself, or keeps it in the European Union.
const R2: &[Place] = &[
    ("auto", "Near you, chosen by Cloudflare", 0.0, 0.0),
    ("eu", "Only in the European Union", 0.0, 0.0),
];

fn all(provider: Provider) -> &'static [Place] {
    match provider {
        Provider::Aws => AWS,
        Provider::Gcs => GCS,
        Provider::R2 => R2,
        // Backblaze keeps every bucket where the account was opened.
        Provider::B2 => &[],
    }
}

/// The place region `id` is; one Mesa has no name for is its own.
pub(super) fn name(provider: Provider, id: &str) -> String {
    let found = all(provider).iter().find(|p| p.0 == id);
    found.map_or(id, |p| p.1).to_owned()
}

pub(super) fn known(provider: Provider, id: &str) -> bool {
    all(provider).iter().any(|p| p.0 == id)
}

/// Every place, the nearest to this Mac's time zone first.
pub(super) fn nearest(provider: Provider) -> Vec<(&'static str, &'static str)> {
    let mut places = all(provider).to_vec();
    if provider.one_command()
        && let Some(here) = crate::shared::local_time::zone_name().and_then(|zone| located(&zone))
    {
        places.sort_by(|a, b| apart(here, (a.2, a.3)).total_cmp(&apart(here, (b.2, b.3))));
    }
    places.iter().map(|p| (p.0, p.1)).collect()
}

/// Where time zone `zone` is, as the system's own table has it: `ES\t+4024-00341\tEurope/Madrid`.
fn located(zone: &str) -> Option<(f64, f64)> {
    let table = std::fs::read_to_string("/usr/share/zoneinfo/zone.tab").ok()?;
    let mut rows = table.lines().map(|line| line.split('\t'));
    let at = rows.find_map(|mut row| {
        let at = row.nth(1)?;
        (row.next()? == zone).then(|| at.to_owned())
    })?;
    let cut = 1 + at.get(1..)?.find(['+', '-'])?;
    let degrees = |text: &str, whole: usize| {
        let sign = if text.starts_with('-') { -1.0 } else { 1.0 };
        let (deg, min) = (text.get(1..1 + whole)?, text.get(1 + whole..3 + whole)?);
        Some(sign * (deg.parse::<f64>().ok()? + min.parse::<f64>().ok()? / 60.0))
    };
    Some((degrees(&at[..cut], 2)?, degrees(&at[cut..], 3)?))
}

/// How far apart two points are, as a number that only sorts.
fn apart(a: (f64, f64), b: (f64, f64)) -> f64 {
    let half = |x: f64| (x.to_radians() / 2.0).sin().powi(2);
    half(b.0 - a.0) + a.0.to_radians().cos() * b.0.to_radians().cos() * half(b.1 - a.1)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_time_zone_is_somewhere_and_the_nearest_place_is_beside_it() {
        let first = |zone: &str| {
            let here = located(zone).unwrap();
            let near = |p: &&Place| apart(here, (p.2, p.3));
            AWS.iter()
                .min_by(|a, b| near(a).total_cmp(&near(b)))
                .unwrap()
                .0
        };
        assert_eq!(first("Europe/Berlin"), "eu-central-1");
        assert_eq!(first("America/New_York"), "us-east-1");
        assert_eq!(first("Australia/Melbourne"), "ap-southeast-2");
        assert_eq!(first("Pacific/Auckland"), "ap-southeast-2");
        assert_eq!(located("Nowhere/Cove"), None);
    }
}
