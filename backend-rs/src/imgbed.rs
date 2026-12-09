//! Image-host adapters. Instance config ([Imgbed]/IMGBED_*) is the fallback;
//! a user row in `user_imgbed` overrides it. Provider set mirrors PicGo's
//! built-in uploaders (SM.MS/S.EE, Imgur, GitHub, Qiniu, Aliyun OSS, Tencent
//! COS, Upyun) and adds CloudFlare-ImgBed plus the original generic multipart
//! adapter.

use aes_gcm::aead::{Aead, KeyInit, Payload};
use aes_gcm::{Aes256Gcm, Nonce};
use base64::Engine as _;
use hkdf::Hkdf;
use hmac::{Hmac, Mac};
use md5::Md5;
use percent_encoding::{AsciiSet, NON_ALPHANUMERIC, utf8_percent_encode};
use serde::Serialize;
use serde_json::Value;
use sha1::{Digest as _, Sha1};
use sha2::Sha256;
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
    CfBed(CfBed),
}

#[derive(Debug, Clone)]
struct Generic {
    endpoint: String,
    public_url: String,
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
    public_url: String,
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
    public_url: String,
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
    public_url: String,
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
struct CfBed {
    upload_url: String,
    public_url: String,
    auth_code: String,
    channel: String,
    folder: String,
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
    /// Legacy plaintext row: decrypt succeeded without AEAD, UI must nudge
    /// the user to re-save.
    pub needs_resave: bool,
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
                public_url: cfg.public_url.clone(),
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
                public_url: optional_url(config, "publicUrl")?,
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
                public_url: optional_url(config, "publicUrl")?,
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
                public_url: optional_url(config, "publicUrl")?,
                endpoint: get(config, "endpoint"),
                options: get(config, "options"),
            }),
            "cfimgbed" => Provider::CfBed(CfBed {
                upload_url: required_url(config, "uploadUrl")?
                    .trim_end_matches('/')
                    .to_string(),
                public_url: optional_url(config, "publicUrl")?
                    .trim_end_matches('/')
                    .to_string(),
                auth_code: get(config, "authCode"),
                channel: {
                    let c = get(config, "uploadChannel");
                    if c.is_empty() { "telegram".into() } else { c }
                },
                folder: get(config, "uploadFolder"),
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
                endpoint: required_url(config, "endpoint")?,
                public_url: optional_url(config, "publicUrl")?,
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
    /// with `enabled = false` disables the host for that user. Decryption or
    /// validation failures surface instead of silently falling back, so a key
    /// rotation never sends one user's bytes to someone else's host.
    pub async fn for_user(db: &PgPool, user_id: Uuid) -> Result<Option<Self>, ApiError> {
        match load_row(db, user_id).await {
            Ok(Some(row)) => {
                if !row.enabled {
                    return Ok(None);
                }
                Self::from_user(&row.provider, &row.config)
            }
            Ok(None) => Ok(Self::from_config()),
            Err(ApiError::BadRequest(_)) => Err(ApiError::BadRequest(DECRYPT_ERROR_MESSAGE.into())),
            Err(e) => {
                tracing::warn!(error = %e, "image-host user config lookup failed; using instance fallback");
                Ok(Self::from_config())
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
            Provider::CfBed(p) => self.upload_cfbed(p, bytes, filename, mime).await,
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
        if !p.public_url.is_empty() {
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
        let base = if p.public_url.is_empty() {
            format!("https://{}.{}.aliyuncs.com", p.bucket, p.area)
        } else {
            p.public_url.trim_end_matches('/').to_string()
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
            let base = if p.public_url.is_empty() {
                return json
                    .pointer("/data/source_url")
                    .and_then(Value::as_str)
                    .map(str::to_string)
                    .ok_or_else(|| ApiError::BadRequest("COS response has no URL".into()));
            } else {
                p.public_url.trim_end_matches('/').to_string()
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
        let base = if p.public_url.is_empty() {
            format!("https://{host}")
        } else {
            p.public_url.trim_end_matches('/').to_string()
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

    async fn upload_cfbed(
        &self,
        p: &CfBed,
        bytes: &[u8],
        filename: &str,
        mime: &str,
    ) -> Result<String, ApiError> {
        let mut url = url::Url::parse(&format!("{}/upload", p.upload_url))
            .map_err(|_| ApiError::BadRequest("image host: invalid uploadUrl".into()))?;
        {
            let mut query = url.query_pairs_mut();
            if !p.auth_code.is_empty() {
                query.append_pair("authCode", &p.auth_code);
            }
            if !p.channel.is_empty() {
                query.append_pair("uploadChannel", &p.channel);
            }
            if !p.folder.is_empty() {
                query.append_pair("uploadFolder", &p.folder);
            }
            query
                .append_pair("returnFormat", "full")
                .append_pair("responseFormat", "object");
        }
        let part = reqwest::multipart::Part::bytes(bytes.to_vec())
            .file_name(filename.to_string())
            .mime_str(mime)
            .map_err(|e| ApiError::BadRequest(format!("invalid image-host mime: {e}")))?;
        let body = send(
            self.client
                .post(url)
                .multipart(reqwest::multipart::Form::new().part("file", part)),
        )
        .await?;
        let json: Value = serde_json::from_str(&body).unwrap_or(Value::Null);
        for pointer in ["/publicUrl", "/src", "/0/publicUrl", "/0/src"].into_iter() {
            if let Some(hit) = json.pointer(pointer).and_then(Value::as_str)
                && !hit.is_empty()
            {
                return Ok(join_base(&cfbed_base(p), hit));
            }
        }
        Err(ApiError::BadRequest(
            "CloudFlare-ImgBed response has no URL".into(),
        ))
    }
}

//  Key storage: IMGBED_SECRET_KEY if set, else JWT_SECRET. Rotating the key
//  invalidates existing rows by design (decrypt fails -> needs_resave).
//  `config` is kept as `{}` for new rows; the ciphertext columns hold secrets.
/// Ciphertext bundle: (ciphertext, salt, nonce).
type CipherBundle = (Vec<u8>, Vec<u8>, Vec<u8>);
/// Decrypted-column read of `user_imgbed`.
type ImgbedRow = (
    String,
    bool,
    bool,
    Option<Value>,
    Option<Vec<u8>>,
    Option<Vec<u8>>,
    Option<Vec<u8>>,
);

// ---------------------------------------------------------------- storage

/// Current envelope format. The AEAD key comes from HKDF(master, per-row salt)
/// with AAD = user_id, so copying a row to another account cannot decrypt.
pub const IMGBED_KEY_VERSION: i32 = 1;

/// User-visible message for unreadable rows; never leaks key material.
pub const DECRYPT_ERROR_MESSAGE: &str =
    "image-host config is unreadable with the current server key; please re-save it";

pub fn master_key() -> Result<[u8; 32], ApiError> {
    let raw = std::env::var("IMGBED_SECRET_KEY")
        .ok()
        .filter(|v| !v.trim().is_empty())
        .or_else(|| {
            std::env::var("JWT_SECRET")
                .ok()
                .filter(|v| !v.trim().is_empty())
        })
        .ok_or_else(|| {
            ApiError::Internal(Box::new(std::io::Error::other(
                "IMGBED_SECRET_KEY (or JWT_SECRET) is not set",
            )))
        })?;
    let digest = sha2::Sha256::digest(raw.as_bytes());
    let mut key = [0u8; 32];
    key.copy_from_slice(&digest);
    Ok(key)
}

pub fn derive_key(master: &[u8; 32], salt: &[u8]) -> [u8; 32] {
    let hk = Hkdf::<Sha256>::new(Some(salt), master);
    let mut key = [0u8; 32];
    hk.expand(b"pergame-user-imgbed-v1", &mut key)
        .expect("HKDF output fits");
    key
}

fn aad(user_id: Uuid) -> Vec<u8> {
    let mut aad = b"user_imgbed:".to_vec();
    aad.extend_from_slice(user_id.as_bytes());
    aad
}

pub fn encrypt_config(
    master: &[u8; 32],
    user_id: Uuid,
    config: &Value,
) -> Result<CipherBundle, ApiError> {
    let salt: [u8; 16] = rand::random();
    let nonce_bytes: [u8; 12] = rand::random();
    let key = derive_key(master, &salt);
    let cipher = Aes256Gcm::new_from_slice(&key)
        .map_err(|e| ApiError::Internal(Box::new(std::io::Error::other(e.to_string()))))?;
    let plain = serde_json::to_vec(config)
        .map_err(|e| ApiError::Internal(Box::new(std::io::Error::other(e.to_string()))))?;
    let cipher_text = cipher
        .encrypt(
            &Nonce::from(nonce_bytes),
            Payload {
                msg: &plain,
                aad: &aad(user_id),
            },
        )
        .map_err(|_| {
            ApiError::Internal(Box::new(std::io::Error::other(
                "image-host config encrypt failed",
            )))
        })?;
    Ok((cipher_text, salt.to_vec(), nonce_bytes.to_vec()))
}

pub fn decrypt_config(
    master: &[u8; 32],
    user_id: Uuid,
    cipher_text: &[u8],
    salt: &[u8],
    nonce: &[u8],
) -> Result<Value, ApiError> {
    if nonce.len() != 12 {
        return Err(ApiError::BadRequest(DECRYPT_ERROR_MESSAGE.into()));
    }
    let key = derive_key(master, salt);
    let cipher = Aes256Gcm::new_from_slice(&key)
        .map_err(|e| ApiError::Internal(Box::new(std::io::Error::other(e.to_string()))))?;
    let nonce_arr: [u8; 12] = nonce
        .try_into()
        .map_err(|_| ApiError::BadRequest(DECRYPT_ERROR_MESSAGE.into()))?;
    let plain = cipher
        .decrypt(
            &Nonce::from(nonce_arr),
            Payload {
                msg: cipher_text,
                aad: &aad(user_id),
            },
        )
        .map_err(|_| ApiError::BadRequest(DECRYPT_ERROR_MESSAGE.into()))?;
    serde_json::from_slice(&plain).map_err(|_| ApiError::BadRequest(DECRYPT_ERROR_MESSAGE.into()))
}

pub async fn load_row(db: &PgPool, user_id: Uuid) -> Result<Option<UserRow>, ApiError> {
    let row: Option<ImgbedRow> = sqlx::query_as(
        "SELECT provider, enabled, config_cipher IS NOT NULL, config, config_cipher, salt, nonce \
             FROM user_imgbed WHERE user_id = $1",
    )
    .bind(user_id)
    .fetch_optional(db)
    .await
    .map_err(ApiError::from)?;
    let Some((provider, enabled, has_cipher, legacy, cipher, salt, nonce)) = row else {
        return Ok(None);
    };
    if !has_cipher {
        return Ok(Some(UserRow {
            provider,
            enabled,
            config: legacy.unwrap_or(Value::Null),
            needs_resave: true,
        }));
    }
    let (Some(cipher), Some(salt), Some(nonce)) = (cipher, salt, nonce) else {
        return Err(ApiError::BadRequest(DECRYPT_ERROR_MESSAGE.into()));
    };
    let master = master_key()?;
    let config = decrypt_config(&master, user_id, &cipher, &salt, &nonce)?;
    Ok(Some(UserRow {
        provider,
        enabled,
        config,
        needs_resave: false,
    }))
}

/// Tolerant read for the settings page: unreadable ciphertext returns an
/// empty config shell with `needs_resave` instead of an error.
pub async fn load_row_for_view(db: &PgPool, user_id: Uuid) -> Result<Option<UserRow>, ApiError> {
    match load_row(db, user_id).await {
        Ok(row) => Ok(row),
        Err(ApiError::BadRequest(_)) => {
            let meta: Option<(String, bool)> =
                sqlx::query_as("SELECT provider, enabled FROM user_imgbed WHERE user_id = $1")
                    .bind(user_id)
                    .fetch_optional(db)
                    .await
                    .map_err(ApiError::from)?;
            Ok(meta.map(|(provider, enabled)| UserRow {
                provider,
                enabled,
                config: Value::Null,
                needs_resave: true,
            }))
        }
        Err(e) => Err(e),
    }
}

pub async fn save_row(
    db: &PgPool,
    user_id: Uuid,
    provider: &str,
    enabled: bool,
    config: &Value,
) -> Result<(), ApiError> {
    let master = master_key()?;
    let (cipher, salt, nonce) = encrypt_config(&master, user_id, config)?;
    sqlx::query(
        "INSERT INTO user_imgbed \
         (user_id, provider, enabled, config, config_cipher, salt, nonce, key_version, updated_timestamp, tested_timestamp) \
         VALUES ($1,$2,$3,'{}',$4,$5,$6,$7,$8,NULL) \
         ON CONFLICT (user_id) DO UPDATE SET provider=EXCLUDED.provider, enabled=EXCLUDED.enabled, \
         config='{}', config_cipher=EXCLUDED.config_cipher, salt=EXCLUDED.salt, nonce=EXCLUDED.nonce, \
         key_version=EXCLUDED.key_version, updated_timestamp=EXCLUDED.updated_timestamp, tested_timestamp=NULL",
    )
    .bind(user_id)
    .bind(provider)
    .bind(enabled)
    .bind(cipher)
    .bind(salt)
    .bind(nonce)
    .bind(IMGBED_KEY_VERSION)
    .bind(crate::auth::service::now_ms())
    .execute(db)
    .await
    .map_err(ApiError::from)?;
    Ok(())
}

pub async fn delete_row(db: &PgPool, user_id: Uuid) -> Result<(), sqlx::Error> {
    sqlx::query("DELETE FROM user_imgbed WHERE user_id = $1")
        .bind(user_id)
        .execute(db)
        .await?;
    Ok(())
}

/// Marks the row tested (a 1×1 upload just succeeded through this config).
/// Returns false when there is no row to stamp (test-before-save).
pub async fn mark_tested(db: &PgPool, user_id: Uuid, provider: &str) -> Result<bool, sqlx::Error> {
    let done = sqlx::query(
        "UPDATE user_imgbed SET tested_timestamp = $2 \
         WHERE user_id = $1 AND provider = $3",
    )
    .bind(user_id)
    .bind(crate::auth::service::now_ms())
    .bind(provider)
    .execute(db)
    .await?;
    Ok(done.rows_affected() > 0)
}

/// Transfer gate: the row exists, is enabled, and passed a test since save.
pub async fn tested(db: &PgPool, user_id: Uuid) -> Result<bool, sqlx::Error> {
    let hit: Option<(bool,)> = sqlx::query_as(
        "SELECT enabled FROM user_imgbed \
         WHERE user_id = $1 AND enabled AND tested_timestamp IS NOT NULL",
    )
    .bind(user_id)
    .fetch_optional(db)
    .await?;
    Ok(hit.is_some())
}

/// Rejects transfers until the user passes a test upload on the saved config.
pub async fn require_tested(db: &PgPool, user_id: Uuid) -> Result<(), ApiError> {
    let ok = tested(db, user_id).await.map_err(ApiError::from)?;
    if ok {
        Ok(())
    } else {
        Err(ApiError::BadRequest(
            "image host: run a successful Test before transferring".into(),
        ))
    }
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
                input("publicUrl", "Public URL (optional)", false),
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
                input("publicUrl", "Public URL (optional)", false),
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
                input("publicUrl", "Public URL (optional)", false),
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
            id: "cfimgbed".into(),
            name: "CloudFlare-ImgBed".into(),
            fields: vec![
                input("uploadUrl", "Upload URL", true),
                input("publicUrl", "Public URL (defaults to upload URL)", false),
                secret("authCode", "Upload auth code"),
                input("uploadChannel", "Upload channel (telegram)", false),
                input("uploadFolder", "Upload folder", false),
            ],
        },
        ProviderDef {
            id: "generic".into(),
            name: "Generic HTTP (PicGo-compatible)".into(),
            fields: vec![
                input("endpoint", "Upload URL", true),
                input("publicUrl", "Public URL (optional)", false),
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

/// Required URL field: must parse and be http(s). Self-hosted hosts behind a
/// LAN or reverse proxy legitimately run plain HTTP, so no HTTPS forcing.
fn required_url(config: &Value, key: &str) -> Result<String, ApiError> {
    let value = required(config, key)?;
    check_url(&value, key)?;
    Ok(value)
}

/// Optional URL field: empty = unset, otherwise must parse as http(s).
fn optional_url(config: &Value, key: &str) -> Result<String, ApiError> {
    let value = get(config, key);
    if !value.is_empty() {
        check_url(&value, key)?;
    }
    Ok(value)
}

fn check_url(value: &str, key: &str) -> Result<(), ApiError> {
    let url = url::Url::parse(value)
        .map_err(|_| ApiError::BadRequest(format!("image host: invalid {key}")))?;
    if url.scheme() != "http" && url.scheme() != "https" {
        return Err(ApiError::BadRequest(format!("image host: invalid {key}")));
    }
    if url.host_str().is_none_or(str::is_empty) {
        return Err(ApiError::BadRequest(format!("image host: invalid {key}")));
    }
    Ok(())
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
    if !p.public_url.is_empty() {
        format!("{}/{}", p.public_url.trim_end_matches('/'), object)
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
    // Public URL overrides the endpoint; empty = derive from the endpoint.
    if !p.public_url.is_empty() {
        return join_base(&p.public_url, src);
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

/// CfBed public base: `publicUrl` when set, otherwise the upload URL.
fn cfbed_base(p: &CfBed) -> String {
    if p.public_url.is_empty() {
        p.upload_url.clone()
    } else {
        p.public_url.clone()
    }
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
    let mut mac = <HmacSha1 as Mac>::new_from_slice(key).expect("HMAC accepts any key length");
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

fn join_base(base: &str, hit: &str) -> String {
    let hit = hit.trim();
    if hit.starts_with("http://") || hit.starts_with("https://") {
        return hit.to_string();
    }
    format!(
        "{}/{}",
        base.trim_end_matches('/'),
        hit.trim_start_matches('/')
    )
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
        let mk = |template: &str, public_url: &str| Generic {
            endpoint: "https://img.example.com/upload".into(),
            public_url: public_url.into(),
            token: "t".into(),
            field: "file".into(),
            auth_header: "Authorization".into(),
            auth_prefix: "Bearer ".into(),
            response_path: String::new(),
            url_template: template.into(),
        };
        assert_eq!(
            resolve_generic(&mk("{endpoint}{src}", ""), "/file/a.png"),
            "https://img.example.com/upload/file/a.png"
        );
        assert_eq!(
            resolve_generic(&mk("", ""), "/file/a.png"),
            "https://img.example.com/file/a.png"
        );
        assert_eq!(
            resolve_generic(&mk("", ""), "https://cdn.example/a.png"),
            "https://cdn.example/a.png"
        );
        assert_eq!(
            resolve_generic(&mk("", "https://cdn.example"), "/file/a.png"),
            "https://cdn.example/file/a.png"
        );
    }

    #[test]
    fn cfbed_public_base_falls_back_to_upload_url() {
        let mk = |upload_url: &str, public_url: &str| CfBed {
            upload_url: upload_url.into(),
            public_url: public_url.into(),
            auth_code: String::new(),
            channel: "telegram".into(),
            folder: String::new(),
        };
        assert_eq!(cfbed_base(&mk("https://up.example", "")), "https://up.example");
        assert_eq!(
            cfbed_base(&mk("https://up.example", "https://cdn.example")),
            "https://cdn.example"
        );
    }

    #[test]
    fn url_checks_accept_http_and_reject_garbage() {
        let cfg = serde_json::json!({"uploadUrl": "http://lan.local:8080"});
        assert_eq!(required_url(&cfg, "uploadUrl").unwrap(), "http://lan.local:8080");
        assert!(optional_url(&serde_json::json!({}), "publicUrl").is_ok());
        assert!(required_url(&serde_json::json!({"uploadUrl": "ftp://x/y"}), "uploadUrl").is_err());
        assert!(required_url(&serde_json::json!({"uploadUrl": "not a url"}), "uploadUrl").is_err());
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

    #[test]
    fn join_base_handles_relative_hits() {
        assert_eq!(
            join_base("https://img.example.com/", "/file/a.png"),
            "https://img.example.com/file/a.png"
        );
        assert_eq!(
            join_base("https://img.example.com", "https://cdn.example/a.png"),
            "https://cdn.example/a.png"
        );
    }

    #[test]
    fn config_envelope_binds_user() {
        let master = [7u8; 32];
        let alice = Uuid::now_v7();
        let bob = Uuid::now_v7();
        let config = serde_json::json!({"token": "secret"});
        let (ct, salt, nonce) = encrypt_config(&master, alice, &config).expect("encrypt");
        assert_eq!(
            decrypt_config(&master, alice, &ct, &salt, &nonce).expect("decrypt"),
            config
        );
        assert!(decrypt_config(&master, bob, &ct, &salt, &nonce).is_err());
        assert!(decrypt_config(&[8u8; 32], alice, &ct, &salt, &nonce).is_err());
    }

    #[test]
    fn derive_key_uses_salt() {
        let master = [7u8; 32];
        assert_ne!(
            derive_key(&master, b"salt-a"),
            derive_key(&master, b"salt-b")
        );
    }
}
