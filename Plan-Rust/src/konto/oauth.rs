//! Öffentlicher Desktop-Client. Der Browser erhält nur den PKCE-Challenge.
//! Die Rückleitung ist pro Versuch auf Port, Pfad, Zustand und Host gebunden.
use super::{netz, Abbruch, Resultat};
use base64::{engine::general_purpose::URL_SAFE_NO_PAD as B64, Engine};
use ring::{
    rand::{SecureRandom, SystemRandom},
    signature,
};
use serde_json::Value;
use sha2::{Digest, Sha256};
use std::io::{BufRead, BufReader, Read, Write};
use std::net::{TcpListener, TcpStream};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};
use url::Url;
use zeroize::Zeroizing;

const DYNAMIC: &str = "dynamic_agent_client";
const AUTH: &str = "https://auth.openai.com/api/accounts/authorize";
const SCOPES: &str =
    "openid profile email offline_access resource.invoke chatgpt.tokens.use.direct";
const ROUTE: &str = "/auth/callback";
const INVALID: &str = "Die Anmeldebestätigung ist ungültig. Bitte neu anmelden.";
pub(super) fn now() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_secs()
}
fn random<const N: usize>() -> Resultat<[u8; N]> {
    let mut buf = [0; N];
    SystemRandom::new()
        .fill(&mut buf)
        .map_err(|_| "Zufallsquelle nicht verfügbar.")?;
    Ok(buf)
}
pub(super) fn host_id() -> Resultat<String> {
    let mut bytes = random::<16>()?;
    bytes[6] = (bytes[6] & 15) | 64;
    bytes[8] = (bytes[8] & 63) | 128;
    let s = format!("{:032x}", u128::from_be_bytes(bytes));
    Ok(format!(
        "urn:uuid:{}-{}-{}-{}-{}",
        &s[..8],
        &s[8..12],
        &s[12..16],
        &s[16..20],
        &s[20..]
    ))
}
pub(super) fn value<'v>(v: &'v Value, name: &str) -> Resultat<&'v str> {
    v.get(name)
        .and_then(|v| v.as_str())
        .filter(|s| !s.trim().is_empty() && s.len() <= 65536 && !s.chars().any(char::is_control))
        .ok_or_else(|| INVALID.to_owned())
}
struct Attempt {
    redirect: String,
    state: String,
    nonce: String,
    verifier: Zeroizing<String>,
    client: Option<String>,
}
struct Grant {
    client: String,
    code: Zeroizing<String>,
}
impl Attempt {
    fn new(port: u16, client: Option<String>) -> Resultat<Self> {
        Ok(Self {
            redirect: format!("http://127.0.0.1:{port}{ROUTE}"),
            client,
            state: B64.encode(random::<32>()?),
            nonce: B64.encode(random::<32>()?),
            verifier: Zeroizing::new(B64.encode(random::<48>()?)),
        })
    }
    fn url(&self, host: &str, email: Option<&str>, hint: Option<&str>) -> Url {
        let mut u = Url::parse(AUTH).unwrap();
        let challenge = B64.encode(Sha256::digest(self.verifier.as_bytes()));
        u.query_pairs_mut().extend_pairs([
            ("client_id", self.client.as_deref().unwrap_or(DYNAMIC)),
            ("ext_agent_host_id", host),
            ("response_type", "code"),
            ("redirect_uri", self.redirect.as_str()),
            ("scope", SCOPES),
            ("resource", netz::RESOURCE),
            ("state", &self.state),
            ("nonce", &self.nonce),
            ("code_challenge_method", "S256"),
            ("code_challenge", &challenge),
        ]);
        if self.client.is_none() {
            u.query_pairs_mut()
                .append_pair("agent_name_hint", "KIONOV.plan");
        } else {
            if let Some(email) = email.filter(|s| !s.is_empty()) {
                u.query_pairs_mut().append_pair("login_hint", email);
            }
            if let Some(hint) = hint.filter(|s| !s.is_empty()) {
                u.query_pairs_mut().append_pair("id_token_hint", hint);
            }
        }
        u
    }
    fn callback(&self, target: &str) -> Resultat<Grant> {
        let query = target
            .strip_prefix("/auth/callback?")
            .filter(|s| !s.contains('#') && s.len() < 16384)
            .ok_or(INVALID)?;
        let mut params = std::collections::BTreeMap::new();
        for (k, v) in url::form_urlencoded::parse(query.as_bytes()) {
            if params.insert(k, v).is_some() {
                return Err(INVALID.into());
            }
        }
        if params.get("state").map(|v| v.as_ref()) != Some(self.state.as_str()) {
            return Err(INVALID.into());
        }
        if params.contains_key("error") {
            return Err("Anmeldung abgelehnt oder ChatGPT-Plan nicht freigegeben.".into());
        }
        let client = params
            .get("client_id")
            .map(|v| v.as_ref())
            .or(self.client.as_deref())
            .ok_or(INVALID)?;
        if client == DYNAMIC
            || client.is_empty()
            || client.len() > 512
            || !client
                .bytes()
                .all(|b| b.is_ascii_alphanumeric() || b"_-.".contains(&b))
            || self.client.as_deref().is_some_and(|s| s != client)
        {
            return Err(INVALID.into());
        }
        let code = params
            .get("code")
            .filter(|s| !s.is_empty() && !s.chars().any(char::is_control))
            .ok_or(INVALID)?;
        Ok(Grant {
            client: client.to_owned(),
            code: Zeroizing::new(code.to_string()),
        })
    }
    fn receive(&self, stream: &mut TcpStream) -> Resultat<Grant> {
        let _ = stream.set_read_timeout(Some(Duration::from_secs(2)));
        let _ = stream.set_write_timeout(Some(Duration::from_secs(1)));
        let mut r = BufReader::new(stream.take(24576));
        let mut req = String::new();
        r.read_line(&mut req).map_err(|_| INVALID)?;
        let mut f = req.split_whitespace();
        if f.next() != Some("GET") {
            return Err(INVALID.into());
        }
        let target = f.next().ok_or(INVALID)?;
        if !matches!(f.next(), Some("HTTP/1.1" | "HTTP/1.0")) || f.next().is_some() {
            return Err(INVALID.into());
        }
        let want = self
            .redirect
            .trim_start_matches("http://")
            .trim_end_matches(ROUTE);
        let mut found = false;
        for _ in 0..96 {
            let mut line = String::new();
            if r.read_line(&mut line).map_err(|_| INVALID)? == 0 {
                break;
            }
            if line == "\r\n" || line == "\n" {
                if found {
                    return self.callback(target);
                }
                break;
            }
            if let Some((key, val)) = line.split_once(':') {
                if key.eq_ignore_ascii_case("host") {
                    if found || val.trim() != want {
                        return Err(INVALID.into());
                    }
                    found = true;
                }
            }
        }
        Err(INVALID.into())
    }
    fn listen(&self, listener: &TcpListener, cancel: &Abbruch) -> Resultat<Grant> {
        let started = Instant::now();
        while started.elapsed() < Duration::from_secs(300) {
            cancel.check()?;
            match listener.accept() {
                Ok((mut stream, peer)) if peer.ip().is_loopback() => {
                    let result = self.receive(&mut stream);
                    let (status, body) = if result.is_ok() {
                        ("200 OK","Rückmeldung erhalten. Kehre zu KIONOV.plan zurück. Dort wird dein Zugang geprüft.")
                    } else {
                        (
                            "400 Bad Request",
                            "Diese Rückmeldung wurde verworfen. Bitte in KIONOV.plan prüfen.",
                        )
                    };
                    let _=write!(stream,"HTTP/1.1 {status}\r\nContent-Type: text/plain; charset=utf-8\r\nContent-Length: {}\r\nCache-Control: no-store\r\nReferrer-Policy: no-referrer\r\nContent-Security-Policy: default-src 'none'; frame-ancestors 'none'\r\nConnection: close\r\n\r\n{body}",body.len());
                    if result.as_ref().is_err_and(|e| e == INVALID) {
                        continue;
                    }
                    return result;
                }
                Ok(_) => continue,
                Err(e) if e.kind() == std::io::ErrorKind::WouldBlock => {
                    std::thread::sleep(Duration::from_millis(60))
                }
                Err(_) => return Err("Lokale Rückleitung wurde unterbrochen.".into()),
            }
        }
        Err("Die Anmeldezeit ist abgelaufen. Bitte erneut anmelden.".into())
    }
}
fn decode(s: &str) -> Resultat<Vec<u8>> {
    B64.decode(s).map_err(|_| INVALID.into())
}
fn claims(c: &Value, client: &str, nonce: &str, now: u64) -> Resultat<(String, String)> {
    let aud = &c["aud"];
    let ok = if let Some(list) = aud.as_array() {
        list.iter().any(|v| v.as_str() == Some(client))
            && (list.len() == 1 || c["azp"].as_str() == Some(client))
    } else {
        aud.as_str() == Some(client)
    };
    if !ok
        || value(c, "iss")? != netz::ISSUER
        || value(c, "nonce")? != nonce
        || c.get("azp").is_some_and(|v| v.as_str() != Some(client))
        || c["exp"].as_u64().unwrap_or(0) <= now
        || c["nbf"]
            .as_u64()
            .is_some_and(|n| n > now.saturating_add(30))
        || c["iat"]
            .as_u64()
            .is_some_and(|n| n > now.saturating_add(30))
    {
        return Err(INVALID.into());
    }
    let sub = value(c, "sub")?;
    let email = value(c, "email")
        .ok()
        .filter(|s| s.len() <= 320 && c["email_verified"] != false)
        .unwrap_or_default();
    Ok((sub.to_owned(), email.to_owned()))
}
fn verify(jwt: &str, client: &str, nonce: &str, keys: &Value) -> Resultat<(String, String)> {
    let (signed, sig) = jwt.rsplit_once('.').ok_or(INVALID)?;
    let (head, payload) = signed.split_once('.').ok_or(INVALID)?;
    let h: Value = serde_json::from_slice(&decode(head)?).map_err(|_| INVALID)?;
    if value(&h, "alg")? != "RS256" || h.get("crit").is_some() {
        return Err(INVALID.into());
    }
    let kid = value(&h, "kid")?;
    let key = keys["keys"]
        .as_array()
        .and_then(|ks| {
            ks.iter().find(|k| {
                k["kid"].as_str() == Some(kid)
                    && k["kty"] == "RSA"
                    && k.get("use").is_none_or(|v| v == "sig")
                    && k.get("alg").is_none_or(|v| v == "RS256")
            })
        })
        .ok_or(INVALID)?;
    let pk = signature::RsaPublicKeyComponents {
        n: decode(value(key, "n")?)?,
        e: decode(value(key, "e")?)?,
    };
    pk.verify(
        &signature::RSA_PKCS1_2048_8192_SHA256,
        signed.as_bytes(),
        &decode(sig)?,
    )
    .map_err(|_| INVALID)?;
    let c: Value = serde_json::from_slice(&decode(payload)?).map_err(|_| INVALID)?;
    claims(&c, client, nonce, now())
}
pub(super) struct Identity {
    pub client: String,
    pub sub: String,
    pub email: String,
    pub token: Value,
}
pub(super) fn login(
    host: &str,
    client: Option<String>,
    email: Option<&str>,
    hint: Option<&str>,
    cancel: &Abbruch,
) -> Resultat<Identity> {
    let listener =
        TcpListener::bind(("127.0.0.1", 0)).map_err(|_| "Kein freier Port für die Anmeldung.")?;
    listener.set_nonblocking(true).map_err(|_| INVALID)?;
    let a = Attempt::new(listener.local_addr().map_err(|_| INVALID)?.port(), client)?;
    let url = a.url(host, email, hint);
    cancel.check()?;
    webbrowser::open(url.as_str())
        .map_err(|_| "Der Systembrowser konnte nicht geöffnet werden.")?;
    let grant = a.listen(&listener, cancel)?;
    drop(listener);
    cancel.check()?;
    let token = netz::token(&[
        ("grant_type", "authorization_code"),
        ("client_id", &grant.client),
        ("code", &grant.code),
        ("code_verifier", &a.verifier),
        ("redirect_uri", &a.redirect),
        ("resource", netz::RESOURCE),
    ])?;
    let (sub, email) = verify(
        value(&token, "id_token")?,
        &grant.client,
        &a.nonce,
        &netz::signing_keys()?,
    )?;
    Ok(Identity {
        client: grant.client,
        sub,
        email,
        token,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;
    #[test]
    fn authorization_is_fresh_and_tied_to_issued_client() {
        let a = Attempt::new(2468, None).unwrap();
        let b = Attempt::new(2468, Some("issued".into())).unwrap();
        let host = host_id().unwrap();
        assert_ne!(a.state, b.state);
        assert_ne!(a.nonce, b.nonce);
        let first = a.url(&host, None, None);
        assert!(!first.as_str().contains(a.verifier.as_str()));
        let p: std::collections::HashMap<_, _> = first.query_pairs().collect();
        assert_eq!(p["client_id"], DYNAMIC);
        assert_eq!(p["agent_name_hint"], "KIONOV.plan");
        assert_eq!(
            p["code_challenge"],
            B64.encode(Sha256::digest(a.verifier.as_bytes()))
        );
        assert_eq!(p["ext_agent_host_id"], host);
        let next = b.url(&host, Some("name@example.org"), None);
        assert!(!next.as_str().contains("agent_name_hint"));
        let target = format!("{ROUTE}?code=one&state={}", a.state);
        assert!(a.callback(&target).is_err());
        assert_eq!(
            a.callback(&format!("{target}&client_id=registered"))
                .unwrap()
                .client,
            "registered"
        );
        for evil in [
            "dynamic_agent_client",
            "",
            "issued&code=two",
            "issued&state=two",
            "issued&error=access_denied",
        ] {
            assert!(a.callback(&format!("{target}&client_id={evil}")).is_err());
        }
        let target = format!("{ROUTE}?code=one&state={}", b.state);
        assert_eq!(b.callback(&target).unwrap().client, "issued");
        assert!(b.callback(&format!("{target}&client_id=wrong")).is_err());
        assert!(a.callback(&format!("{target}&client_id=wrong")).is_err());
    }
    #[test]
    fn token_claims_must_match() {
        let c = json!({"aud":"x","exp":102,"sub":"42","nonce":"a","iss":netz::ISSUER});
        assert_eq!(claims(&c, "x", "a", 101).unwrap().0, "42");
        for (k, v) in [
            ("aud", json!(["x", "y"])),
            ("exp", json!(101)),
            ("nonce", json!("b")),
            ("iss", json!("other")),
            ("sub", json!("")),
        ] {
            let mut bad = c.clone();
            bad[k] = v;
            assert!(claims(&bad, "x", "a", 101).is_err());
        }
        assert!(verify("e30.e30.bad", "x", "a", &json!({})).is_err());
    }
    #[test]
    fn signed_identity_needs_matching_public_key_and_nonce() {
        let fixture: Value =
            serde_json::from_str(include_str!("../../Test/KI-07/Pruefsignatur.json")).unwrap();
        let token = fixture["jwt"].as_str().unwrap();
        let keys = &fixture["jwks"];
        let (subject, email) = verify(token, "offline-client", "only-fixture", keys).unwrap();
        assert_eq!(subject, "synthetic");
        assert_eq!(email, "test@example.org");
        assert!(verify(token, "offline-client", "other", keys).is_err());
        assert!(verify(token, "foreign", "only-fixture", keys).is_err());
        let mut bad_keys = keys.clone();
        bad_keys["keys"][0]["kid"] = json!("unknown");
        assert!(verify(token, "offline-client", "only-fixture", &bad_keys).is_err());
        let mut bad = token.to_string();
        let i = bad.rfind('.').unwrap() + 4;
        bad.replace_range(i..i + 1, if &token[i..i + 1] == "A" { "B" } else { "A" });
        assert!(verify(&bad, "offline-client", "only-fixture", keys).is_err());
    }
    #[test]
    fn local_callback_checks_path_and_host() {
        let l = TcpListener::bind(("127.0.0.1", 0)).unwrap();
        let addr = l.local_addr().unwrap();
        let a = Attempt::new(addr.port(), None).unwrap();
        for (host, ok) in [("example.org".to_string(), false), (addr.to_string(), true)] {
            let mut c = TcpStream::connect(addr).unwrap();
            let (mut s, _) = l.accept().unwrap();
            write!(
                c,
                "GET {ROUTE}?code=ok&state={}&client_id=ok HTTP/1.1\r\nHost: {host}\r\n\r\n",
                a.state
            )
            .unwrap();
            assert_eq!(a.receive(&mut s).is_ok(), ok);
        }
    }
}
