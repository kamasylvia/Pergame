//! Image-host adapters. Instance config ([Imgbed]/IMGBED_*) is the fallback;
//! a user row in `user_imgbed` overrides it. Provider set mirrors PicGo's
//! built-in uploaders (SM.MS/S.EE, Imgur, GitHub, Qiniu, Aliyun OSS, Tencent
//! COS, Upyun) plus the original generic multipart adapter.

use base64::Engine as _;
use hmac::{Hmac, Mac};
use md5::Md5;
use percent_encoding::{AsciiSet, NON_ALPHANUMERIC, utf8_percent_encode};
use serde::Serialize;
use serde_json::Value;
use sha1::{Digest as _, Sha1};
use sqlx::PgPool;
use uuid::Uuid;

use crate::error::ApiError;

type HmacSha1 = Hmac<Sha1>;

#[derive(Debug, Clone)]
enum Provider {
    Generic(Generic),
    Smms(Smms),
    Imgur(Imgur),
    Github(Github),
    Qiniu(Qiniu),
    Aliyun(Aliyun),
    Tcyun(Tcyun),
    Upyun(Upyun),
}

#[derive(Debug, Clone)]
struct Generic {
    endpoint: String,
    token: String,
    field: String,
    auth_header: String,
    auth_prefix: String,
    response_path: String,
    url_template: String,
}

#[derive(Debug, Clone)]
struct Smms {
    token: String,
    domain: String,
}

#[derive(Debug, Clone)]
struct Imgur {
    client_id: String,
}

#[derive(Debug, Clone)]
struct Github {
    repo: String,
    branch: String,
    token: String,
    path: String,
    custom_url: String,
}

#[derive(Debug, Clone)]
struct Qiniu {
    access_key: String,
    secret_key: String,
    bucket: String,
    url: String,
    area: String,
    options: String,
    path: String,
}

#[derive(Debug, Clone)]
struct Aliyun {
    access_key_id: String,
    access_key_secret: String,
    bucket: String,
    area: String,
    path: String,
    custom_url: String,
}

#[derive(Debug, Clone)]
struct Tcyun {
    version: String,
    secret_id: String,
    secret_key: String,
    bucket: String,
    app_id: String,
    area: String,
    path: String,
    custom_url: String,
    endpoint: String,
    options: String,
}

#[derive(Debug, Clone)]
struct Upyun {
    bucket: String,
    operator: String,
    password: String,
    url: String,
    options: String,
    path: String,
}

#[derive(Debug, Clone)]
pub struct Imgbed {
    provider: Provider,
    client: reqwest::Client,
}

#[derive(Debug, Clone, Serialize)]
pub struct ProviderDef {
    pub id: String,
    pub name: String,
    pub fields: Vec<FieldDef>,
}

#[derive(Debug, Clone, Serialize)]
pub struct FieldDef {
    pub key: String,
    pub label: String,
    pub kind: String,
    pub required: bool,
    pub default: String,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub choices: Vec<String>,
}

#[derive(Debug, Clone)]
pub struct UserRow {
    pub provider: String,
    pub enabled: bool,
    pub config: Value,
}

impl Imgbed {
    /// Instance fallback from `[Imgbed]` / `IMGBED_*`.
    pub fn from_config() -> Option<Self> {
        let cfg = &crate::config::global().imgbed;
        if !cfg.enabled || cfg.endpoint.trim().is_empty() {
            return None;
        }
        let client = client(String::new()).ok()?;
        Some(Self {
            provider: Provider::Generic(Generic {
                endpoint: cfg.endpoint.clone(),
                token: cfg.token.clone(),
                field: if cfg.field.is_empty() {
                    "file".into()
                } else {
                    cfg.field.clone()
                },
                auth_header: cfg.auth_header.clone(),
                auth_prefix: cfg.auth_prefix.clone(),
                response_path: cfg.response_path.clone(),
                url_template: cfg.url_template.clone(),
            }),
            client,
        })
    }

    /// Builds a provider from a user's stored config.
    pub fn from_user(provider: &str, config: &Value) -> Result<Option<Self>, ApiError> {
        let client = client(get(config, "proxy"))
            .map_err(|e| ApiError::BadRequest(format!("image-host client setup failed: {e}")))?;
        let provider = match provider {
            "smms" => Provider::Smms(Smms {
                token: required(config, "token")?,
                domain: {
                    let d = get(config, "backupDomain").trim().to_string();
                    if d.is_empty() { "s.ee".into() } else { d }
                },
            }),
            "imgur" => Provider::Imgur(Imgur {
                client_id: required(config, "clientId")?,
            }),
            "github" => Provider::Github(Github {
                repo: required(config, "repo")?,
                branch: {
                    let b = get(config, "branch");
                    if b.trim().is_empty() {
                        "main".into()
                    } else {
                        b
                    }
                },
                token: required(config, "token")?,
                path: get(config, "path"),
                custom_url: get(config, "customUrl"),
            }),
            "qiniu" => Provider::Qiniu(Qiniu {
                access_key: required(config, "accessKey")?,
                secret_key: required(config, "secretKey")?,
                bucket: required(config, "bucket")?,
                url: required(config, "url")?,
                area: {
                    let a = get(config, "area");
                    if a.is_empty() { "z0".into() } else { a }
                },
                options: get(config, "options"),
                path: get(config, "path"),
            }),
            "aliyun" => Provider::Aliyun(Aliyun {
                access_key_id: required(config, "accessKeyId")?,
                access_key_secret: required(config, "accessKeySecret")?,
                bucket: required(config, "bucket")?,
                area: required(config, "area")?,
                path: get(config, "path"),
                custom_url: get(config, "customUrl"),
            }),
            "tcyun" => Provider::Tcyun(Tcyun {
                version: {
                    let v = get(config, "version");
                    if v.is_empty() { "v5".into() } else { v }
                },
                secret_id: required(config, "secretId")?,
                secret_key: required(config, "secretKey")?,
                bucket: required(config, "bucket")?,
                app_id: get(config, "appId"),
                area: required(config, "area")?,
                path: get(config, "path"),
                custom_url: get(config, "customUrl"),
                endpoint: get(config, "endpoint"),
                options: get(config, "options"),
            }),
            "upyun" => Provider::Upyun(Upyun {
                bucket: required(config, "bucket")?,
                operator: required(config, "operator")?,
                password: required(config, "password")?,
                url: required(config, "url")?,
                options: get(config, "options"),
                path: get(config, "path"),
            }),
            "generic" => Provider::Generic(Generic {
                endpoint: required_https(config, "endpoint")?,
                token: get(config, "token"),
                field: {
                    let f = get(config, "field");
                    if f.is_empty() { "file".into() } else { f }
                },
                auth_header: {
                    let h = get(config, "authHeader");
                    if h.is_empty() {
                        "Authorization".into()
                    } else {
                        h
                    }
                },
                auth_prefix: {
                    let p = get(config, "authPrefix");
                    if p.is_empty() { "Bearer ".into() } else { p }
                },
                response_path: get(config, "responsePath"),
                url_template: get(config, "urlTemplate"),
            }),
            other => {
                return Err(ApiError::BadRequest(format!(
                    "unsupported image host provider: {other}"
                )));
            }
        };
        Ok(Some(Self { provider, client }))
    }

    /// User override if present, otherwise the instance fallback. A user row
    /// with `enabled = false` disables the host for that user.
    pub async fn for_user(db: &PgPool, user_id: Uuid) -> Option<Self> {
        match load_row(db, user_id).await {
            Ok(Some(row)) => {
                if !row.enabled {
                    return None;
                }
                Self::from_user(&row.provider, &row.config).ok().flatten()
            }
            Ok(None) => Self::from_config(),
            Err(e) => {
                tracing::warn!(error = %e, "image-host user config lookup failed; using instance fallback");
                Self::from_config()
            }
        }
    }

    /// Uploads one file and returns its public URL.
    pub async fn upload(
        &self,
        bytes: &[u8],
        filename: &str,
        mime: &str,
    ) -> Result<String, ApiError> {
        match &self.provider {
            Provider::Generic(p) => self.upload_generic(p, bytes, filename, mime).await,
            Provider::Smms(p) => self.upload_smms(p, bytes, filename, mime).await,
            Provider::Imgur(p) => self.upload_imgur(p, bytes, filename).await,
            Provider::Github(p) => self.upload_github(p, bytes, filename, mime).await,
            Provider::Qiniu(p) => self.upload_qiniu(p, bytes, filename, mime).await,
            Provider::Aliyun(p) => self.upload_aliyun(p, bytes, filename, mime).await,
            Provider::Tcyun(p) => self.upload_tcyun(p, bytes, filename, mime).await,
            Provider::Upyun(p) => self.upload_upyun(p, bytes, filename, mime).await,
        }
    }

    /// Proxies an already-uploaded object.
    pub async fn fetch(
        &self,
        url: &str,
        range: Option<&str>,
    ) -> Result<reqwest::Response, ApiError> {
        let mut req = self.client.get(url);
        if let Some(r) = range {
            req = req.header(reqwest::header::RANGE, r);
        }
        if let Provider::Generic(p) = &self.provider
            && !p.token.is_empty()
        {
            req = req.header(&p.auth_header, format!("{}{}", p.auth_prefix, p.token));
        }
        req.send().await.map_err(|e| {
            tracing::warn!(error = %e, url = %url, "image-host fetch failed");
            ApiError::BadRequest(format!("image-host fetch failed: {e}"))
        })
    }

    async fn upload_generic(
        &self,
        p: &Generic,
        bytes: &[u8],
        filename: &str,
        mime: &str,
    ) -> Result<String, ApiError> {
        let part = reqwest::multipart::Part::bytes(bytes.to_vec())
            .file_name(filename.to_string())
            .mime_str(mime)
            .map_err(|e| ApiError::BadRequest(format!("invalid image-host mime: {e}")))?;
        let form = reqwest::multipart::Form::new().part(p.field.clone(), part);
        let mut req = self.client.post(&p.endpoint).multipart(form);
        if !p.token.is_empty() {
            req = req.header(&p.auth_header, format!("{}{}", p.auth_prefix, p.token));
        }
        let body = send(req).await?;
        let src = parse_src(&body, &p.response_path)
            .ok_or_else(|| ApiError::BadRequest("image-host response has no URL".into()))?;
        Ok(resolve_generic(p, &src))
    }

    async fn upload_smms(
        &self,
        p: &Smms,
        bytes: &[u8],
        filename: &str,
        mime: &str,
    ) -> Result<String, ApiError> {
        let path = if p.domain == "s.ee" {
            "/api/v1/file/upload"
        } else {
            "/api/v2/upload"
        };
        let part = reqwest::multipart::Part::bytes(bytes.to_vec())
            .file_name(filename.to_string())
            .mime_str(mime)
            .map_err(|e| ApiError::BadRequest(format!("invalid image-host mime: {e}")))?;
        let form = reqwest::multipart::Form::new().part("smfile", part);
        let req = self
            .client
            .post(format!("https://{}{}", p.domain, path))
            .header(reqwest::header::AUTHORIZATION, &p.token)
            .multipart(form);
        let body = send(req).await?;
        let json: Value = serde_json::from_str(&body).unwrap_or(Value::Null);
        let code = json.get("code").and_then(Value::as_i64);
        let success =
            code == Some(200) || json.get("message").and_then(Value::as_str) == Some("success");
        if !success {
            return Err(ApiError::BadRequest(format!(
                "S.EE upload rejected: {}",
                json.get("message")
                    .and_then(Value::as_str)
                    .unwrap_or("unknown error")
            )));
        }
        json.pointer("/data/url")
            .and_then(Value::as_str)
            .map(str::to_string)
            .ok_or_else(|| ApiError::BadRequest("S.EE response has no URL".into()))
    }

    async fn upload_imgur(
        &self,
        p: &Imgur,
        bytes: &[u8],
        filename: &str,
    ) -> Result<String, ApiError> {
        let form = reqwest::multipart::Form::new()
            .text(
                "image",
                base64::engine::general_purpose::STANDARD.encode(bytes),
            )
            .text("type", "base64")
            .text("name", filename.to_string());
        let req = self
            .client
            .post("https://api.imgur.com/3/image")
            .header(
                reqwest::header::AUTHORIZATION,
                format!("Client-ID {}", p.client_id),
            )
            .header(reqwest::header::USER_AGENT, "PicGo")
            .multipart(form);
        let body = send(req).await?;
        let json: Value = serde_json::from_str(&body)
            .map_err(|_| ApiError::BadRequest("Imgur returned invalid JSON".into()))?;
        if json.get("success").and_then(Value::as_bool) != Some(true) {
            return Err(ApiError::BadRequest("Imgur upload rejected".into()));
        }
        json.pointer("/data/link")
            .and_then(Value::as_str)
            .map(str::to_string)
            .ok_or_else(|| ApiError::BadRequest("Imgur response has no URL".into()))
    }

    async fn upload_github(
        &self,
        p: &Github,
        bytes: &[u8],
        filename: &str,
        _mime: &str,
    ) -> Result<String, ApiError> {
        let encoded_file = encode_path(&format!("{}{}", p.path, filename));
        let url = format!(
            "https://api.github.com/repos/{}/contents/{}",
            p.repo.trim_matches('/'),
            encoded_file
        );
        let payload = serde_json::json!({
            "message": "Upload by Pergame",
            "branch": p.branch,
            "content": base64::engine::general_purpose::STANDARD.encode(bytes),
            "path": format!("{}{}", p.path, filename),
        });
        let req = self
            .client
            .put(&url)
            .header(reqwest::header::AUTHORIZATION, format!("token {}", p.token))
            .header(reqwest::header::USER_AGENT, "PicGo")
            .header(reqwest::header::ACCEPT, "application/vnd.github+json")
            .json(&payload);
        let resp = req.send().await.map_err(github_error)?;
        let status = resp.status();
        if status.as_u16() == 422 {
            // PicGo treats 422 as "file already exists" and derives the URL.
            return Ok(github_public_url(p, filename));
        }
        let body = resp.text().await.unwrap_or_default();
        if !status.is_success() {
            return Err(ApiError::BadRequest(format!(
                "GitHub upload rejected: HTTP {status} {}",
                shorten(&body)
            )));
        }
        let json: Value = serde_json::from_str(&body).unwrap_or(Value::Null);
        if !p.custom_url.is_empty() {
            return Ok(github_public_url(p, filename));
        }
        json.pointer("/content/download_url")
            .and_then(Value::as_str)
            .map(str::to_string)
            .ok_or_else(|| ApiError::BadRequest("GitHub response has no URL".into()))
    }

    async fn upload_qiniu(
        &self,
        p: &Qiniu,
        bytes: &[u8],
        filename: &str,
        mime: &str,
    ) -> Result<String, ApiError> {
        let deadline = chrono::Utc::now().timestamp() + 3600;
        let flags = serde_json::json!({"scope": p.bucket, "deadline": deadline});
        let encoded_flags =
            url_safe_b64(&serde_json::to_vec(&flags).map_err(|e| internal(e.to_string()))?);
        let sign = hmac_sha1_b64(p.secret_key.as_bytes(), encoded_flags.as_bytes());
        let token = format!(
            "{}:{}:{}",
            p.access_key,
            url_safe_b64(sign.as_bytes()),
            encoded_flags
        );
        let key = url_safe_b64(format!("{}{}", p.path, filename).as_bytes());
        let area = if p.area == "z0" || p.area.is_empty() {
            "".to_string()
        } else {
            format!("-{}", p.area)
        };
        let url = format!("https://upload{area}.qiniup.com/putb64/-1/key/{key}");
        let req = self
            .client
            .post(url)
            .header(reqwest::header::AUTHORIZATION, format!("UpToken {token}"))
            .header(reqwest::header::CONTENT_TYPE, mime)
            .body(base64::engine::general_purpose::STANDARD.encode(bytes));
        let body = send(req).await?;
        let json: Value = serde_json::from_str(&body)
            .map_err(|_| ApiError::BadRequest("Qiniu returned invalid JSON".into()))?;
        let key = json
            .get("key")
            .and_then(Value::as_str)
            .ok_or_else(|| ApiError::BadRequest("Qiniu response has no key".into()))?;
        Ok(format!(
            "{}/{}{}",
            p.url.trim_end_matches('/'),
            key,
            p.options
        ))
    }

    async fn upload_aliyun(
        &self,
        p: &Aliyun,
        bytes: &[u8],
        filename: &str,
        mime: &str,
    ) -> Result<String, ApiError> {
        let date = http_date();
        let object = format!("{}{}", p.path, filename);
        let canonical = format!("/{}/{}", p.bucket, object);
        let sign_string = format!("PUT\n\n{mime}\n{date}\n{canonical}");
        let sig = hmac_sha1_b64(p.access_key_secret.as_bytes(), sign_string.as_bytes());
        let url = format!(
            "https://{}.{}.aliyuncs.com/{}",
            p.bucket,
            p.area,
            encode_path(&object)
        );
        let req = self
            .client
            .put(&url)
            .header(reqwest::header::DATE, &date)
            .header(reqwest::header::CONTENT_TYPE, mime)
            .header(
                reqwest::header::AUTHORIZATION,
                format!("OSS {}:{}", p.access_key_id, sig),
            )
            .body(bytes.to_vec());
        send(req).await?;
        let base = if p.custom_url.is_empty() {
            format!("https://{}.{}.aliyuncs.com", p.bucket, p.area)
        } else {
            p.custom_url.trim_end_matches('/').to_string()
        };
        Ok(format!("{}/{}", base, encode_path(&object)))
    }

    async fn upload_tcyun(
        &self,
        p: &Tcyun,
        bytes: &[u8],
        filename: &str,
        mime: &str,
    ) -> Result<String, ApiError> {
        let object = format!("{}{}", p.path, filename);
        let encoded = encode_path(&object);
        if p.version == "v4" {
            let random = rand::random::<u64>() % 10_000_000_000;
            let current = chrono::Utc::now().timestamp() - 1;
            let expired = current + 3600;
            let multi = format!(
                "a={}&b={}&k={}&e={expired}&t={current}&r={random}&f=",
                p.app_id, p.bucket, p.secret_id
            );
            let hex_key = hmac_sha1_bytes(p.secret_key.as_bytes(), multi.as_bytes());
            let mut temp = hex_key;
            temp.extend_from_slice(multi.as_bytes());
            let signature = base64::engine::general_purpose::STANDARD.encode(temp);
            let part = reqwest::multipart::Part::bytes(bytes.to_vec())
                .file_name(filename.to_string())
                .mime_str(mime)
                .map_err(|e| ApiError::BadRequest(format!("invalid mime: {e}")))?;
            let form = reqwest::multipart::Form::new()
                .text("op", "upload")
                .part("filecontent", part);
            let url = format!(
                "https://{}.file.myqcloud.com/files/v2/{}/{}/{}",
                p.area, p.app_id, p.bucket, encoded
            );
            let body = send(
                self.client
                    .post(url)
                    .header(reqwest::header::AUTHORIZATION, signature)
                    .header(reqwest::header::USER_AGENT, "PicGo")
                    .multipart(form),
            )
            .await?;
            let json: Value = serde_json::from_str(&body).unwrap_or(Value::Null);
            if json.get("message").and_then(Value::as_str) != Some("SUCCESS") {
                return Err(ApiError::BadRequest(
                    "Tencent COS v4 upload rejected".into(),
                ));
            }
            let base = if p.custom_url.is_empty() {
                return json
                    .pointer("/data/source_url")
                    .and_then(Value::as_str)
                    .map(str::to_string)
                    .ok_or_else(|| ApiError::BadRequest("COS response has no URL".into()));
            } else {
                p.custom_url.trim_end_matches('/').to_string()
            };
            return Ok(format!("{}/{}{}", base, object, p.options));
        }
        let endpoint = if p.endpoint.is_empty() {
            format!("cos.{}.myqcloud.com", p.area)
        } else {
            p.endpoint.clone()
        };
        let host = format!("{}.{}", p.bucket, endpoint);
        let now = chrono::Utc::now().timestamp();
        let sign_time = format!("{now};{}", now + 86400);
        let sign_key = hex_hmac_sha1(p.secret_key.as_bytes(), sign_time.as_bytes());
        let content_type = encode_component(mime);
        let http_string = format!(
            "put\n/{object}\n\ncontent-length={}&content-type={content_type}&host={host}\n",
            bytes.len()
        );
        let sha1_http = hex_sha1(http_string.as_bytes());
        let string_to_sign = format!("sha1\n{sign_time}\n{sha1_http}\n");
        let signature = hex_hmac_sha1(sign_key.as_bytes(), string_to_sign.as_bytes());
        let auth = format!(
            "q-sign-algorithm=sha1&q-ak={}&q-sign-time={sign_time}&q-key-time={sign_time}&q-header-list=content-length;content-type;host&q-url-param-list=&q-signature={signature}",
            p.secret_id
        );
        let url = format!("https://{host}/{encoded}");
        let req = self
            .client
            .put(url)
            .header(reqwest::header::AUTHORIZATION, auth)
            .header(reqwest::header::CONTENT_TYPE, mime)
            .header(reqwest::header::CONTENT_LENGTH, bytes.len())
            .header(reqwest::header::USER_AGENT, "PicGo")
            .body(bytes.to_vec());
        send(req).await?;
        let base = if p.custom_url.is_empty() {
            format!("https://{host}")
        } else {
            p.custom_url.trim_end_matches('/').to_string()
        };
        Ok(format!("{base}/{encoded}{}", p.options))
    }

    async fn upload_upyun(
        &self,
        p: &Upyun,
        bytes: &[u8],
        filename: &str,
        mime: &str,
    ) -> Result<String, ApiError> {
        let date = http_date();
        let object = format!("{}{}", p.path, filename);
        let uri = format!("/{}/{}", p.bucket, encode_path(&object));
        let value = format!("PUT&{uri}&{date}");
        let md5_password = hex::encode(Md5::digest(p.password.as_bytes()));
        let sig = hmac_sha1_b64(md5_password.as_bytes(), value.as_bytes());
        let url = format!(
            "https://v0.api.upyun.com/{}/{}",
            p.bucket,
            encode_path(&object)
        );
        let req = self
            .client
            .put(url)
            .header(reqwest::header::DATE, date)
            .header(reqwest::header::CONTENT_TYPE, mime)
            .header(
                reqwest::header::AUTHORIZATION,
                format!("UPYUN {}:{}", p.operator, sig),
            )
            .body(bytes.to_vec());
        send(req).await?;
        Ok(format!(
            "{}/{}{}",
            p.url.trim_end_matches('/'),
            encode_path(&object),
            p.options
        ))
    }
}

// ---------------------------------------------------------------- storage

pub async fn load_row(db: &PgPool, user_id: Uuid) -> Result<Option<UserRow>, sqlx::Error> {
    let row: Option<(String, bool, Value)> =
        sqlx::query_as("SELECT provider, enabled, config FROM user_imgbed WHERE user_id = $1")
            .bind(user_id)
            .fetch_optional(db)
            .await?;
    Ok(row.map(|(provider, enabled, config)| UserRow {
        provider,
        enabled,
        config,
    }))
}

pub async fn save_row(
    db: &PgPool,
    user_id: Uuid,
    provider: &str,
    enabled: bool,
    config: &Value,
) -> Result<(), sqlx::Error> {
    sqlx::query(
        "INSERT INTO user_imgbed (user_id, provider, enabled, config, updated_timestamp) \
         VALUES ($1,$2,$3,$4,$5) \
         ON CONFLICT (user_id) DO UPDATE SET provider=EXCLUDED.provider, enabled=EXCLUDED.enabled, \
         config=EXCLUDED.config, updated_timestamp=EXCLUDED.updated_timestamp",
    )
    .bind(user_id)
    .bind(provider)
    .bind(enabled)
    .bind(config)
    .bind(crate::auth::service::now_ms())
    .execute(db)
    .await?;
    Ok(())
}

pub async fn delete_row(db: &PgPool, user_id: Uuid) -> Result<(), sqlx::Error> {
    sqlx::query("DELETE FROM user_imgbed WHERE user_id = $1")
        .bind(user_id)
        .execute(db)
        .await?;
    Ok(())
}

/// Provider metadata for the settings form. Secrets are `password` fields.
pub fn providers() -> Vec<ProviderDef> {
    let input = |key: &str, label: &str, required: bool| FieldDef {
        key: key.into(),
        label: label.into(),
        kind: "text".into(),
        required,
        default: String::new(),
        choices: Vec::new(),
    };
    let secret = |key: &str, label: &str| FieldDef {
        key: key.into(),
        label: label.into(),
        kind: "password".into(),
        required: true,
        default: String::new(),
        choices: Vec::new(),
    };
    let select = |key: &str, label: &str, choices: &[&str], default: &str| FieldDef {
        key: key.into(),
        label: label.into(),
        kind: "select".into(),
        required: false,
        default: default.into(),
        choices: choices.iter().map(|s| s.to_string()).collect(),
    };
    vec![
        ProviderDef {
            id: "smms".into(),
            name: "SM.MS / S.EE".into(),
            fields: vec![
                secret("token", "API token"),
                input("backupDomain", "Backup domain (s.ee)", false),
            ],
        },
        ProviderDef {
            id: "imgur".into(),
            name: "Imgur".into(),
            fields: vec![
                secret("clientId", "Client ID"),
                input("proxy", "HTTP proxy (optional)", false),
            ],
        },
        ProviderDef {
            id: "github".into(),
            name: "GitHub".into(),
            fields: vec![
                input("repo", "Repository (owner/repo)", true),
                input("branch", "Branch", false),
                secret("token", "Personal access token"),
                input("path", "Storage path", false),
                input("customUrl", "Custom URL", false),
            ],
        },
        ProviderDef {
            id: "qiniu".into(),
            name: "Qiniu".into(),
            fields: vec![
                input("accessKey", "Access key", true),
                secret("secretKey", "Secret key"),
                input("bucket", "Bucket", true),
                input("url", "Custom domain", true),
                select("area", "Area", &["z0", "z1", "z2", "na0", "as0"], "z0"),
                input("options", "URL suffix", false),
                input("path", "Storage path", false),
            ],
        },
        ProviderDef {
            id: "aliyun".into(),
            name: "Aliyun OSS".into(),
            fields: vec![
                input("accessKeyId", "Access key ID", true),
                secret("accessKeySecret", "Access key secret"),
                input("bucket", "Bucket", true),
                input("area", "Area", true),
                input("path", "Storage path", false),
                input("customUrl", "Custom URL", false),
            ],
        },
        ProviderDef {
            id: "tcyun".into(),
            name: "Tencent COS".into(),
            fields: vec![
                select("version", "Version", &["v5", "v4"], "v5"),
                input("secretId", "Secret ID", true),
                secret("secretKey", "Secret key"),
                input("bucket", "Bucket", true),
                input("appId", "App ID (v4)", false),
                input("area", "Area", true),
                input("path", "Storage path", false),
                input("customUrl", "Custom URL", false),
                input("endpoint", "Endpoint (optional)", false),
                input("options", "URL suffix", false),
            ],
        },
        ProviderDef {
            id: "upyun".into(),
            name: "Upyun".into(),
            fields: vec![
                input("bucket", "Bucket", true),
                input("operator", "Operator", true),
                secret("password", "Password"),
                input("url", "Custom domain", true),
                input("options", "URL suffix", false),
                input("path", "Storage path", false),
            ],
        },
        ProviderDef {
            id: "generic".into(),
            name: "Generic HTTP (PicGo-compatible)".into(),
            fields: vec![
                input("endpoint", "Upload URL (HTTPS)", true),
                secret("token", "Token (optional)"),
                input("field", "File field (file)", false),
                input("authHeader", "Auth header", false),
                input("authPrefix", "Auth prefix", false),
                input("responsePath", "Response path", false),
                input("urlTemplate", "URL template", false),
                input("proxy", "HTTP proxy (optional)", false),
            ],
        },
    ]
}

/// Masks password fields and reports which ones already have a value.
pub fn mask_config(provider: &str, config: &Value) -> (Value, Vec<String>) {
    let mut out = config.clone();
    let mut configured = Vec::new();
    if let Some(def) = providers().into_iter().find(|p| p.id == provider) {
        for field in def.fields {
            if field.kind == "password" {
                let has = out
                    .get(&field.key)
                    .and_then(Value::as_str)
                    .is_some_and(|v| !v.is_empty());
                if has {
                    configured.push(field.key.clone());
                    if let Some(obj) = out.as_object_mut() {
                        obj.insert(field.key, Value::String(String::new()));
                    }
                }
            }
        }
    }
    (out, configured)
}

/// Merges a form submission with the existing row: blank password fields keep
/// the stored secret.
pub fn merge_secrets(provider: &str, incoming: &Value, existing: Option<&Value>) -> Value {
    let mut out = incoming.clone();
    if let (Some(existing), Some(obj)) = (existing, out.as_object_mut())
        && let Some(def) = providers().into_iter().find(|p| p.id == provider)
    {
        for field in def.fields {
            if field.kind == "password"
                && obj
                    .get(&field.key)
                    .and_then(Value::as_str)
                    .is_none_or(str::is_empty)
                && let Some(old) = existing.get(&field.key)
            {
                obj.insert(field.key, old.clone());
            }
        }
    }
    out
}

/// 1×1 transparent PNG used by the "test" action.
pub const TEST_PNG: &[u8] = &[
    0x89, 0x50, 0x4e, 0x47, 0x0d, 0x0a, 0x1a, 0x0a, 0x00, 0x00, 0x00, 0x0d, 0x49, 0x48, 0x44, 0x52,
    0x00, 0x00, 0x00, 0x01, 0x00, 0x00, 0x00, 0x01, 0x08, 0x06, 0x00, 0x00, 0x00, 0x1f, 0x15, 0xc4,
    0x89, 0x00, 0x00, 0x00, 0x0a, 0x49, 0x44, 0x41, 0x54, 0x78, 0x9c, 0x63, 0x00, 0x01, 0x00, 0x00,
    0x05, 0x00, 0x01, 0x0d, 0x0a, 0x2d, 0xb4, 0x00, 0x00, 0x00, 0x00, 0x49, 0x45, 0x4e, 0x44, 0xae,
    0x42, 0x60, 0x82,
];

// ---------------------------------------------------------------- helpers

fn client(proxy: String) -> Result<reqwest::Client, reqwest::Error> {
    let mut builder = reqwest::Client::builder().timeout(std::time::Duration::from_secs(120));
    if !proxy.trim().is_empty()
        && let Ok(p) = reqwest::Proxy::all(proxy.trim())
    {
        builder = builder.proxy(p);
    }
    builder.build()
}

fn get(config: &Value, key: &str) -> String {
    config
        .get(key)
        .and_then(Value::as_str)
        .unwrap_or("")
        .trim()
        .to_string()
}

fn required(config: &Value, key: &str) -> Result<String, ApiError> {
    let value = get(config, key);
    if value.is_empty() {
        Err(ApiError::BadRequest(format!(
            "image host: {key} is required"
        )))
    } else {
        Ok(value)
    }
}

fn required_https(config: &Value, key: &str) -> Result<String, ApiError> {
    let value = required(config, key)?;
    let url = url::Url::parse(&value)
        .map_err(|_| ApiError::BadRequest(format!("image host: invalid {key}")))?;
    if url.scheme() != "https" && crate::auth::cookies::secure_cookies() {
        return Err(ApiError::BadRequest(
            "image host: endpoint must use HTTPS".into(),
        ));
    }
    Ok(value)
}

async fn send(req: reqwest::RequestBuilder) -> Result<String, ApiError> {
    let resp = req.send().await.map_err(|e| {
        tracing::warn!(error = %e, "image-host upload request failed");
        ApiError::BadRequest(format!("image-host upload failed: {e}"))
    })?;
    let status = resp.status();
    let body = resp.text().await.unwrap_or_default();
    if !status.is_success() {
        tracing::warn!(%status, body = %shorten(&body), "image-host upload rejected");
        return Err(ApiError::BadRequest(format!(
            "image-host upload rejected: HTTP {status} {}",
            shorten(&body)
        )));
    }
    Ok(body)
}

fn github_error(e: reqwest::Error) -> ApiError {
    ApiError::BadRequest(format!("GitHub upload failed: {e}"))
}

fn github_public_url(p: &Github, filename: &str) -> String {
    let object = encode_path(&format!("{}{}", p.path, filename));
    if !p.custom_url.is_empty() {
        format!("{}/{}", p.custom_url.trim_end_matches('/'), object)
    } else {
        format!(
            "https://raw.githubusercontent.com/{}/{}/{}",
            p.repo.trim_matches('/'),
            p.branch,
            object
        )
    }
}

fn resolve_generic(p: &Generic, src: &str) -> String {
    let src = src.trim();
    if src.starts_with("http://") || src.starts_with("https://") {
        return src.to_string();
    }
    if !p.url_template.is_empty() {
        return p
            .url_template
            .replace("{src}", src)
            .replace("{endpoint}", p.endpoint.trim_end_matches('/'));
    }
    if let Some(rest) = src.strip_prefix('/')
        && let Ok(base) = url::Url::parse(&p.endpoint)
        && let Some(host) = base.host_str()
    {
        let port = base.port().map(|x| format!(":{x}")).unwrap_or_default();
        return format!("{}://{}{}/{}", base.scheme(), host, port, rest);
    }
    format!(
        "{}/{}",
        p.endpoint.trim_end_matches('/'),
        src.trim_start_matches('/')
    )
}

fn parse_src(body: &str, path: &str) -> Option<String> {
    let text = body.trim();
    if let Ok(v) = serde_json::from_str::<Value>(text) {
        let candidates: &[&str] = if path.is_empty() {
            &["src", "url", "0.src", "0.url", "data.url", "data.links.url"]
        } else {
            &[path]
        };
        for p in candidates {
            if let Some(v) = json_path(&v, p)
                && let Some(s) = v.as_str()
                && !s.is_empty()
            {
                return Some(s.to_string());
            }
        }
        return None;
    }
    if text.starts_with("http://") || text.starts_with("https://") || text.starts_with('/') {
        return Some(text.to_string());
    }
    None
}

fn json_path<'a>(value: &'a Value, path: &str) -> Option<&'a Value> {
    let mut cur = value;
    for part in path.split('.') {
        cur = if let Ok(idx) = part.parse::<usize>() {
            cur.get(idx)?
        } else {
            cur.get(part)?
        };
    }
    Some(cur)
}

const PATH_SEGMENT: &AsciiSet = &NON_ALPHANUMERIC
    .remove(b'.')
    .remove(b'-')
    .remove(b'_')
    .remove(b'~')
    .remove(b'!')
    .remove(b'\'')
    .remove(b'(')
    .remove(b')')
    .remove(b'*');

fn encode_path(path: &str) -> String {
    path.replace('\\', "/")
        .split('/')
        .map(|s| utf8_percent_encode(s, PATH_SEGMENT).to_string())
        .collect::<Vec<_>>()
        .join("/")
}

fn encode_component(value: &str) -> String {
    utf8_percent_encode(value, PATH_SEGMENT).to_string()
}

fn url_safe_b64(bytes: &[u8]) -> String {
    base64::engine::general_purpose::STANDARD
        .encode(bytes)
        .replace('+', "-")
        .replace('/', "_")
}

fn hmac_sha1_bytes(key: &[u8], data: &[u8]) -> Vec<u8> {
    let mut mac = HmacSha1::new_from_slice(key).expect("HMAC accepts any key length");
    mac.update(data);
    mac.finalize().into_bytes().to_vec()
}

fn hmac_sha1_b64(key: &[u8], data: &[u8]) -> String {
    base64::engine::general_purpose::STANDARD.encode(hmac_sha1_bytes(key, data))
}

fn hex_hmac_sha1(key: &[u8], data: &[u8]) -> String {
    hex::encode(hmac_sha1_bytes(key, data))
}

fn hex_sha1(data: &[u8]) -> String {
    hex::encode(Sha1::digest(data))
}

fn http_date() -> String {
    chrono::Utc::now()
        .format("%a, %d %b %Y %H:%M:%S GMT")
        .to_string()
}

fn shorten(s: &str) -> String {
    s.chars().take(180).collect()
}

fn internal(msg: String) -> ApiError {
    ApiError::Internal(Box::new(std::io::Error::other(msg)))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_array_and_object_paths() {
        assert_eq!(
            parse_src(r#"[{"src":"/file/a.png"}]"#, "0.src").as_deref(),
            Some("/file/a.png")
        );
        assert_eq!(
            parse_src(
                r#"{"data":{"links":{"url":"https://x/y.png"}}}"#,
                "data.links.url"
            )
            .as_deref(),
            Some("https://x/y.png")
        );
        assert_eq!(
            parse_src(r#"{"src":"/file/a.png"}"#, "").as_deref(),
            Some("/file/a.png")
        );
        assert_eq!(parse_src("not json", ""), None);
    }

    #[test]
    fn resolves_generic_src_to_public_url() {
        let mk = |template: &str| Generic {
            endpoint: "https://img.example.com/upload".into(),
            token: "t".into(),
            field: "file".into(),
            auth_header: "Authorization".into(),
            auth_prefix: "Bearer ".into(),
            response_path: String::new(),
            url_template: template.into(),
        };
        assert_eq!(
            resolve_generic(&mk("{endpoint}{src}"), "/file/a.png"),
            "https://img.example.com/upload/file/a.png"
        );
        assert_eq!(
            resolve_generic(&mk(""), "/file/a.png"),
            "https://img.example.com/file/a.png"
        );
        assert_eq!(
            resolve_generic(&mk(""), "https://cdn.example/a.png"),
            "https://cdn.example/a.png"
        );
    }

    #[test]
    fn masks_and_keeps_secrets() {
        let incoming = serde_json::json!({"secretKey": "", "bucket": "b"});
        let existing = serde_json::json!({"secretKey": "old"});
        assert_eq!(
            merge_secrets("qiniu", &incoming, Some(&existing))["secretKey"],
            "old"
        );
        let (masked, configured) = mask_config("qiniu", &existing);
        assert_eq!(masked["secretKey"], "");
        assert_eq!(configured, vec!["secretKey"]);
    }

    #[test]
    fn encodes_path_segments() {
        assert_eq!(encode_path("a b/c.png"), "a%20b/c.png");
    }
}
