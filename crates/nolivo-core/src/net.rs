//! The only code that talks to the network, and only when the user asks for a
//! page or a file. No cookies, no referrer, no credentials, and no address on
//! this computer or the local network.

use crate::{Error, Result};
use std::io::Read;
use std::net::{IpAddr, Ipv4Addr, SocketAddr};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant};
use ureq::unversioned::resolver::{DefaultResolver, ResolvedSocketAddrs, Resolver};
use ureq::unversioned::transport::{DefaultConnector, NextTimeout};

const MAX_REDIRECTS: usize = 5;
const PER_REQUEST: Duration = Duration::from_secs(20);
const AGENT_NAME: &str = concat!(
    "Nolivo/",
    env!("CARGO_PKG_VERSION"),
    " (personal web archive)"
);

/// What a fetch may reach. The app uses the default: the public internet only.
#[derive(Debug, Clone, Copy, Default)]
pub struct NetPolicy {
    /// Also allow this computer and the local network. For tests.
    pub allow_local: bool,
}

/// Lets the interface stop a long operation.
pub type Cancel = Arc<AtomicBool>;

pub(crate) fn check_cancel(cancel: &Cancel) -> Result<()> {
    if cancel.load(Ordering::Relaxed) {
        return Err(Error::Backup("cancelled"));
    }
    Ok(())
}

fn public_v4(ip: Ipv4Addr) -> bool {
    let [a, b, c, _] = ip.octets();
    !(ip.is_private()
        || ip.is_loopback()
        || ip.is_link_local()
        || ip.is_broadcast()
        || ip.is_multicast()
        || ip.is_documentation()
        || a == 0
        || a >= 240
        || (a == 100 && (64..128).contains(&b))
        || (a == 192 && b == 0 && c == 0)
        || (a == 198 && (18..20).contains(&b)))
}

pub(crate) fn is_public(ip: IpAddr) -> bool {
    match ip {
        IpAddr::V4(ip) => public_v4(ip),
        IpAddr::V6(ip) => {
            if let Some(mapped) = ip.to_ipv4_mapped() {
                return public_v4(mapped);
            }
            let s = ip.segments();
            // Only global unicast (2000::/3), without the ranges that wrap IPv4.
            (s[0] & 0xe000) == 0x2000
                && s[0] != 0x2002
                && !(s[0] == 0x2001 && s[1] == 0)
                && !(s[0] == 0x2001 && s[1] == 0x0db8)
        }
    }
}

/// Checks the addresses actually connected to, so a name cannot lie.
#[derive(Debug)]
struct Guard {
    inner: DefaultResolver,
    allow_local: bool,
}

impl Resolver for Guard {
    fn resolve(
        &self,
        uri: &ureq::http::Uri,
        config: &ureq::config::Config,
        timeout: NextTimeout,
    ) -> std::result::Result<ResolvedSocketAddrs, ureq::Error> {
        let found = self.inner.resolve(uri, config, timeout)?;
        if self.allow_local || found.iter().all(|a: &SocketAddr| is_public(a.ip())) {
            return Ok(found);
        }
        Err(ureq::Error::Io(std::io::Error::new(
            std::io::ErrorKind::PermissionDenied,
            "local address",
        )))
    }
}

/// Accepts what a person would type, and only web addresses.
pub fn normalize_url(input: &str) -> Result<url::Url> {
    let invalid = Error::Invalid("bad_url");
    let text = input.trim();
    if text.is_empty() || text.len() > 2000 || text.chars().any(char::is_control) {
        return Err(invalid);
    }
    let with_scheme = if text.contains("://") {
        text.to_string()
    } else {
        format!("https://{text}")
    };
    let mut url = url::Url::parse(&with_scheme).map_err(|_| Error::Invalid("bad_url"))?;
    if !matches!(url.scheme(), "http" | "https")
        || url.host_str().is_none_or(|h| h.is_empty())
        || !url.username().is_empty()
        || url.password().is_some()
    {
        return Err(invalid);
    }
    url.set_fragment(None);
    Ok(url)
}

pub(crate) struct Fetched {
    /// Where the redirects ended.
    pub url: url::Url,
    /// Lowercase, without parameters.
    pub media_type: String,
    pub charset: Option<String>,
    pub bytes: Vec<u8>,
}

pub(crate) struct Client {
    agent: ureq::Agent,
    pub cancel: Cancel,
    deadline: Instant,
}

impl Client {
    pub(crate) fn new(policy: NetPolicy, cancel: Cancel, budget: Duration) -> Self {
        // ring builds on every platform without extra tools.
        #[allow(deprecated)]
        let tls = ureq::tls::TlsConfig::builder()
            .unversioned_rustls_crypto_provider(Arc::new(rustls::crypto::ring::default_provider()))
            .build();
        let config = ureq::Agent::config_builder()
            .tls_config(tls)
            // A proxy would do the name lookup where it cannot be checked.
            .proxy(None)
            // Redirects are followed here, so each one is checked.
            .max_redirects(0)
            .max_redirects_will_error(false)
            .http_status_as_error(false)
            .timeout_global(Some(PER_REQUEST))
            .user_agent(AGENT_NAME)
            .build();
        let resolver = Guard {
            inner: DefaultResolver::default(),
            allow_local: policy.allow_local,
        };
        Self {
            agent: ureq::Agent::with_parts(config, DefaultConnector::default(), resolver),
            cancel,
            deadline: Instant::now() + budget,
        }
    }

    /// Downloads at most `limit` bytes. `progress` gets the bytes so far.
    pub(crate) fn get(
        &self,
        url: &url::Url,
        limit: usize,
        progress: &mut dyn FnMut(usize),
    ) -> Result<Fetched> {
        let mut url = url.clone();
        for _ in 0..=MAX_REDIRECTS {
            check_cancel(&self.cancel)?;
            if Instant::now() > self.deadline {
                return Err(Error::Backup("fetch_timeout"));
            }
            let response = self.agent.get(url.as_str()).call().map_err(|e| match e {
                ureq::Error::Timeout(_) => Error::Backup("fetch_timeout"),
                ureq::Error::Io(e) if e.kind() == std::io::ErrorKind::PermissionDenied => {
                    Error::Backup("local_address")
                }
                _ => Error::Backup("fetch_failed"),
            })?;
            let status = response.status().as_u16();
            if (300..400).contains(&status) {
                let next = response
                    .headers()
                    .get("location")
                    .and_then(|v| v.to_str().ok())
                    .and_then(|v| url.join(v).ok())
                    .ok_or(Error::Backup("fetch_failed"))?;
                url = normalize_url(next.as_str())?;
                continue;
            }
            match status {
                200..=299 => {}
                401 | 403 | 407 => return Err(Error::Backup("fetch_denied")),
                404 | 410 => return Err(Error::Backup("fetch_not_found")),
                _ => return Err(Error::Backup("fetch_failed")),
            }
            let content_type = response
                .headers()
                .get("content-type")
                .and_then(|v| v.to_str().ok())
                .unwrap_or("")
                .to_ascii_lowercase();
            let mut parts = content_type.split(';').map(str::trim);
            let media_type = parts.next().unwrap_or("").to_string();
            let charset = parts
                .find_map(|p| p.strip_prefix("charset="))
                .map(|c| c.trim_matches('"').to_string());

            let mut reader = response.into_body().into_reader();
            let mut bytes = Vec::new();
            let mut block = vec![0u8; 64 * 1024];
            loop {
                check_cancel(&self.cancel)?;
                let n = reader
                    .read(&mut block)
                    .map_err(|_| Error::Backup("fetch_failed"))?;
                if n == 0 {
                    break;
                }
                if bytes.len() + n > limit {
                    return Err(Error::Backup("fetch_too_large"));
                }
                bytes.extend_from_slice(&block[..n]);
                progress(bytes.len());
            }
            return Ok(Fetched {
                url,
                media_type,
                charset,
                bytes,
            });
        }
        Err(Error::Backup("too_many_redirects"))
    }
}
