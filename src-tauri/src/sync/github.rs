//! GitHub is the only permitted destination. Redirects are off for authenticated calls.
use super::*;
use base64::{prelude::BASE64_STANDARD, Engine};
use reqwest::blocking::{Client, RequestBuilder};
use std::io::Read;
use std::time::Duration;

const API: &str = "https://api.github.com";
const MAX_RESPONSE: usize = 12 * 1024 * 1024;
const MANIFEST: &str = "inote.v1.json";

pub(super) fn client() -> Result<Client> {
    Ok(Client::builder()
        .user_agent(concat!("iNote/", env!("CARGO_PKG_VERSION")))
        .redirect(reqwest::redirect::Policy::none())
        .timeout(Duration::from_secs(40))
        .build()?)
}

pub(super) fn request(req: RequestBuilder) -> Result<Vec<u8>> {
    #[cfg(test)]
    if let Some(response) = super::tests::intercept(&req) {
        return response;
    }

    let response = req.send().map_err(|_| anyhow!("network"))?;
    match response.status().as_u16() {
        200..=299 => (),
        401 => bail!("signIn"),
        429 => bail!("rate"),
        403 if response.headers().contains_key("retry-after")
            || response
                .headers()
                .get("x-ratelimit-remaining")
                .is_some_and(|v| v == "0") =>
        {
            bail!("rate")
        }
        403 => bail!("access"),
        404 => bail!("notFound"),
        409 | 422 => bail!("changed"),
        _ => bail!("network"),
    }
    let mut buffer = Vec::new();
    response
        .take((MAX_RESPONSE + 1) as u64)
        .read_to_end(&mut buffer)
        .map_err(|_| anyhow!("network"))?;
    ensure!(buffer.len() <= MAX_RESPONSE, "size");
    Ok(buffer)
}

pub(super) fn send(req: RequestBuilder) -> Result<Value> {
    Ok(serde_json::from_slice(&request(req)?)?)
}

pub(super) fn field<'a>(value: &'a Value, k: &str) -> Result<&'a str> {
    value[k]
        .as_str()
        .filter(|s| !s.is_empty())
        .ok_or_else(|| anyhow!("network"))
}

fn oid(value: &str) -> Result<&str> {
    ensure!(
        matches!(value.len(), 40 | 64) && value.bytes().all(|c| c.is_ascii_hexdigit()),
        "invalidSnapshot"
    );
    Ok(value)
}

pub(super) struct Api<'a> {
    pub client: &'a Client,
    pub token: &'a str,
    pub login: &'a str,
    pub owner: u64,
}

pub(super) struct Head {
    pub id: u64,
    node: String,
    branch: String,
    pub commit: String,
    tree: String,
    pub vault: Option<Vault>,
}

impl Api<'_> {
    fn get(&self, url: &str) -> Result<Value> {
        send(self.client.get(url).bearer_auth(self.token))
    }

    fn post(&self, path: &str, body: Value) -> Result<Value> {
        send(
            self.client
                .post(format!("{API}/{path}"))
                .bearer_auth(self.token)
                .json(&body),
        )
    }

    fn repo(&self) -> String {
        format!("repos/{}/inote-data", self.login)
    }

    fn repository(&self) -> Result<Value> {
        let repo = self.get(&format!("{API}/{}", self.repo()))?;
        ensure!(
            repo["private"] == true
                && repo["owner"]["id"] == self.owner
                && repo["name"] == "inote-data"
                && repo["fork"] == false,
            "unsafeRepo"
        );
        Ok(repo)
    }

    // A user token can be authorized before the app is installed. A 404 alone
    // cannot tell an inaccessible private repository from a missing one.
    pub fn installed(&self, slug: &str) -> Result<bool> {
        let mut page = 1;
        loop {
            let response = self.get(&format!(
                "{API}/user/installations?per_page=100&page={page}"
            ))?;
            let installations = response["installations"]
                .as_array()
                .ok_or_else(|| anyhow!("network"))?;
            if let Some(app) = installations
                .iter()
                .find(|app| app["account"]["id"] == self.owner)
            {
                ensure!(app["app_slug"] == slug, "configuration");
                ensure!(
                    app["suspended_at"].is_null() && app["permissions"]["contents"] == "write",
                    "access"
                );
                return Ok(true);
            }
            if installations.len() < 100
                || page * 100 >= response["total_count"].as_u64().unwrap_or_default()
            {
                return Ok(false);
            }
            page += 1;
        }
    }

    pub fn create(&self) -> Result<u64> {
        let repo = self.post(
            "user/repos",
            json!({"name":"inote-data","private":true,"auto_init":true,
            "description":"Encrypted iNote profile snapshots"}),
        )?;
        ensure!(
            repo["private"] == true && repo["owner"]["id"] == self.owner,
            "unsafeRepo"
        );
        repo["id"].as_u64().ok_or_else(|| anyhow!("network"))
    }

    fn branch(&self, branch: &str) -> Result<Value> {
        let mut url = reqwest::Url::parse(&format!("{API}/{}/branches", self.repo()))?;
        url.path_segments_mut()
            .map_err(|_| anyhow!("network"))?
            .push(branch);
        self.get(url.as_str())
    }

    pub fn head(&self, known: Option<u64>) -> Result<Head> {
        let repo = self.repository()?;
        let id = repo["id"].as_u64().ok_or_else(|| anyhow!("network"))?;
        ensure!(known.is_none_or(|old| old == id), "unsafeRepo");
        let branch = field(&repo, "default_branch")?;
        let info = self.branch(branch)?;
        let commit = oid(field(&info["commit"], "sha")?)?;
        let tree = oid(field(&info["commit"]["commit"]["tree"], "sha")?)?;
        let list = self.get(&format!("{API}/{}/git/trees/{tree}", self.repo()))?;
        ensure!(list["truncated"] == false, "unsafeRepo");
        let entries = list["tree"].as_array().ok_or_else(|| anyhow!("network"))?;
        let vault = if let Some(file) = entries.iter().find(|f| f["path"] == MANIFEST) {
            ensure!(file["type"] == "blob", "unsafeRepo");
            Some(Vault::parse(&self.blob(field(file, "sha")?)?)?)
        } else {
            ensure!(
                repo["description"] == "Encrypted iNote profile snapshots"
                    && entries.len() == 1
                    && entries[0]["path"] == "README.md",
                "unsafeRepo"
            );
            None
        };
        Ok(Head {
            id,
            node: field(&repo, "node_id")?.into(),
            branch: branch.into(),
            commit: commit.into(),
            tree: tree.into(),
            vault,
        })
    }

    pub fn blob(&self, sha: &str) -> Result<Vec<u8>> {
        let url = format!("{API}/{}/git/blobs/{}", self.repo(), oid(sha)?);
        request(
            self.client
                .get(url)
                .bearer_auth(self.token)
                .header("Accept", "application/vnd.github.raw+json"),
        )
    }

    pub fn upload(&self, data: Vec<u8>) -> Result<String> {
        ensure!(data.len() < MAX_RESPONSE, "size");
        let result = self.post(
            &format!("{}/git/blobs", self.repo()),
            json!({"content":BASE64_STANDARD.encode(data),"encoding":"base64"}),
        )?;
        Ok(oid(field(&result, "sha")?)?.to_owned())
    }

    fn tree(&self, body: Value) -> Result<String> {
        let response = self.post(&format!("{}/git/trees", self.repo()), body)?;
        Ok(oid(field(&response, "sha")?)?.into())
    }

    pub fn ensure_current(&self, head: &Head) -> Result<()> {
        let repo = self.repository()?;
        ensure!(
            repo["id"] == head.id
                && repo["default_branch"] == head.branch
                && self.branch(&head.branch)?["commit"]["sha"] == head.commit,
            "changed"
        );
        Ok(())
    }

    pub fn publish(&self, head: &Head, vault: &Vault, index: &Index) -> Result<()> {
        let manifest = serde_json::to_string(vault)?;
        ensure!(manifest.len() < MAX_RESPONSE, "size");
        let mut root =
            vec![json!({"path":MANIFEST,"type":"blob","mode":"100644","content":manifest})];
        if !index.is_empty() {
            let mut chunks = Vec::new();
            for entry in index.values() {
                for part in &entry.parts {
                    let sha = oid(&part.sha)?;
                    chunks.push(json!({"path":sha,"mode":"100644","type":"blob","sha":sha}));
                }
            }
            // Replace the managed subtree. Old chunks remain reachable via Git history.
            let parts = self.tree(json!({"tree":chunks}))?;
            root.push(json!({"path":"inote.parts","type":"tree","mode":"040000","sha":parts}));
        }
        let tree = self.tree(json!({"base_tree":head.tree,"tree":root}))?;
        let commit = self.post(
            &format!("{}/git/commits", self.repo()),
            json!({
                "message":"Update encrypted iNote snapshot","tree":tree,"parents":[head.commit]
            }),
        )?;
        let next = oid(field(&commit, "sha")?)?;
        self.ensure_current(head)?;
        let mutation = json!({
            "query":"mutation Publish($input: UpdateRefsInput!) { updateRefs(input: $input) { clientMutationId } }",
            "variables":{"input":{"repositoryId":head.node,"refUpdates":[{
                "name":format!("refs/heads/{}",head.branch),"beforeOid":head.commit,"afterOid":next,"force":false
            }]}}
        });
        let result = self.post("graphql", mutation);
        if result
            .as_ref()
            .is_ok_and(|r| r["data"]["updateRefs"].is_object() && r.get("errors").is_none())
        {
            return Ok(());
        }
        // A timeout may happen after a successful update. Never retry a write blindly.
        let current = self.branch(&head.branch)?;
        if current["commit"]["sha"] == next {
            return Ok(());
        }
        ensure!(current["commit"]["sha"] == head.commit, "changed");
        result?;
        bail!("access")
    }
}
