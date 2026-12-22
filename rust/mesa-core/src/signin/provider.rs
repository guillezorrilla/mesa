//! The identity provider the Managed config names: Google and Microsoft as presets, whose clients Mesa
//! ships, and any other OpenID Connect provider with its address and client from the file.

use crate::cli::output::Failure;
use crate::profile::managed::Managed;
use crate::signin::kept::Kept;
use crate::signin::lock::LOCKED;

const GOOGLE: &str = "https://accounts.google.com";
/// Microsoft's issuer names the tenant that a token is of.
const MICROSOFT: &str = "https://login.microsoftonline.com/{tenantid}/v2.0";
/// Where Microsoft's address for work and school accounts describes itself.
const MICROSOFT_ORGANIZATIONS: &str = "https://login.microsoftonline.com/organizations/v2.0";
/// Hosts that sign in anyone's account, so that a token's issuer names no company. Only the presets
/// know what a company is there.
const SHARED: &[&str] = &[
    "accounts.google.com",
    "login.microsoftonline.com",
    "login.microsoftonline.us",
    "login.partner.microsoftonline.cn",
    "login.microsoft.com",
    "login.windows.net",
    "login.live.com",
    "sts.windows.net",
];

/// Mesa's own clients, put into a released build by the release workflow (docs/release.md). Google does
/// not treat a desktop app's secret as one, and no check here depends on it being secret.
const OWN_GOOGLE: Option<&str> = option_env!("MESA_GOOGLE_CLIENT_ID");
const OWN_GOOGLE_SECRET: Option<&str> = option_env!("MESA_GOOGLE_CLIENT_SECRET");
const OWN_MICROSOFT: Option<&str> = option_env!("MESA_MICROSOFT_CLIENT_ID");

#[derive(Clone, Copy, PartialEq)]
pub enum Kind {
    Google,
    Microsoft,
    Other,
}

/// It has no `Debug`, as it holds a secret.
pub struct Provider {
    pub kind: Kind,
    pub issuer: String,
    /// None in a build that has none of Mesa's own.
    pub client: Option<String>,
    pub secret: Option<String>,
    /// Google's `hd` or Microsoft's `tid`; elsewhere the issuer is the company.
    pub companies: Vec<String>,
    pub port: u16,
}

/// The provider `managed` names, if any.
pub fn of(managed: &Managed) -> Option<Provider> {
    let text = |key: &str| managed.only(key).as_str().map(str::to_owned);
    let kind = match managed.only("signIn.provider").as_str()? {
        "google" => Kind::Google,
        "microsoft" => Kind::Microsoft,
        _ => Kind::Other,
    };
    let issuer = match kind {
        Kind::Google => GOOGLE.to_owned(),
        Kind::Microsoft => MICROSOFT.to_owned(),
        // The managed config is invalid without one.
        Kind::Other => text("signIn.issuer")?,
    };
    let built = |value: Option<&str>| value.filter(|v| !v.is_empty()).map(str::to_owned);
    let (client, secret) = match (text("signIn.clientId"), kind) {
        (Some(client), _) => (Some(client), text("signIn.clientSecret")),
        (None, Kind::Google) => (built(OWN_GOOGLE), built(OWN_GOOGLE_SECRET)),
        (None, _) => (built(OWN_MICROSOFT), None),
    };
    let companies = managed.only("signIn.companies").as_array();
    let companies = companies.into_iter().flatten().filter_map(|c| c.as_str());
    let port = managed.only("signIn.port").as_u64();
    Some(Provider {
        kind,
        companies: match kind {
            Kind::Other => vec![issuer.clone()],
            _ => companies.map(str::to_lowercase).collect(),
        },
        issuer,
        client,
        secret,
        port: port.and_then(|port| port.try_into().ok()).unwrap_or(0),
    })
}

impl Provider {
    pub fn id(&self) -> &'static str {
        match self.kind {
            Kind::Google => "google",
            Kind::Microsoft => "microsoft",
            Kind::Other => "oidc",
        }
    }

    pub fn name(&self) -> &'static str {
        match self.kind {
            Kind::Google => "Google",
            Kind::Microsoft => "Microsoft",
            Kind::Other => "Other provider",
        }
    }

    /// Whether a real sign-in there is recorded in docs/spikes/company-sign-in.md.
    pub fn tested(&self) -> bool {
        self.kind == Kind::Google
    }

    /// Where the provider describes itself.
    pub fn discovery(&self) -> String {
        let base = match self.kind {
            Kind::Microsoft => MICROSOFT_ORGANIZATIONS,
            _ => self.issuer.trim_end_matches('/'),
        };
        format!("{base}/.well-known/openid-configuration")
    }

    /// What Mesa asks for: who the person is. Microsoft and others renew a sign-in only when
    /// `offline_access` is asked for too; Google has no such scope.
    pub fn scopes(&self) -> &'static [&'static str] {
        match self.kind {
            Kind::Google => &["openid", "email", "profile"],
            _ => &["openid", "email", "profile", "offline_access"],
        }
    }

    /// The host in the address a sign-in comes back to. Microsoft takes any port only at `localhost`;
    /// the listener is on 127.0.0.1 all the same.
    pub fn back(&self) -> &'static str {
        match self.kind {
            Kind::Microsoft => "localhost",
            _ => "127.0.0.1",
        }
    }

    /// The client a sign-in is made with, or why none can be.
    pub fn usable(&self) -> Result<&str, Failure> {
        if self.kind == Kind::Other {
            let url = url::Url::parse(&self.issuer).ok();
            let host = url
                .as_ref()
                .and_then(|url| url.host_str())
                .unwrap_or_default();
            if host.is_empty() || SHARED.contains(&host.trim_end_matches('.')) {
                let message = format!(
                    "signIn.issuer: {host} signs in anyone's account, so it names no company; use signIn.provider google or microsoft"
                );
                return Err(Failure::new(LOCKED, message));
            }
        }
        self.client.as_deref().ok_or_else(|| {
            let message = format!(
                "this build of Mesa has no {} client of its own: use a released Mesa, or a client of your company's (signIn.clientId)",
                self.name()
            );
            Failure::new(LOCKED, message)
        })
    }

    pub fn allows(&self, company: &str) -> bool {
        self.companies.iter().any(|allowed| allowed == company)
    }

    /// Whether `kept` was made with this provider and client; the company is asked apart.
    pub fn is_of(&self, kept: &Kept) -> bool {
        let issuer = match self.kind {
            Kind::Microsoft => self.issuer.replace("{tenantid}", &kept.person.company),
            _ => self.issuer.clone(),
        };
        issuer == kept.person.iss && self.client.as_ref() == Some(&kept.client)
    }
}
