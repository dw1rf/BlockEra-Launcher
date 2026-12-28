use reqwest::header::HeaderName;
use serde::{Deserialize, Serialize};
use uuid::Uuid;

use crate::routes::ApiError;

const X_MASTER_KEY: HeaderName = HeaderName::from_static("x-master-key");

#[derive(Debug, Default, Serialize, Deserialize)]
pub struct Empty {}

#[derive(Debug, Serialize, Deserialize)]
pub struct Specs {
    pub memory_mb: u32,
    pub cpu: u32,
    pub swap_mb: u32,
    pub storage_mb: u32,
}

#[derive(Debug, Serialize, Deserialize)]
pub struct CreateServerRequest {
    pub user_id: String,
    pub name: String,
    pub specs: Specs,
    // Must be included because archon doesn't accept null values, only
    // an empty struct, as a source.
    pub source: Empty,
    pub region: String,
    pub tags: Vec<String>,
}

#[derive(Clone)]
pub struct ArchonClient {
    client: reqwest::Client,
    base_url: url::Url,
    pyro_api_key: String,
}

impl ArchonClient {
    /// Builds an Archon client from environment variables. Returns `None` if the
    /// required environment variables are not set.
    pub fn from_env() -> Result<Self, ApiError> {
        let client = reqwest::Client::builder()
            .redirect(reqwest::redirect::Policy::none())
            .build()?;
        let configured_url = dotenvy::var("ARCHON_URL")?;
        let base_url = if configured_url == "none" {
            // Local development runs without a configured Archon service.
            url::Url::parse("https://archon.invalid/").expect("static URL")
        } else {
            super::validate::service_base_url(&configured_url).map_err(ApiError::Internal)?
        };

        Ok(Self {
            client,
            base_url,
            pyro_api_key: dotenvy::var("PYRO_API_KEY")?,
        })
    }

    pub async fn create_server(
        &self,
        request: &CreateServerRequest,
    ) -> Result<Uuid, reqwest::Error> {
        #[derive(Deserialize)]
        struct CreateServerResponse {
            uuid: Uuid,
        }

        let response = self
            .client
            .post(self.base_url.join("modrinth/v0/servers/create").expect("static path"))
            .header(X_MASTER_KEY, &self.pyro_api_key)
            .json(request)
            .send()
            .await?
            .error_for_status()?;

        Ok(response.json::<CreateServerResponse>().await?.uuid)
    }

    fn node_url(&self, route: &str, value: &str) -> Result<url::Url, ApiError> {
        if value.is_empty()
            || matches!(value, "." | "..")
            || !value.bytes().all(|c| c.is_ascii_alphanumeric() || matches!(c, b'.' | b'-' | b'_'))
        {
            return Err(ApiError::InvalidInput("Invalid node or region".into()));
        }
        let mut url = self.base_url.clone();
        url.path_segments_mut()
            .map_err(|_| ApiError::InvalidInput("Invalid Archon URL".into()))?
            .pop_if_empty()
            .extend(["_internal", "nodes", route, value]);
        Ok(url)
    }

    pub async fn get_servers_by_hostname(
        &self,
        hostname: &str,
    ) -> Result<Vec<Uuid>, ApiError> {
        #[derive(Deserialize)]
        struct NodeByHostnameResponse {
            servers: Vec<NodeServerEntry>,
        }
        #[derive(Deserialize)]
        struct NodeServerEntry {
            id: Uuid,
            #[allow(dead_code)]
            available: Option<bool>,
        }

        let res = self
            .client
            .get(self.node_url("by-hostname", hostname)?)
            .header(X_MASTER_KEY, &self.pyro_api_key)
            .send()
            .await?
            .error_for_status()?;

        let parsed: NodeByHostnameResponse = res.json().await?;
        Ok(parsed.servers.into_iter().map(|s| s.id).collect())
    }

    pub async fn get_active_servers_by_region(
        &self,
        region: &str,
    ) -> Result<Vec<Uuid>, ApiError> {
        #[derive(Deserialize)]
        struct RegionResponse {
            active_servers: Vec<Uuid>,
        }

        let res = self
            .client
            .get(self.node_url("regions", region)?)
            .header(X_MASTER_KEY, &self.pyro_api_key)
            .send()
            .await?
            .error_for_status()?;

        let parsed: RegionResponse = res.json().await?;
        Ok(parsed.active_servers)
    }
}
