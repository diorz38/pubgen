//! OpenAI-compatible `/v1/images/generations` client for `9router`
//! (e.g. `https://llm.simentor.id/v1/images/generations`).
//!
//! Keeps the same bytes-in / cover-bucket-PNG-out contract as
//! [`crate::cloudflare::CloudflareClient`]. Without the `cloudflare` feature,
//! the type exists and every call returns [`ImageGenError::Unavailable`].

use std::sync::atomic::AtomicBool;
#[cfg(feature = "cloudflare")]
use std::sync::atomic::Ordering;

use super::{GenRequest, ImageGenError};
#[cfg(feature = "cloudflare")]
use std::io::Read as _;

/// Default image model routed through Simentor's `9router` proxy.
pub const DEFAULT_ROUTER_IMAGE_MODEL: &str = "@cf/black-forest-labs/flux-1-schnell";

#[cfg(feature = "cloudflare")]
const TIMEOUT: std::time::Duration = std::time::Duration::from_secs(120);
#[cfg(feature = "cloudflare")]
const MAX_IMAGE_BYTES: usize = 32 * 1024 * 1024;

/// OpenAI-compatible Images API client (`9router`).
#[cfg_attr(not(feature = "cloudflare"), allow(dead_code))]
pub struct OpenAiImageClient {
    base_url: String,
    api_key: String,
    model: String,
    #[cfg(feature = "cloudflare")]
    agent: ureq::Agent,
}

impl OpenAiImageClient {
    pub fn new(base_url: &str, api_key: &str) -> Self {
        Self::with_model(base_url, api_key, DEFAULT_ROUTER_IMAGE_MODEL)
    }

    pub fn with_model(base_url: &str, api_key: &str, model: &str) -> Self {
        let model = model.trim();
        Self {
            base_url: base_url.trim().trim_end_matches('/').to_string(),
            api_key: api_key.trim().to_string(),
            model: if model.is_empty() { DEFAULT_ROUTER_IMAGE_MODEL.to_string() } else { model.to_string() },
            #[cfg(feature = "cloudflare")]
            agent: ureq::AgentBuilder::new().timeout(TIMEOUT).build(),
        }
    }

    /// Generate one image; returns PNG bytes in the requested aspect bucket.
    pub fn generate(&self, req: &GenRequest, cancel: &AtomicBool) -> Result<Vec<u8>, ImageGenError> {
        #[cfg(feature = "cloudflare")]
        {
            if cancel.load(Ordering::Relaxed) {
                return Err(ImageGenError::Cancelled);
            }
            let url = generations_url(&self.base_url);
            let body = request_body(&self.model, req);
            let res = self
                .agent
                .post(&url)
                .set("Authorization", &format!("Bearer {}", self.api_key))
                .set("Content-Type", "application/json")
                .send_string(&body);
            let (status, mut reader) = match res {
                Ok(r) => (r.status(), r.into_reader()),
                Err(ureq::Error::Status(code, r)) => {
                    let retry = r.header("Retry-After").and_then(|v| v.trim().parse::<u64>().ok());
                    let raw = r.into_string().unwrap_or_default();
                    match code {
                        429 => return Err(ImageGenError::Quota(retry.map(|s| s.clamp(1, 3600)))),
                        401 | 403 => return Err(ImageGenError::Auth),
                        _ => return Err(ImageGenError::BadResponse(format!("HTTP {code}: {}", crate::cloudflare::truncate(&raw, 300)))),
                    }
                }
                Err(e) => return Err(ImageGenError::Network(format!("request failed: {e}"))),
            };
            if !(200..300).contains(&status) {
                return Err(ImageGenError::BadResponse(format!("HTTP {status}")));
            }
            let mut raw = Vec::new();
            reader.by_ref().take((MAX_IMAGE_BYTES + 1) as u64).read_to_end(&mut raw)?;
            if raw.len() > MAX_IMAGE_BYTES {
                return Err(ImageGenError::BadResponse(format!("response exceeds the {MAX_IMAGE_BYTES}-byte cap")));
            }
            if raw.is_empty() {
                return Err(ImageGenError::BadResponse("provider returned an empty response".into()));
            }
            let img_bytes = self.decode_reply(&raw)?;
            crate::cloudflare::to_cover_png(&img_bytes, req)
        }
        #[cfg(not(feature = "cloudflare"))]
        {
            let _ = (req, cancel);
            Err(ImageGenError::Unavailable)
        }
    }

    #[cfg(feature = "cloudflare")]
    fn decode_reply(&self, raw: &[u8]) -> Result<Vec<u8>, ImageGenError> {
        let v: serde_json::Value = match serde_json::Deserializer::from_slice(raw).into_iter::<serde_json::Value>().next() {
            Some(Ok(v)) => v,
            Some(Err(e)) => return Err(ImageGenError::BadResponse(format!("reply is not JSON: {e}"))),
            None => return Err(ImageGenError::BadResponse("provider returned an empty JSON reply".into())),
        };
        if let Some(b64) = v.pointer("/data/0/b64_json").and_then(|s| s.as_str()) {
            use base64::Engine as _;
            let bytes = base64::engine::general_purpose::STANDARD
                .decode(b64)
                .map_err(|e| ImageGenError::BadResponse(format!("data[0].b64_json is not base64: {e}")))?;
            if bytes.is_empty() {
                return Err(ImageGenError::BadResponse("provider returned an empty image".into()));
            }
            return Ok(bytes);
        }
        if let Some(url) = v.pointer("/data/0/url").and_then(|s| s.as_str()).filter(|s| s.starts_with("https://")) {
            let resp = self.agent.get(url).call().map_err(|e| ImageGenError::Network(format!("image download failed: {e}")))?;
            let mut bytes = Vec::new();
            resp.into_reader().take((MAX_IMAGE_BYTES + 1) as u64).read_to_end(&mut bytes)?;
            if bytes.len() > MAX_IMAGE_BYTES {
                return Err(ImageGenError::BadResponse(format!("downloaded image exceeds the {MAX_IMAGE_BYTES}-byte cap")));
            }
            if bytes.is_empty() {
                return Err(ImageGenError::BadResponse("downloaded image was empty".into()));
            }
            return Ok(bytes);
        }
        Err(ImageGenError::BadResponse("reply has no data[0].b64_json or data[0].url".into()))
    }
}

#[cfg(feature = "cloudflare")]
fn generations_url(base_url: &str) -> String {
    let trimmed = base_url.trim_end_matches('/');
    if trimmed.ends_with("/v1") { format!("{trimmed}/images/generations") } else { format!("{trimmed}/v1/images/generations") }
}

#[cfg(feature = "cloudflare")]
fn request_body(model: &str, req: &GenRequest) -> String {
    serde_json::json!({
        "model": model,
        "prompt": req.prompt,
        "n": 1,
        "size": "auto",
        "quality": "auto",
        "background": "auto",
        "image_detail": "high",
        "output_format": "png",
        "watermark": true,
        "prompt_extend": true,
    })
    .to_string()
}

#[cfg(all(test, feature = "cloudflare"))]
mod tests {
    use super::*;
    use std::io::{Read, Write};

    #[test]
    fn generations_url_avoids_double_v1() {
        assert_eq!(generations_url("https://llm.simentor.id"), "https://llm.simentor.id/v1/images/generations");
        assert_eq!(generations_url("https://llm.simentor.id/"), "https://llm.simentor.id/v1/images/generations");
        assert_eq!(generations_url("https://llm.simentor.id/v1"), "https://llm.simentor.id/v1/images/generations");
    }

    #[test]
    fn request_body_matches_9router_handoff() {
        let req = GenRequest::new("A cute cat wearing a hat", "", crate::Aspect::Iso, 18);
        let v: serde_json::Value = serde_json::from_str(&request_body(DEFAULT_ROUTER_IMAGE_MODEL, &req)).unwrap();
        assert_eq!(v["model"], "@cf/black-forest-labs/flux-1-schnell");
        assert_eq!(v["prompt"], "A cute cat wearing a hat");
        assert_eq!(v["n"], 1);
        assert_eq!(v["output_format"], "png");
    }

    #[test]
    fn generate_decodes_b64_json_and_crops_to_bucket() {
        let mut png = Vec::new();
        image::DynamicImage::new_rgb8(64, 64).write_to(&mut std::io::Cursor::new(&mut png), image::ImageFormat::Png).unwrap();
        use base64::Engine as _;
        let b64 = base64::engine::general_purpose::STANDARD.encode(&png);
        let body = serde_json::json!({ "data": [{ "b64_json": b64 }] }).to_string();

        let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let addr = listener.local_addr().unwrap();
        std::thread::spawn(move || {
            let (mut stream, _) = listener.accept().unwrap();
            let mut buf = [0u8; 4096];
            let _ = stream.read(&mut buf);
            let resp = format!("HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nContent-Length: {}\r\n\r\n{}", body.len(), body);
            stream.write_all(resp.as_bytes()).unwrap();
        });

        let client = OpenAiImageClient::new(&format!("http://{addr}"), "sk-test");
        let req = GenRequest::new("test", "", crate::Aspect::Iso, 8);
        let out = client.generate(&req, &AtomicBool::new(false)).unwrap();
        let decoded = image::load_from_memory(&out).unwrap();
        assert_eq!((decoded.width(), decoded.height()), crate::Aspect::Iso.dimensions());
    }
}
