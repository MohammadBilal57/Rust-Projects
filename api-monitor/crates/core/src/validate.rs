//! URL validation shared by the API (fast-fail at registration) and the worker
//! (authoritative check after DNS resolution, because a hostname can resolve to
//! a private address).

use std::net::{IpAddr, Ipv4Addr, Ipv6Addr};

use url::{Host, Url};

pub const MAX_URL_LEN: usize = 2048;

pub fn validate_monitor_url(raw: &str) -> Result<Url, String> {
    let raw = raw.trim();
    if raw.len() > MAX_URL_LEN {
        return Err(format!("url must be at most {MAX_URL_LEN} characters"));
    }
    let url = Url::parse(raw).map_err(|_| "url is not valid".to_string())?;

    if !matches!(url.scheme(), "http" | "https") {
        return Err("only http and https URLs are allowed".into());
    }
    if !url.username().is_empty() || url.password().is_some() {
        return Err("credentials in the URL are not allowed".into());
    }

    match url.host() {
        None => return Err("url must include a host".into()),
        Some(Host::Domain(d)) => {
            let d = d.to_ascii_lowercase();
            if d == "localhost"
                || d.ends_with(".localhost")
                || d.ends_with(".local")
                || d.ends_with(".internal")
            {
                return Err("this host is not allowed".into());
            }
        }
        Some(Host::Ipv4(ip)) => {
            if is_blocked_ip(IpAddr::V4(ip)) {
                return Err("private or reserved IP addresses are not allowed".into());
            }
        }
        Some(Host::Ipv6(ip)) => {
            if is_blocked_ip(IpAddr::V6(ip)) {
                return Err("private or reserved IP addresses are not allowed".into());
            }
        }
    }
    Ok(url)
}

/// True for addresses a monitor must never connect to: loopback, private
/// ranges, link-local (including the cloud metadata address 169.254.169.254),
/// CGNAT, multicast, reserved, etc.
pub fn is_blocked_ip(ip: IpAddr) -> bool {
    match ip {
        IpAddr::V4(v4) => blocked_v4(v4),
        IpAddr::V6(v6) => {
            if let Some(mapped) = v6.to_ipv4_mapped() {
                return blocked_v4(mapped);
            }
            blocked_v6(v6)
        }
    }
}

fn blocked_v4(ip: Ipv4Addr) -> bool {
    let o = ip.octets();
    ip.is_private()
        || ip.is_loopback()
        || ip.is_link_local()
        || ip.is_broadcast()
        || ip.is_unspecified()
        || ip.is_multicast()
        || ip.is_documentation()
        || o[0] == 0                         // 0.0.0.0/8
        || (o[0] == 100 && (o[1] & 0xc0) == 64) // 100.64.0.0/10 CGNAT
        || o[0] >= 240                       // reserved
}

fn blocked_v6(ip: Ipv6Addr) -> bool {
    let s = ip.segments();
    ip.is_loopback()
        || ip.is_unspecified()
        || ip.is_multicast()
        || (s[0] & 0xfe00) == 0xfc00          // fc00::/7 unique local
        || (s[0] & 0xffc0) == 0xfe80          // fe80::/10 link-local
        || (s[0] == 0x64 && s[1] == 0xff9b)   // 64:ff9b::/96 NAT64
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn accepts_public_urls() {
        assert!(validate_monitor_url("https://api.example.com/health").is_ok());
        assert!(validate_monitor_url("http://example.com:8080/v1/ping?x=1").is_ok());
        assert!(validate_monitor_url("https://8.8.8.8/").is_ok());
    }

    #[test]
    fn rejects_bad_schemes_and_credentials() {
        assert!(validate_monitor_url("ftp://example.com").is_err());
        assert!(validate_monitor_url("file:///etc/passwd").is_err());
        assert!(validate_monitor_url("https://user:pw@example.com").is_err());
        assert!(validate_monitor_url("not a url").is_err());
    }

    #[test]
    fn rejects_internal_hosts() {
        for u in [
            "http://localhost/",
            "http://app.localhost/",
            "http://printer.local/",
            "http://db.internal/",
            "http://127.0.0.1/",
            "http://10.0.0.5/",
            "http://192.168.1.1/",
            "http://172.16.0.1/",
            "http://169.254.169.254/latest/meta-data/",
            "http://100.64.0.1/",
            "http://0.0.0.0/",
            "http://[::1]/",
            "http://[fd00::1]/",
            "http://[fe80::1]/",
            "http://[::ffff:127.0.0.1]/",
            "http://2130706433/", // 127.0.0.1 as a decimal integer
        ] {
            assert!(validate_monitor_url(u).is_err(), "{u} should be rejected");
        }
    }
}
