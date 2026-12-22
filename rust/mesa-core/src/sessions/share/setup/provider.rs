//! The providers Mesa has steps for, and what each one's bucket names may be.

use crate::cli::output::Failure;
use crate::sessions::share::bucket::{Bucket, is_name};

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(in crate::sessions::share) enum Provider {
    Aws,
    Gcs,
    R2,
    B2,
}

use Provider::{Aws, B2, Gcs, R2};

impl Provider {
    pub(super) fn named(id: &str) -> Result<Provider, Failure> {
        [Aws, Gcs, R2, B2]
            .into_iter()
            .find(|p| p.id() == id)
            .ok_or_else(|| {
                Failure::usage("the provider is aws, gcs, r2 or b2; for another S3 store use mesa share store set s3")
            })
    }

    /// Whose bucket it is; none for another S3 store.
    pub(in crate::sessions::share) fn of(bucket: &Bucket) -> Option<Provider> {
        let host = bucket.host().split(':').next().unwrap_or_default();
        [
            (Aws, ".amazonaws.com"),
            (R2, ".r2.cloudflarestorage.com"),
            (B2, ".backblazeb2.com"),
            (Gcs, "storage.googleapis.com"),
        ]
        .into_iter()
        .find(|(_, end)| host.ends_with(end))
        .map(|(provider, _)| provider)
    }

    pub(in crate::sessions::share) fn id(self) -> &'static str {
        match self {
            Aws => "aws",
            Gcs => "gcs",
            R2 => "r2",
            B2 => "b2",
        }
    }

    pub(super) fn label(self) -> &'static str {
        match self {
            Aws => "AWS",
            Gcs => "Google Cloud",
            R2 => "Cloudflare",
            B2 => "Backblaze",
        }
    }

    /// Whether one command makes everything; the others take steps on their pages.
    pub(super) fn one_command(self) -> bool {
        matches!(self, Aws | Gcs)
    }

    /// Whether its keys can be kept to one folder and from listing.
    pub(in crate::sessions::share) fn narrows(self) -> (bool, bool) {
        match self {
            Aws | Gcs => (true, true),
            B2 => (true, false),
            R2 => (false, false),
        }
    }

    /// Who else a name must differ from.
    pub(super) fn unique(self) -> &'static str {
        match self {
            Aws => "No one else at AWS can have the same name.",
            Gcs => "No one else at Google Cloud can have the same name.",
            R2 => "It only has to be new in your own Cloudflare account.",
            B2 => {
                "No one else at Backblaze can have the same name. Backblaze says so when you make it."
            }
        }
    }

    /// Why `name` cannot be this provider's bucket, if it cannot. One the person has may have dots.
    pub(super) fn refuses(self, name: &str, new: bool) -> Option<String> {
        let label = self.label();
        let has = |all: &[&str], in_it: fn(&str, &str) -> bool| {
            all.iter()
                .find(|part| in_it(name, part))
                .map(|part| (*part).to_owned())
        };
        let known = |b: u8| {
            b.is_ascii_lowercase()
                || b.is_ascii_digit()
                || b == b'-'
                || (!new && b"._".contains(&b))
        };
        let least = if self == B2 { 6 } else { 3 };
        if !(least..=63).contains(&name.len()) {
            return Some(format!("A name at {label} has {least} to 63 characters."));
        }
        if !name.bytes().all(known) {
            return Some("Use only small letters, digits and dashes.".to_owned());
        }
        if !is_name(name) || name.contains("..") {
            return Some("It must start and end with a letter or a digit.".to_owned());
        }
        if name.split('.').count() == 4 && name.bytes().all(|b| b.is_ascii_digit() || b == b'.') {
            return Some("It must not look like a network address.".to_owned());
        }
        let (starts, ends, holds): (&[&str], &[&str], &[&str]) = match self {
            Aws => (
                &["xn--", "sthree-", "amzn-s3-demo-"],
                &[
                    "-s3alias",
                    "--ol-s3",
                    ".mrap",
                    "--x-s3",
                    "--table-s3",
                    "-an",
                ],
                &[],
            ),
            Gcs => (&["goog"], &[], &["google", "g00gle"]),
            B2 => (&["b2-"], &[], &[]),
            R2 => (&[], &[], &[]),
        };
        // Those are for new names; one that is there has passed its provider.
        let taken = has(starts, |n, p| n.starts_with(p))
            .map(|p| format!("start with {p}"))
            .or_else(|| has(ends, |n, p| n.ends_with(p)).map(|p| format!("end with {p}")))
            .or_else(|| has(holds, |n, p| n.contains(p)).map(|p| format!("have {p} in it")));
        taken
            .filter(|_| new)
            .map(|how| format!("At {label} a name cannot {how}."))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_name_is_refused_with_its_reason() {
        let no = |p: Provider, name: &str, new| p.refuses(name, new).unwrap_or_default();
        assert_eq!(no(Aws, "lantern-cove", true), "");
        assert!(no(Aws, "ab", true).contains("3 to 63"));
        assert!(no(B2, "coves", true).contains("6 to 63"));
        assert!(no(Aws, "lantern.cove", true).contains("only small letters"));
        assert_eq!(no(Aws, "lantern.cove", false), "");
        assert!(no(Aws, "10.0.0.1", false).contains("network address"));
        assert!(no(Aws, "-cove", true).contains("start and end"));
        assert!(no(Aws, "cove-s3alias", true).contains("end with -s3alias"));
        assert!(no(Gcs, "my-google-cove", true).contains("google"));
        for bad in [
            "a'b;c", "$(id)", "a b c", "cove\nid", "Cove", "a\"bc", "`id`",
        ] {
            assert_ne!(no(Aws, bad, false), "", "{bad}");
        }
    }
}
