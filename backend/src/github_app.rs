//! Installation tokens of the GitHub App that reads public data.
//!
//! GitHub gives an installation its own hourly budget, apart from every user
//! account. The App is private to the account that owns it, so it has one
//! installation, and that installation reads every public repository. It is a
//! different App from the one people sign in with (`auth.rs`).
//!
//! A token lives for an hour. [`AppTokens`] keeps the current one in memory and
//! mints the next one shortly before it ends, so nothing is stored.

use anyhow::{Context, Result, bail};
use aws_lc_rs::rand::SystemRandom;
use aws_lc_rs::signature::{RSA_PKCS1_SHA256, RsaKeyPair};
use base64::Engine as _;
use base64::engine::general_purpose::{STANDARD, URL_SAFE_NO_PAD};
use chrono::{DateTime, Duration, Utc};
use reqwest::header::HeaderValue;
use serde::Deserialize;
use serde::de::DeserializeOwned;
use tokio::sync::Mutex;

use crate::github::{API_BASE, GithubError};

const CLIENT_ID_VAR: &str = "GITHUB_DATA_APP_CLIENT_ID";
const PRIVATE_KEY_VAR: &str = "GITHUB_DATA_APP_PRIVATE_KEY";

/// A token this close to its end is replaced before it is used again. A
/// request and its redirects finish well inside it.
const RENEW_BEFORE: Duration = Duration::minutes(5);

pub struct AppTokens {
    client_id: String,
    key: RsaKeyPair,
    /// Held while a token is minted, so callers that arrive together share it.
    current: Mutex<Option<Token>>,
}

#[derive(Clone)]
struct Token {
    authorization: HeaderValue,
    expires_at: DateTime<Utc>,
}

#[derive(Deserialize)]
struct Installation {
    id: i64,
    suspended_at: Option<DateTime<Utc>>,
}

#[derive(Deserialize)]
struct AccessToken {
    token: String,
    expires_at: DateTime<Utc>,
}

impl AppTokens {
    /// `Ok(None)` when neither variable is set. One without the other, or a
    /// key that does not parse, is an error: a deployment that is meant to use
    /// the App must not fall back to another credential unnoticed.
    pub fn from_env() -> Result<Option<Self>> {
        let read = |name| std::env::var(name).ok().filter(|v| !v.trim().is_empty());
        match (read(CLIENT_ID_VAR), read(PRIVATE_KEY_VAR)) {
            (None, None) => Ok(None),
            (Some(client_id), Some(key)) => Ok(Some(Self::new(
                client_id.trim().to_string(),
                parse_private_key(key.trim())?,
            ))),
            _ => bail!("set both {CLIENT_ID_VAR} and {PRIVATE_KEY_VAR}, or neither"),
        }
    }

    fn new(client_id: String, key: RsaKeyPair) -> Self {
        Self {
            client_id,
            key,
            current: Mutex::new(None),
        }
    }

    pub fn client_id(&self) -> &str {
        &self.client_id
    }

    /// The `Authorization` header of a token that is still good for a request.
    pub(crate) async fn authorization(
        &self,
        http: &reqwest::Client,
    ) -> Result<HeaderValue, GithubError> {
        let mut current = self.current.lock().await;
        if let Some(token) = current.as_ref()
            && token.expires_at - Utc::now() > RENEW_BEFORE
        {
            return Ok(token.authorization.clone());
        }
        let token = self.mint(http).await?;
        tracing::info!(expires_at = %token.expires_at, "GitHub App token minted");
        let authorization = token.authorization.clone();
        *current = Some(token);
        Ok(authorization)
    }

    /// Drop a token GitHub refused, unless another caller already replaced it.
    pub(crate) async fn reject(&self, refused: &HeaderValue) {
        let mut current = self.current.lock().await;
        if current
            .as_ref()
            .is_some_and(|token| token.authorization == refused)
        {
            *current = None;
        }
    }

    async fn mint(&self, http: &reqwest::Client) -> Result<Token, GithubError> {
        let app = bearer(&self.app_jwt(Utc::now())?)?;
        let installations: Vec<Installation> = answer(
            http.get(format!("{API_BASE}/app/installations"))
                .header(reqwest::header::AUTHORIZATION, app.clone()),
        )
        .await?;
        let installation = installations
            .into_iter()
            .find(|installation| installation.suspended_at.is_none())
            .ok_or_else(|| {
                GithubError::AppToken("the App has no active installation; install it".into())
            })?;
        let token: AccessToken = answer(
            http.post(format!(
                "{API_BASE}/app/installations/{}/access_tokens",
                installation.id
            ))
            .header(reqwest::header::AUTHORIZATION, app),
        )
        .await?;
        Ok(Token {
            authorization: bearer(&token.token)?,
            expires_at: token.expires_at,
        })
    }

    /// The signed claim that proves to GitHub that this is the App.
    fn app_jwt(&self, now: DateTime<Utc>) -> Result<String, GithubError> {
        // GitHub refuses a claim issued in its future or longer than ten
        // minutes, so both ends leave a minute for clock drift.
        let claims = serde_json::json!({
            "iat": (now - Duration::minutes(1)).timestamp(),
            "exp": (now + Duration::minutes(9)).timestamp(),
            "iss": self.client_id,
        });
        let message = format!(
            "{}.{}",
            URL_SAFE_NO_PAD.encode(br#"{"alg":"RS256","typ":"JWT"}"#),
            URL_SAFE_NO_PAD.encode(claims.to_string()),
        );
        let mut signature = vec![0; self.key.public_modulus_len()];
        self.key
            .sign(
                &RSA_PKCS1_SHA256,
                &SystemRandom::new(),
                message.as_bytes(),
                &mut signature,
            )
            .map_err(|_| GithubError::AppToken("the private key cannot sign".into()))?;
        Ok(format!("{message}.{}", URL_SAFE_NO_PAD.encode(signature)))
    }
}

fn bearer(token: &str) -> Result<HeaderValue, GithubError> {
    let mut value =
        HeaderValue::from_str(&format!("Bearer {token}")).map_err(|_| GithubError::InvalidToken)?;
    value.set_sensitive(true);
    Ok(value)
}

async fn answer<T: DeserializeOwned>(request: reqwest::RequestBuilder) -> Result<T, GithubError> {
    let response = request.send().await?;
    let status = response.status();
    if !status.is_success() {
        return Err(GithubError::AppToken(format!("GitHub answered {status}")));
    }
    Ok(response.json().await?)
}

/// The key GitHub hands out is a PEM file. An environment variable is one
/// line, so it holds the base64 of that file.
fn parse_private_key(encoded: &str) -> Result<RsaKeyPair> {
    let pem = STANDARD
        .decode(encoded)
        .ok()
        .and_then(|bytes| String::from_utf8(bytes).ok())
        .with_context(|| {
            format!("{PRIVATE_KEY_VAR} must be the base64 of the App's .pem file, on one line")
        })?;
    let body: String = pem
        .trim()
        .strip_prefix("-----BEGIN RSA PRIVATE KEY-----")
        .and_then(|rest| rest.strip_suffix("-----END RSA PRIVATE KEY-----"))
        .with_context(|| format!("{PRIVATE_KEY_VAR} does not hold an RSA private key"))?
        .split_whitespace()
        .collect();
    let der = STANDARD
        .decode(body)
        .with_context(|| format!("{PRIVATE_KEY_VAR} holds a damaged .pem file"))?;
    RsaKeyPair::from_der(&der)
        .map_err(|error| anyhow::anyhow!("{PRIVATE_KEY_VAR} was refused: {error}"))
}

#[cfg(test)]
mod tests {
    use aws_lc_rs::encoding::{AsDer, Pkcs8V1Der};
    use aws_lc_rs::rsa::KeySize;
    use aws_lc_rs::signature::{KeyPair, RSA_PKCS1_2048_8192_SHA256, UnparsedPublicKey};

    use super::*;

    /// A fresh key in the form GitHub hands out: PKCS#1 in PEM. The PKCS#8
    /// wrapper that the generator writes is a fixed 26 bytes for this size.
    fn pem_file() -> String {
        let key = aws_lc_rs::rsa::KeyPair::generate(KeySize::Rsa2048).unwrap();
        let pkcs8: Pkcs8V1Der = key.as_der().unwrap();
        let body = STANDARD.encode(&pkcs8.as_ref()[26..]);
        let lines: Vec<&str> = body
            .as_bytes()
            .chunks(64)
            .map(|line| std::str::from_utf8(line).unwrap())
            .collect();
        format!(
            "-----BEGIN RSA PRIVATE KEY-----\n{}\n-----END RSA PRIVATE KEY-----\n",
            lines.join("\n")
        )
    }

    #[test]
    fn the_app_claim_is_signed_with_the_key_from_the_environment() {
        let key = parse_private_key(&STANDARD.encode(pem_file())).unwrap();
        let public = UnparsedPublicKey::new(
            &RSA_PKCS1_2048_8192_SHA256,
            key.public_key().as_ref().to_vec(),
        );
        let app = AppTokens::new("Iv23example".into(), key);
        let now = DateTime::from_timestamp(1_800_000_000, 0).unwrap();
        let jwt = app.app_jwt(now).unwrap();

        let (message, signature) = jwt.rsplit_once('.').unwrap();
        public
            .verify(
                message.as_bytes(),
                &URL_SAFE_NO_PAD.decode(signature).unwrap(),
            )
            .expect("GitHub can verify the claim with the App's public key");
        let (_, claims) = message.split_once('.').unwrap();
        let claims: serde_json::Value =
            serde_json::from_slice(&URL_SAFE_NO_PAD.decode(claims).unwrap()).unwrap();
        assert_eq!(claims["iss"], "Iv23example");
        assert_eq!(claims["iat"], 1_799_999_940);
        assert_eq!(claims["exp"], 1_800_000_540);
    }

    #[test]
    fn a_key_in_another_form_is_refused_without_showing_it() {
        let pem = pem_file();
        let secret_line = pem.lines().nth(1).unwrap().to_string();
        for bad in [
            pem.clone(),
            STANDARD.encode("not a key"),
            STANDARD.encode(pem.replace("RSA PRIVATE", "PUBLIC")),
            STANDARD.encode(pem.replace(&secret_line, "")),
        ] {
            let Err(error) = parse_private_key(&bad) else {
                panic!("a malformed key was accepted");
            };
            let shown = format!("{error:#}");
            assert!(shown.contains(PRIVATE_KEY_VAR), "{shown}");
            assert!(!shown.contains(&secret_line), "{shown}");
        }
    }

    #[tokio::test]
    async fn a_token_is_reused_until_github_refuses_it() {
        let key = parse_private_key(&STANDARD.encode(pem_file())).unwrap();
        let app = AppTokens::new("Iv23example".into(), key);
        let good = bearer("ghs_current").unwrap();
        *app.current.lock().await = Some(Token {
            authorization: good.clone(),
            expires_at: Utc::now() + Duration::minutes(30),
        });
        let http = reqwest::Client::new();
        assert_eq!(app.authorization(&http).await.unwrap(), good);

        app.reject(&bearer("ghs_older").unwrap()).await;
        assert!(app.current.lock().await.is_some());
        app.reject(&good).await;
        assert!(app.current.lock().await.is_none());
    }
}
