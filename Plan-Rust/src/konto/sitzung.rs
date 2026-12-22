use super::{netz, oauth, tresor::Vault, Abbruch, Resultat};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use zeroize::{ZeroizeOnDrop, Zeroizing};
const CHANGED: &str =
    "Das Konto hat sich geändert. Konto neu laden und die Übermittlung wiederholen.";
const LOGIN: &str = "Melde dich zuerst über dein ChatGPT-Konto an.";
const GRANT: &str = "ChatGPT-Plannutzung fehlt. Bitte beim Anmelden ausdrücklich erlauben.";
#[derive(Serialize, Deserialize, ZeroizeOnDrop)]
struct Tokens {
    access: String,
    refresh: String,
    id: String,
    expires: u64,
    scope: String,
}
impl Tokens {
    fn parse(raw: &Value, old: Option<&Self>, now: u64) -> Resultat<Self> {
        if !oauth::value(raw, "token_type")?.eq_ignore_ascii_case("bearer") {
            return Err("Anmeldeart nicht unterstützt.".into());
        }
        let expires = raw["expires_in"]
            .as_u64()
            .filter(|x| *x > 0)
            .and_then(|d| now.checked_add(d))
            .ok_or("Ungültige Sitzungsdauer.")?;
        let copy = |key: &str, fallback: Option<&String>| -> Resultat<String> {
            if raw.get(key).is_none() {
                return fallback
                    .cloned()
                    .ok_or_else(|| "Anmeldedaten unvollständig.".into());
            }
            Ok(oauth::value(raw, key)?.to_owned())
        };
        Ok(Self {
            access: oauth::value(raw, "access_token")?.to_owned(),
            expires,
            refresh: copy("refresh_token", old.map(|o| &o.refresh))?,
            // Nur eine im Browserfluss mit Nonce geprüfte Identität als Hinweis verwenden.
            id: if let Some(old) = old {
                old.id.clone()
            } else {
                oauth::value(raw, "id_token")?.to_string()
            },
            scope: if raw.get("scope").is_none() {
                old.map(|o| o.scope.clone()).unwrap_or_default()
            } else {
                raw["scope"].as_str().unwrap_or("").to_owned()
            },
        })
    }
    fn enabled(&self) -> bool {
        self.scope
            .split_ascii_whitespace()
            .any(|s| s == "chatgpt.tokens.use.direct")
    }
}
#[derive(Serialize, Deserialize)]
struct Identity {
    client: String,
    sub: String,
    email: String,
    generation: String,
    tokens: Option<Tokens>,
}
#[derive(Default, Serialize, Deserialize)]
struct Records {
    accounts: Vec<Identity>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    astra: Option<Key>,
}
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub(super) struct Key {
    client: String,
    generation: String,
}
#[cfg(test)]
impl Key {
    pub(super) fn synthetic() -> Self {
        Self {
            client: "synthetic".into(),
            generation: "one".into(),
        }
    }
}
#[derive(Clone)]
pub(super) struct Profile {
    pub key: Key,
    pub name: String,
    pub logged_in: bool,
    pub allowed: bool,
    pub astra: bool,
}
impl Identity {
    fn key(&self) -> Key {
        Key {
            client: self.client.clone(),
            generation: self.generation.clone(),
        }
    }
    fn profile(&self, index: usize) -> Profile {
        Profile {
            key: self.key(),
            astra: false,
            name: if self.email.is_empty() {
                format!("ChatGPT-Konto {}", index + 1)
            } else {
                self.email.clone()
            },
            logged_in: self.tokens.is_some(),
            allowed: self.tokens.as_ref().is_some_and(Tokens::enabled),
        }
    }
}
impl Records {
    fn open() -> Resultat<(Vault, Self)> {
        let v = Vault::open()?;
        let data = match v.read()? {
            Some(buf) => serde_json::from_slice::<Self>(&buf)
                .map_err(|_| "Kontoprofile sind beschädigt. Keine Änderung vorgenommen.")?,
            None => Self::default(),
        };
        Ok((v, data))
    }
    fn save(&self, v: &Vault) -> Resultat<()> {
        let bytes = Zeroizing::new(
            serde_json::to_vec(self).map_err(|_| "Kontoprofil kann nicht gespeichert werden.")?,
        );
        v.save(&bytes)
    }
    fn find(&self, key: &Key) -> Resultat<usize> {
        let mut rows = self.accounts.iter().enumerate().filter(|(_, row)| row.key() == *key);
        match (rows.next(), rows.next()) {
            (Some((index, _)), None) => Ok(index),
            _ => Err(CHANGED.into()),
        }
    }
    fn public(&self) -> Vec<Profile> {
        self.accounts
            .iter()
            .enumerate()
            .map(|(i, a)| {
                let mut p = a.profile(i);
                p.astra = self.astra.as_ref() == Some(&p.key);
                p
            })
            .collect()
    }
    fn accept(&mut self, expected: Option<Key>, i: oauth::Identity) -> Resultat<usize> {
        let index = if let Some(k) = expected {
            let idx = self.find(&k)?;
            if self.accounts[idx].sub != i.sub || k.client != i.client {
                return Err(CHANGED.into());
            }
            idx
        } else {
            if self.accounts.iter().any(|a| a.client == i.client) {
                return Err(CHANGED.into());
            }
            self.accounts.len()
        };
        let row = Identity {
            client: i.client,
            sub: i.sub,
            email: i.email,
            generation: oauth::host_id()?,
            tokens: Some(Tokens::parse(&i.token, None, oauth::now())?),
        };
        if index == self.accounts.len() {
            self.accounts.push(row);
        } else {
            self.accounts[index] = row;
        }
        Ok(index)
    }
}
// Die Nummer ist ausschließlich eine Anzeige. Eine neue Anmeldung oder ein
// Widerruf entwertet den alten Schlüssel, auch bei gleicher E-Mail-Adresse.
const PICK: &str = "Bitte das gewünschte Konto für den KI-Agenten festlegen.";
impl Records {
    fn grant(&self, idx: usize) -> Resultat<Key> {
        let row = self.accounts.get(idx).ok_or(LOGIN)?;
        if row.sub.is_empty() || row.client.is_empty() || row.generation.is_empty() {
            return Err(CHANGED.into());
        }
        if !row.tokens.as_ref().is_some_and(Tokens::enabled) {
            return Err(GRANT.into());
        }
        Ok(row.key())
    }
    fn astra_choice(&self) -> Resultat<(Key, usize)> {
        let idx = match &self.astra {
            Some(key) => self.find(key).map_err(|_| PICK)?,
            None if self.accounts.is_empty() => return Err(LOGIN.into()),
            None if self.accounts.len() == 1 => 0,
            None => return Err(PICK.into()),
        };
        Ok((self.grant(idx)?, idx))
    }
    fn choose(&mut self, key: &Key, remember: bool) -> Resultat<usize> {
        let idx = self.find(key)?;
        if remember {
            self.astra = Some(self.grant(idx)?);
        } else if self.astra.as_ref() == Some(key) {
            self.astra = None;
        } else {
            return Err(CHANGED.into());
        }
        Ok(idx)
    }
}
pub(super) fn astra_choice() -> Resultat<(Key, usize)> {
    Records::open()?.1.astra_choice()
}
pub(super) fn choose_astra(key: Key, remember: bool) -> Resultat<(Vec<Profile>, usize)> {
    let (vault, mut records) = Records::open()?;
    let idx = records.choose(&key, remember)?;
    records.save(&vault)?;
    Ok((records.public(), idx))
}

pub(super) fn profiles() -> Resultat<Vec<Profile>> {
    Ok(Records::open()?.1.public())
}
pub(super) fn sign_in(expected: Option<Key>, cancel: &Abbruch) -> Resultat<(Vec<Profile>, usize)> {
    let (vault, data) = Records::open()?;
    let host = vault.host()?;
    let known = expected
        .as_ref()
        .map(|k| data.find(k))
        .transpose()?
        .map(|n| &data.accounts[n]);
    drop(vault);
    let incoming = oauth::login(
        &host,
        known.map(|v| v.client.clone()),
        known.map(|v| v.email.as_str()),
        known.and_then(|v| v.tokens.as_ref()).map(|t| t.id.as_str()),
        cancel,
    )?;
    drop(data);
    cancel.check()?;
    let (v, mut data) = Records::open()?;
    if v.host()? != host {
        return Err(CHANGED.into());
    }
    let idx = data.accept(expected, incoming)?;
    cancel.check()?;
    data.save(&v)?;
    Ok((data.public(), idx))
}
pub(super) fn sign_out(key: Key) -> Resultat<(Vec<Profile>, usize, bool)> {
    let (v, mut data) = Records::open()?;
    let idx = data.find(&key)?;
    let row = &mut data.accounts[idx];
    let confirmed = if let Some(token) = row.tokens.take() {
        netz::revoke(&token.refresh, &row.client).is_ok()
    } else {
        true
    };
    row.generation = oauth::host_id()?;
    data.save(&v)?;
    Ok((data.public(), idx, confirmed))
}
pub(super) fn access(key: &Key, cancel: &Abbruch) -> Resultat<Zeroizing<String>> {
    checked_access(key, cancel, false)
}
pub(super) fn astra_access(key: &Key, cancel: &Abbruch) -> Resultat<Zeroizing<String>> {
    checked_access(key, cancel, true)
}
fn checked_access(key: &Key, cancel: &Abbruch, astra: bool) -> Resultat<Zeroizing<String>> {
    cancel.check()?;
    let (v, mut data) = Records::open()?;
    if astra && data.astra_choice()?.0 != *key {
        return Err(CHANGED.into());
    }
    let idx = data.find(key)?;
    let row = &mut data.accounts[idx];
    let token = row.tokens.as_ref().ok_or(LOGIN)?;
    if !token.enabled() {
        return Err(GRANT.into());
    }
    if token.expires <= oauth::now().saturating_add(90) {
        let response = netz::token(&[
            ("grant_type", "refresh_token"),
            ("client_id", &row.client),
            ("refresh_token", &token.refresh),
            ("resource", netz::RESOURCE),
        ])?;
        row.tokens = Some(Tokens::parse(&response, Some(token), oauth::now())?);
        // Auch beim Abbruch muss ein bereits rotierter Token erhalten bleiben.
        data.save(&v)?;
    }
    cancel.check()?;
    let current = data.accounts[idx].tokens.as_ref().ok_or(LOGIN)?;
    if !current.enabled() {
        return Err(GRANT.into());
    }
    Ok(Zeroizing::new(current.access.clone()))
}
#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;
    fn raw() -> Value {
        json!({"access_token":"fake","id_token":"id","refresh_token":"one","token_type":"Bearer","expires_in":120,"scope":"openid resource.invoke chatgpt.tokens.use.direct"})
    }
    #[test]
    fn no_access_without_direct_grant() {
        for value in [
            json!("openid"),
            json!("openid notchatgpt.tokens.use.direct"),
            Value::Null,
        ] {
            let mut r = raw();
            r["scope"] = value;
            assert!(!Tokens::parse(&r, None, 0).unwrap().enabled());
        }
    }
    #[test]
    fn refresh_rotation_and_limits() {
        let t = Tokens::parse(&raw(), None, 90).unwrap();
        assert_eq!(t.expires, 210);
        let mut next = json!({"access_token":"fake2","refresh_token":"two","token_type":"Bearer","expires_in":600});
        let u = Tokens::parse(&next, Some(&t), 140).unwrap();
        assert_eq!(u.refresh, "two");
        assert_eq!(u.access, "fake2");
        assert_eq!(u.expires, 740);
        assert!(u.enabled());
        next["scope"] = json!("openid");
        assert!(!Tokens::parse(&next, Some(&u), 160).unwrap().enabled());
        next["expires_in"] = json!(-1);
        assert!(Tokens::parse(&next, Some(&u), 160).is_err());
    }
    #[test]
    fn astra_auswahl_ueberlebt_reihenfolge_aber_keinen_identitaetswechsel() {
        let mut db: Records = serde_json::from_value(json!({"accounts":[]})).unwrap();
        assert!(db.astra_choice().is_err());
        let mk = |id:&str| oauth::Identity {
            client: format!("client-{id}"), sub: id.into(),
            email: "gleicher-anzeigename".into(), token: raw(),
        };
        db.accept(None, mk("eins")).unwrap();
        let first = db.accounts[0].key();
        assert_eq!(db.astra_choice().unwrap(), (first.clone(),0));
        db.accept(None, mk("zwei")).unwrap();
        let second = db.accounts[1].key();
        assert!(db.astra_choice().is_err());
        assert!(!db.public().iter().any(|p| p.astra));
        db.choose(&first,true).unwrap();
        let bytes = serde_json::to_vec(&db).unwrap();
        let mut db: Records = serde_json::from_slice(&bytes).unwrap();
        assert_eq!(db.astra_choice().unwrap(), (first.clone(),0));
        db.accounts.swap(0,1);
        assert_eq!(db.astra_choice().unwrap(), (first.clone(),1));
        assert!(db.public()[1].astra && !db.public()[0].astra);
        assert!(db.choose(&second,false).is_err());
        db.choose(&first,false).unwrap();
        assert!(db.astra_choice().is_err());
        db.choose(&second,true).unwrap();
        db.accept(Some(second.clone()),mk("zwei")).unwrap();
        assert!(db.astra_choice().is_err());
        assert!(db.choose(&second,true).is_err());
        db.choose(&first,true).unwrap();
        db.accounts[1].tokens.as_mut().unwrap().scope.clear();
        assert!(db.astra_choice().is_err());
        assert!(db.choose(&first,true).is_err());
        db.accounts[1].tokens = None;
        assert!(db.astra_choice().is_err());
        db.accounts.remove(1);
        assert!(db.astra_choice().is_err());
    }
    #[test]
    fn switching_account_invalidates_consent() {
        let mut db = Records::default();
        let mk = |sub: &str| oauth::Identity {
            client: "issued".into(),
            sub: sub.into(),
            email: "".into(),
            token: raw(),
        };
        db.accept(None, mk("a")).unwrap();
        let key = db.accounts[0].key();
        assert!(db.accept(Some(key.clone()), mk("b")).is_err());
        assert_eq!(db.accounts[0].sub, "a");
        assert!(db.accept(None, mk("c")).is_err());
        db.accept(Some(key.clone()), mk("a")).unwrap();
        assert!(db.find(&key).is_err());
    }
}
