//! On-demand local inventories and a separate, single-image Docker action.
//! No credentials, labels, commands or build descriptions are returned.
use anyhow::{bail, ensure, Context, Result};
use chrono::Utc;
use serde::{de::DeserializeOwned, Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::{
    collections::{BTreeMap, BTreeSet, HashMap, HashSet},
    env,
    fs::{File, OpenOptions},
    io::{self, Read, Write},
    os::unix::{
        fs::{FileTypeExt, MetadataExt, OpenOptionsExt},
        net::UnixStream,
    },
    path::{Path, PathBuf},
    process::{Command, Stdio},
    sync::Mutex,
    time::{Duration, Instant},
};

fn home() -> Result<PathBuf> {
    let home = PathBuf::from(env::var_os("HOME").context("Missing HOME")?);
    let uid = unsafe { libc::geteuid() };
    ensure!(
        uid != 0 && home.is_absolute() && home.parent().is_some() && home.metadata()?.uid() == uid,
        "Use a regular user's home directory"
    );
    Ok(home.canonicalize()?)
}

fn read_meta<T: DeserializeOwned>(path: &Path, limit: u64) -> Result<T> {
    let f = OpenOptions::new()
        .read(true)
        .custom_flags(libc::O_NOFOLLOW_ANY | libc::O_NONBLOCK)
        .open(path)?;
    let meta = f.metadata()?;
    ensure!(
        meta.is_file()
            && meta.nlink() == 1
            && meta.uid() == unsafe { libc::geteuid() }
            && meta.len() <= limit,
        "Unexpected metadata file"
    );
    let mut data = Vec::new();
    f.take(limit + 1).read_to_end(&mut data)?;
    ensure!(data.len() as u64 <= limit, "Metadata too large");
    // Errors from serde can include values from the file, including secrets.
    serde_json::from_slice(&data).map_err(|_| anyhow::anyhow!("Invalid metadata"))
}

#[derive(Serialize)]
pub struct DockerReport {
    pub at: i64,
    pub context: String,
    pub api: String,
    pub engine: String,
    pub layers_bytes: Option<u64>,
    pub images: Vec<Image>,
    pub unmatched: Vec<Container>,
    pub running: u64,
    pub other: u64,
    pub unreferenced: u64,
    pub unique_estimate: u64,
    pub cache: Vec<Cache>,
    pub cache_bytes: u64,
    pub cache_estimate: u64,
}

#[derive(Serialize)]
pub struct Image {
    id: String,
    tags: Vec<String>,
    bytes: u64,
    shared: Option<u64>,
    references: Vec<Container>,
    reported: Option<u64>,
    unreferenced: bool,
    candidate: bool,
    #[serde(skip)]
    created: Option<i64>,
}

#[derive(Serialize)]
pub struct Container {
    id: String,
    name: String,
    state: String,
}

#[derive(Serialize, Deserialize)]
pub struct Cache {
    #[serde(alias = "ID")]
    id: String,
    #[serde(alias = "Type")]
    kind: String,
    #[serde(alias = "Size")]
    bytes: u64,
    #[serde(alias = "InUse")]
    in_use: bool,
    #[serde(alias = "Shared")]
    shared: bool,
    #[serde(alias = "LastUsedAt")]
    last_used: Option<String>,
    #[serde(alias = "UsageCount")]
    uses: u64,
}

#[derive(Deserialize)]
#[serde(rename_all = "PascalCase")]
struct Usage {
    layers_size: Option<i64>,
    images: Option<Vec<ImageInfo>>,
    containers: Option<Vec<ContainerInfo>>,
    build_cache: Option<Vec<Cache>>,
}

#[derive(Deserialize)]
#[serde(rename_all = "PascalCase")]
struct ImageInfo {
    id: String,
    #[serde(default, deserialize_with = "docker_list")]
    repo_tags: Option<Vec<String>>,
    #[serde(default, deserialize_with = "docker_list")]
    repo_digests: Option<Vec<String>>,
    #[serde(rename = "Labels", default, deserialize_with = "no_labels")]
    unlabelled: bool,
    parent_id: Option<String>,
    created: Option<i64>,
    descriptor: Option<Descriptor>,
    size: u64,
    shared_size: Option<i64>,
    containers: Option<i64>,
}

// Moby can encode an empty list/map as JSON null. A missing field remains
// unknown and blocks deletion. Never retain image label values.
fn docker_list<'de, D: serde::Deserializer<'de>, T: Deserialize<'de>>(
    d: D,
) -> Result<Option<Vec<T>>, D::Error> {
    Ok(Some(Option::<Vec<T>>::deserialize(d)?.unwrap_or_default()))
}

fn no_labels<'de, D: serde::Deserializer<'de>>(d: D) -> Result<bool, D::Error> {
    Ok(
        Option::<HashMap<String, serde::de::IgnoredAny>>::deserialize(d)?
            .is_none_or(|map| map.is_empty()),
    )
}

#[derive(Deserialize)]
struct Descriptor {
    #[serde(rename = "mediaType")]
    media_type: Option<String>,
}

impl ImageInfo {
    fn standalone(&self) -> bool {
        valid_image(&self.id)
            && self.size > 0
            && self.created.is_some_and(old_enough)
            && self.parent_id.as_deref() == Some("")
            && self.unlabelled
            && self.repo_tags.as_ref().is_some_and(Vec::is_empty)
            && self.repo_digests.as_ref().is_some_and(Vec::is_empty)
            && self.descriptor.as_ref().is_none_or(|d| {
                matches!(
                    d.media_type.as_deref(),
                    Some(
                        "application/vnd.oci.image.manifest.v1+json"
                            | "application/vnd.docker.distribution.manifest.v2+json"
                    )
                )
            })
    }
}

#[derive(Deserialize)]
#[serde(rename_all = "PascalCase")]
struct ContainerInfo {
    id: String,
    names: Option<Vec<String>>,
    state: String,
    #[serde(rename = "ImageID")]
    image_id: String,
}

#[derive(Deserialize, Default)]
struct DockerConfig {
    #[serde(rename = "currentContext")]
    current: Option<String>,
}

#[derive(Deserialize)]
#[serde(rename_all = "PascalCase")]
struct DockerMetadata {
    name: String,
    endpoints: Endpoints,
}

#[derive(Deserialize)]
struct Endpoints {
    docker: Endpoint,
}

#[derive(Deserialize)]
struct Endpoint {
    #[serde(rename = "Host")]
    host: String,
}

const UNSUPPORTED: &str =
    "请选择受支持的本机 Docker 上下文 · Select a supported local Docker context";
const OFFLINE: &str = "请确认本机 Docker 正在运行 · Check that your local Docker engine is running";

fn setting(key: &str) -> Result<Option<String>> {
    env::var_os(key)
        .filter(|s| !s.is_empty())
        .map(|s| s.into_string().map_err(|_| anyhow::anyhow!(UNSUPPORTED)))
        .transpose()
}

fn docker_socket(home: &Path) -> Result<(String, PathBuf)> {
    let docker = home.join(".docker");
    if let Some(path) = setting("DOCKER_CONFIG")? {
        ensure!(Path::new(&path) == docker, UNSUPPORTED);
    }
    ensure!(
        setting("DOCKER_TLS_VERIFY")?.is_none() && setting("DOCKER_TLS")?.is_none(),
        UNSUPPORTED
    );
    let explicit = setting("DOCKER_CONTEXT")?;
    let host = setting("DOCKER_HOST")?;
    ensure!(explicit.is_none() || host.is_none(), UNSUPPORTED);
    let context = if let Some(ctx) = explicit {
        ctx
    } else if host.is_some() {
        "default".into()
    } else {
        let path = docker.join("config.json");
        let cfg: DockerConfig = match path.symlink_metadata() {
            Ok(_) => read_meta(&path, 1024 * 1024).context(UNSUPPORTED)?,
            Err(e) if e.kind() == io::ErrorKind::NotFound => Default::default(),
            Err(_) => bail!(UNSUPPORTED),
        };
        cfg.current
            .filter(|s| !s.is_empty())
            .unwrap_or_else(|| "default".into())
    };
    let desktop = home.join(".docker/run/docker.sock");
    let orb = home.join(".orbstack/run/docker.sock");
    let colima = home.join(".colima/default/docker.sock");
    let system = Path::new("/private/var/run/docker.sock");
    let expected = match context.as_str() {
        "orbstack" => Some(&orb),
        "desktop-linux" => Some(&desktop),
        "colima" => Some(&colima),
        "default" => None,
        _ => bail!(UNSUPPORTED),
    };
    let address = if expected.is_some() {
        let key = format!("{:x}", Sha256::digest(context.as_bytes()));
        let metadata: DockerMetadata = read_meta(
            &docker.join("contexts/meta").join(key).join("meta.json"),
            65536,
        )
        .context(UNSUPPORTED)?;
        ensure!(metadata.name == context, UNSUPPORTED);
        metadata.endpoints.docker.host
    } else {
        host.unwrap_or_else(|| "unix:///var/run/docker.sock".into())
    };
    let raw = Path::new(address.strip_prefix("unix://").context(UNSUPPORTED)?);
    let known = |p: &Path| p == orb || p == desktop || p == colima || p == system;
    ensure!(
        known(raw) || raw == Path::new("/var/run/docker.sock"),
        UNSUPPORTED
    );
    let actual = raw.canonicalize().context(OFFLINE)?;
    ensure!(
        known(&actual) && expected.is_none_or(|specific| &actual == specific),
        UNSUPPORTED
    );
    let meta = actual.symlink_metadata()?;
    ensure!(
        meta.file_type().is_socket()
            && (meta.uid() == unsafe { libc::geteuid() } || (actual == system && meta.uid() == 0)),
        UNSUPPORTED
    );
    Ok((context, actual))
}

// Absolute system client, no config/proxy variables, no redirect handling,
// a verified Unix socket and fixed GET requests only. No Docker CLI plugins.
fn get<T: DeserializeOwned>(socket: &Path, path: &str) -> Result<T> {
    const MAX: u64 = 32 * 1024 * 1024;
    let mut child = Command::new("/usr/bin/curl")
        .env_clear()
        .args([
            "-q",
            "--silent",
            "--fail",
            "--noproxy",
            "*",
            "--proto",
            "=http",
            "--connect-timeout",
            "3",
            "--max-time",
            "35",
            "--max-filesize",
            "33554432",
            "--unix-socket",
        ])
        .arg(socket)
        .arg(format!("http://localhost{path}"))
        .stdin(Stdio::null())
        .stderr(Stdio::null())
        .stdout(Stdio::piped())
        .spawn()?;
    let mut buf = Vec::new();
    let read = child
        .stdout
        .take()
        .context(OFFLINE)?
        .take(MAX + 1)
        .read_to_end(&mut buf);
    let status = child.wait()?;
    read?;
    ensure!(
        buf.len() as u64 <= MAX && status.code() != Some(63),
        "Docker report exceeds 32 MiB"
    );
    ensure!(
        status.success(),
        "本机 Docker 请求失败或超时 · Local Docker request failed or timed out"
    );
    serde_json::from_slice(&buf).map_err(|_| {
        anyhow::anyhow!("无法识别本机 Docker 的响应 · Unsupported Docker Engine response")
    })
}

#[derive(Deserialize)]
#[serde(rename_all = "PascalCase")]
struct Version {
    api_version: String,
    #[serde(rename = "MinAPIVersion")]
    min_api_version: String,
}

fn minor(v: &str) -> Result<u32> {
    Ok(v.strip_prefix("1.").context(UNSUPPORTED)?.parse()?)
}

const PROTECTED: &str = "镜像受保护或缺少可靠证据 · Image protected or insufficient evidence";
const STALE: &str =
    "Docker 已变更或预览已过期，请刷新 · Docker changed or preview expired. Refresh first";

fn valid_image(id: &str) -> bool {
    id.strip_prefix("sha256:").is_some_and(|s| {
        s.len() == 64
            && s.bytes()
                .all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b))
    })
}

fn old_enough(at: i64) -> bool {
    at > 0 && at <= Utc::now().timestamp() - 30 * 86400
}

#[derive(Deserialize)]
struct Daemon {
    #[serde(rename = "ID")]
    id: String,
    #[serde(rename = "Swarm")]
    swarm: Swarm,
}

#[derive(Deserialize)]
struct Swarm {
    #[serde(rename = "LocalNodeState")]
    state: String,
}

// Tie a report to the daemon, its actual local socket and the selected
// context. Include config metadata so a switch away and back invalidates it.
fn engine_stamp(context: &str, socket: &Path, api: &str) -> Result<String> {
    let root = home()?;
    let (selected, current) = docker_socket(&root)?;
    ensure!(selected == context && current == socket, STALE);
    let info: Daemon = get(socket, &format!("/v{api}/info"))?;
    ensure!(
        !info.id.trim().is_empty() && info.swarm.state == "inactive",
        PROTECTED
    );
    let mut hash = Sha256::new();
    hash.update(format!("{context}\0{api}\0{}\0", info.id));
    let config = root.join(".docker/config.json");
    let key = format!("{:x}", Sha256::digest(context.as_bytes()));
    let metadata = root
        .join(".docker/contexts/meta")
        .join(key)
        .join("meta.json");
    for path in [socket, &config, &metadata] {
        hash.update(path.as_os_str().as_encoded_bytes());
        let meta = match path.symlink_metadata() {
            Ok(m) => m,
            Err(e) if e.kind() == io::ErrorKind::NotFound && path != socket => continue,
            Err(_) => bail!(UNSUPPORTED),
        };
        hash.update(meta.dev().to_le_bytes());
        hash.update(meta.ino().to_le_bytes());
        hash.update(meta.ctime().to_le_bytes());
        hash.update(meta.ctime_nsec().to_le_bytes());
    }
    Ok(format!("{:x}", hash.finalize()))
}

pub fn docker_report() -> Result<DockerReport> {
    let (context, socket) = docker_socket(&home()?)?;
    let v: Version = get(&socket, "/version")?;
    let minor_version = minor(&v.api_version)?.min(50);
    ensure!(
        minor_version >= 44 && minor(&v.min_api_version)? <= minor_version,
        "Docker Engine API 1.44–1.50 required"
    );
    let api = format!("1.{minor_version}");
    // Keep read-only inventory available on engines that cannot be verified.
    let engine = engine_stamp(&context, &socket, &api).unwrap_or_default();
    let usage: Usage = get(
        &socket,
        &format!("/v{api}/system/df?type=image&type=container&type=build-cache"),
    )?;
    let checkable = !engine.is_empty()
        && usage.containers.is_some()
        && usage
            .build_cache
            .as_ref()
            .is_some_and(|list| list.iter().all(|c| !c.in_use))
        && engine_stamp(&context, &socket, &api).is_ok_and(|stamp| stamp == engine);
    let mut refs: HashMap<String, Vec<Container>> = HashMap::new();
    let mut running = 0;
    let mut other = 0;
    for c in usage.containers.unwrap_or_default() {
        if c.state == "running" {
            running += 1
        } else {
            other += 1
        }
        let name = c
            .names
            .unwrap_or_default()
            .into_iter()
            .next()
            .unwrap_or_default()
            .trim_start_matches('/')
            .to_owned();
        refs.entry(c.image_id).or_default().push(Container {
            id: c.id,
            name,
            state: c.state,
        });
    }
    let mut images = Vec::new();
    let mut unreferenced = 0;
    let mut unique_estimate = 0u64;
    for img in usage.images.unwrap_or_default() {
        let references = refs.remove(&img.id).unwrap_or_default();
        let reported = img.containers.and_then(|n| u64::try_from(n).ok());
        let shared = img
            .shared_size
            .and_then(|n| u64::try_from(n).ok())
            .filter(|n| *n <= img.size);
        // Disagreement, missing reference counts, or a stopped container
        // rule out the unreferenced classification.
        let unused = references.is_empty() && reported == Some(0);
        let candidate = checkable && unused && shared == Some(0) && img.standalone();
        if unused {
            unreferenced += 1;
            if let Some(s) = shared {
                unique_estimate = unique_estimate.saturating_add(img.size - s)
            }
        }
        images.push(Image {
            id: img.id,
            tags: img.repo_tags.unwrap_or_default(),
            bytes: img.size,
            shared,
            references,
            reported,
            unreferenced: unused,
            candidate,
            created: img.created,
        });
    }
    if !refs.is_empty() {
        for image in &mut images {
            image.candidate = false;
        }
    }
    images.sort_by_key(|i| std::cmp::Reverse((i.unreferenced, i.bytes)));
    let mut cache = usage.build_cache.unwrap_or_default();
    cache.sort_by_key(|i| std::cmp::Reverse(i.bytes));
    let mut cache_bytes = 0u64;
    let mut cache_estimate = 0u64;
    for c in &cache {
        cache_bytes = cache_bytes.saturating_add(c.bytes);
        if !c.in_use && !c.shared {
            cache_estimate = cache_estimate.saturating_add(c.bytes)
        }
    }
    Ok(DockerReport {
        at: Utc::now().timestamp(),
        context,
        api,
        engine,
        layers_bytes: usage.layers_size.and_then(|v| u64::try_from(v).ok()),
        images,
        unmatched: refs.into_values().flatten().collect(),
        running,
        other,
        unreferenced,
        unique_estimate,
        cache,
        cache_bytes,
        cache_estimate,
    })
}

#[derive(Deserialize)]
#[serde(rename_all = "PascalCase")]
struct InspectImage {
    id: String,
    #[serde(deserialize_with = "docker_list")]
    repo_tags: Option<Vec<String>>,
    #[serde(deserialize_with = "docker_list")]
    repo_digests: Option<Vec<String>>,
    parent: String,
    created: String,
    metadata: ImageMetadata,
}

#[derive(Deserialize)]
struct ImageMetadata {
    #[serde(rename = "LastTagTime")]
    last_tag: String,
}

#[derive(Deserialize)]
struct MountedImage {
    #[serde(rename = "ImageID")]
    image_id: String,
    #[serde(rename = "Mounts", deserialize_with = "docker_list")]
    mounts: Option<Vec<MountType>>,
}

#[derive(Deserialize)]
struct MountType {
    #[serde(rename = "Type")]
    kind: String,
}

#[derive(Clone, Serialize)]
pub struct DockerPreview {
    token: String,
    id: String,
    engine: String,
    context: String,
    bytes: u64,
    created: i64,
    last_tag: i64,
    at: i64,
    expires: i64,
}

#[derive(Serialize)]
pub struct DockerRemoval {
    id: String,
    acknowledged: bool,
    absent: Option<bool>,
    at: i64,
}

const TTL: i64 = 90;
static PREVIEW: Mutex<Option<(Instant, DockerPreview)>> = Mutex::new(None);

fn exactly_one<'a>(images: &'a [ImageInfo], image: &Image) -> Result<&'a ImageInfo> {
    let mut found = images.iter().filter(|i| i.id == image.id);
    let row = found.next().context(PROTECTED)?;
    ensure!(
        found.next().is_none()
            && row.standalone()
            && row.created == image.created
            && row.size == image.bytes,
        PROTECTED
    );
    Ok(row)
}

fn timestamp(iso: &str) -> Result<i64> {
    let at = chrono::DateTime::parse_from_rfc3339(iso)
        .map_err(|_| anyhow::anyhow!(PROTECTED))?
        .timestamp();
    ensure!(old_enough(at), PROTECTED);
    Ok(at)
}

// Rebuild the complete evidence on both sides of the confirmation prompt.
// No client-supplied socket, endpoint, timestamp or reference count is used.
fn check_image(id: &str, engine: &str) -> Result<(DockerReport, PathBuf, u64, i64, i64)> {
    ensure!(
        valid_image(id),
        "请提供完整镜像 ID · Full sha256 image ID required"
    );
    ensure!(!engine.is_empty(), PROTECTED);
    let report = docker_report()?;
    ensure!(engine == report.engine, STALE);
    let mut rows = report.images.iter().filter(|i| i.id == id);
    let image = rows.next().context(PROTECTED)?;
    ensure!(image.candidate && rows.next().is_none(), PROTECTED);
    let (context, socket) = docker_socket(&home()?)?;
    ensure!(
        context == report.context && engine_stamp(&context, &socket, &report.api)? == engine,
        STALE
    );
    let api = &report.api;
    let all: Vec<ImageInfo> = get(&socket, &format!("/v{api}/images/json?all=1&digests=1"))?;
    exactly_one(&all, image)?;
    ensure!(
        all.iter()
            .all(|i| i.parent_id.as_deref().is_some_and(|parent| parent != id)),
        PROTECTED
    );
    let dangling: Vec<ImageInfo> = get(
        &socket,
        &format!("/v{api}/images/json?digests=1&filters=%7B%22dangling%22%3A%5B%22true%22%5D%7D"),
    )?;
    exactly_one(&dangling, image)?;
    // Stopped containers count. An image mount can also keep another
    // image live, even if it is not the container's root image.
    let containers: Vec<MountedImage> = get(&socket, &format!("/v{api}/containers/json?all=1"))?;
    ensure!(
        containers.len() as u64 == report.running + report.other
            && containers.iter().all(|c| valid_image(&c.image_id)
                && c.image_id != id
                && c.mounts.as_ref().is_some_and(|mounts| mounts
                    .iter()
                    .all(|m| matches!(m.kind.as_str(), "bind" | "volume" | "tmpfs")))),
        PROTECTED
    );
    let bytes = image.bytes;
    let created = image.created.context(PROTECTED)?;
    let last_tag = inspect_image(&socket, api, id, created)?;
    ensure!(engine_stamp(&context, &socket, api)? == engine, STALE);
    Ok((report, socket, bytes, created, last_tag))
}

fn inspect_image(socket: &Path, api: &str, id: &str, created: i64) -> Result<i64> {
    let info: InspectImage = get(socket, &format!("/v{api}/images/{id}/json"))?;
    ensure!(
        info.id == id
            && info.parent.is_empty()
            && timestamp(&info.created)? == created
            && info.repo_tags.as_ref().is_some_and(Vec::is_empty)
            && info.repo_digests.as_ref().is_some_and(Vec::is_empty),
        PROTECTED
    );
    timestamp(&info.metadata.last_tag)
}

pub fn docker_preview(image_id: String, engine: String) -> Result<DockerPreview> {
    let mut slot = PREVIEW.try_lock().map_err(|_| anyhow::anyhow!(STALE))?;
    *slot = None;
    let (report, _, bytes, created, last_tag) = check_image(&image_id, &engine)?;
    let at = Utc::now().timestamp();
    let preview = DockerPreview {
        token: uuid::Uuid::new_v4().to_string(),
        id: image_id,
        engine,
        context: report.context,
        bytes,
        created,
        last_tag,
        at,
        expires: at + TTL,
    };
    *slot = Some((Instant::now(), preview.clone()));
    Ok(preview)
}

// Use an already-connected socket for the sole mutation. A replacement
// of the socket path after the last checks cannot redirect this request.
fn remove_one(mut stream: UnixStream, api: &str, id: &str) -> Result<bool> {
    const MAX: u64 = 1024 * 1024;
    stream.set_read_timeout(Some(Duration::from_secs(15)))?;
    stream.set_write_timeout(Some(Duration::from_secs(3)))?;
    // HTTP/1.0 with Connection: close avoids transfer encoding and retries.
    let request = format!("DELETE /v{api}/images/{id}?force=false&noprune=true HTTP/1.0\r\nHost: localhost\r\nConnection: close\r\nContent-Length: 0\r\n\r\n");
    stream.write_all(request.as_bytes())?;
    let mut bytes = Vec::new();
    stream.take(MAX + 1).read_to_end(&mut bytes)?;
    ensure!(bytes.len() as u64 <= MAX, OFFLINE);
    let response = std::str::from_utf8(&bytes)?;
    let (header, body) = response.split_once("\r\n\r\n").context(OFFLINE)?;
    if !(header.starts_with("HTTP/1.0 200 ") || header.starts_with("HTTP/1.1 200 ")) {
        return Ok(false);
    }
    let records: Vec<serde_json::Value> = serde_json::from_str(body)?;
    // Layer IDs may accompany the image ID. No untagging is expected.
    Ok(records.iter().any(|r| r["Deleted"] == id)
        && records.iter().all(|r| r.get("Untagged").is_none()))
}

fn absent(report: &DockerReport, socket: &Path, id: &str) -> Result<bool> {
    let api = &report.api;
    let images: Vec<ImageInfo> = get(socket, &format!("/v{api}/images/json?all=1&digests=1"))?;
    ensure!(
        engine_stamp(&report.context, socket, api)? == report.engine,
        STALE
    );
    Ok(!images.iter().any(|i| i.id == id))
}

pub fn docker_remove(token: String, image_id: String, confirmed: bool) -> Result<DockerRemoval> {
    let mut slot = PREVIEW.try_lock().map_err(|_| anyhow::anyhow!(STALE))?;
    let (issued, plan) = slot.take().context(STALE)?;
    let current = || {
        issued.elapsed() < Duration::from_secs(TTL as u64)
            && (plan.at..plan.expires).contains(&Utc::now().timestamp())
    };
    ensure!(
        confirmed && token == plan.token && image_id == plan.id && current(),
        STALE
    );
    let (report, socket, bytes, created, last_tag) = check_image(&image_id, &plan.engine)?;
    ensure!(
        bytes == plan.bytes && created == plan.created && last_tag == plan.last_tag,
        STALE
    );
    let stream = UnixStream::connect(&socket).context(OFFLINE)?;
    ensure!(
        engine_stamp(&report.context, &socket, &report.api)? == plan.engine,
        STALE
    );
    ensure!(
        inspect_image(&socket, &report.api, &image_id, created)? == last_tag && current(),
        STALE
    );
    // Once the request may have reached the daemon, always attempt readback.
    // Do not retry, or turn a timeout plus a missing image into success.
    let acknowledged = remove_one(stream, &report.api, &image_id).unwrap_or(false);
    let absent = absent(&report, &socket, &image_id).ok();
    Ok(DockerRemoval {
        id: image_id,
        acknowledged,
        absent,
        at: Utc::now().timestamp(),
    })
}

#[derive(Serialize)]
pub struct ModelReport {
    pub at: i64,
    pub bytes: u64,
    pub files: u64,
    pub shared_bytes: u64,
    pub skipped: usize,
    pub missing: usize,
    pub models: Vec<Model>,
    pub roots: Vec<String>,
}

#[derive(Serialize)]
pub struct Model {
    pub provider: &'static str,
    pub name: String,
    pub path: PathBuf,
    pub bytes: u64,
    pub shared_bytes: u64,
    pub files: usize,
    pub largest: Vec<Weight>,
}

#[derive(Serialize)]
pub struct Weight {
    pub path: PathBuf,
    pub bytes: u64,
    pub logical: u64,
    pub shared: bool,
}

#[derive(Deserialize)]
struct Manifest {
    config: Option<Layer>,
    layers: Vec<Layer>,
}

#[derive(Deserialize)]
struct Layer {
    digest: String,
}

type FileId = (u64, u64);
type Group = (&'static str, String, PathBuf);

#[derive(Default)]
struct Models {
    files: HashMap<FileId, Weight>,
    groups: BTreeMap<Group, BTreeMap<FileId, PathBuf>>,
    blobs: HashMap<String, (FileId, PathBuf)>,
    manifests: Vec<(Group, BTreeSet<String>)>,
    hub_links: HashMap<PathBuf, usize>,
    skipped: usize,
    missing: usize,
    visited: usize,
    manifest_bytes: u64,
}

const MODEL_ROOTS: [(&str, &str); 4] = [
    ("Ollama", ".ollama/models"),
    ("LM Studio", ".lmstudio/models"),
    ("LM Studio", ".cache/lm-studio/models"),
    ("Hugging Face", ".cache/huggingface/hub"),
];
const MAX_ENTRIES: usize = 200_000;
const MAX_GROUPS: usize = 5_000;
const MAX_MANIFEST_BYTES: u64 = 16 * 1024 * 1024;
const LARGEST: usize = 12;

fn folder(path: &Path) -> io::Result<File> {
    OpenOptions::new()
        .read(true)
        .custom_flags(libc::O_NOFOLLOW_ANY | libc::O_DIRECTORY | libc::O_NONBLOCK)
        .open(path)
}

fn digest(key: &str) -> bool {
    key.len() == 64 && key.bytes().all(|b| b.is_ascii_hexdigit())
}

impl Models {
    // Directory handles are opened with O_NOFOLLOW_ANY. Never dereference a
    // snapshot link or read weights. Only small Ollama manifests are parsed.
    fn walk(
        &mut self,
        provider: &'static str,
        root: &Path,
        path: &Path,
        dir: File,
        depth: usize,
    ) -> Result<()> {
        use std::ffi::CStr;
        use std::os::fd::{AsRawFd, IntoRawFd};
        struct Listing(*mut libc::DIR);
        impl Drop for Listing {
            fn drop(&mut self) {
                unsafe {
                    libc::closedir(self.0);
                }
            }
        }
        let fd = dir.as_raw_fd();
        // SAFETY: fdopendir adopts the open directory descriptor on success.
        let stream = unsafe { libc::fdopendir(fd) };
        if stream.is_null() {
            self.skipped += 1;
            return Ok(());
        }
        let _ = dir.into_raw_fd();
        let listing = Listing(stream);
        loop {
            // SAFETY: the dirent is only read before the next readdir call.
            let entry = unsafe {
                *libc::__error() = 0;
                libc::readdir(listing.0)
            };
            if entry.is_null() {
                if io::Error::last_os_error().raw_os_error() != Some(0) {
                    self.skipped += 1
                }
                break;
            }
            let name = unsafe { CStr::from_ptr((*entry).d_name.as_ptr()) };
            let Ok(part) = name.to_str() else {
                self.skipped += 1;
                continue;
            };
            if part == "." || part == ".." {
                continue;
            }
            self.visited += 1;
            ensure!(
                self.visited <= MAX_ENTRIES && self.groups.len() <= MAX_GROUPS,
                "模型目录过大，已停止扫描 · Model directory exceeds inventory limits"
            );
            if part.chars().any(char::is_control) {
                self.skipped += 1;
                continue;
            }
            if depth == 0
                && match provider {
                    "Ollama" => !matches!(part, "blobs" | "manifests"),
                    "Hugging Face" => !part.starts_with("models--"),
                    _ => part.starts_with('.'),
                }
            {
                continue;
            }
            let child = path.join(part);
            let mut stat = std::mem::MaybeUninit::uninit();
            // SAFETY: fd stays alive for this entire iteration. Final symlinks
            // remain symlinks; metadata is read only after a successful call.
            if unsafe {
                libc::fstatat(
                    fd,
                    name.as_ptr(),
                    stat.as_mut_ptr(),
                    libc::AT_SYMLINK_NOFOLLOW,
                )
            } != 0
            {
                self.skipped += 1;
                continue;
            }
            let stat = unsafe { stat.assume_init() };
            match stat.st_mode & libc::S_IFMT {
                libc::S_IFDIR if depth < 20 => {
                    if let Ok(sub) = folder(&child) {
                        self.walk(provider, root, &child, sub, depth + 1)?;
                    } else {
                        self.skipped += 1
                    }
                }
                libc::S_IFREG => self.add(provider, root, &child, stat),
                libc::S_IFLNK if provider == "Hugging Face" => {
                    // HF revisions refer to ../../blobs/<digest>. Account
                    // for sharing from the link text, never open its target.
                    let target = unsafe {
                        let mut raw = [0u8; 4096];
                        let n =
                            libc::readlinkat(fd, name.as_ptr(), raw.as_mut_ptr().cast(), raw.len());
                        if n <= 0 || n as usize >= raw.len() {
                            None
                        } else {
                            std::str::from_utf8(&raw[..n as usize])
                                .ok()
                                .map(PathBuf::from)
                        }
                    };
                    let Some(target) = target else {
                        self.skipped += 1;
                        continue;
                    };
                    let Some(blob) = target.file_name() else {
                        self.skipped += 1;
                        continue;
                    };
                    let mut parts = child.strip_prefix(root)?.iter();
                    let Some(repo) = parts.next() else { continue };
                    let to_repo = PathBuf::from_iter((0..depth.saturating_sub(1)).map(|_| ".."));
                    if parts.next() == Some(std::ffi::OsStr::new("snapshots"))
                        && depth >= 3
                        && target == to_repo.join("blobs").join(blob)
                    {
                        *self
                            .hub_links
                            .entry(root.join(repo).join("blobs").join(blob))
                            .or_default() += 1;
                    } else {
                        self.skipped += 1
                    }
                }
                _ => self.skipped += 1,
            }
        }
        Ok(())
    }

    fn add(&mut self, provider: &'static str, root: &Path, path: &Path, s: libc::stat) {
        let id = (s.st_dev as u64, s.st_ino);
        let rel = path.strip_prefix(root).expect("child of model root");
        let parts: Vec<_> = rel.iter().filter_map(|p| p.to_str()).collect();
        self.files.entry(id).or_insert_with(|| Weight {
            path: path.to_owned(),
            bytes: (s.st_blocks.max(0) as u64).saturating_mul(512),
            logical: s.st_size.max(0) as u64,
            shared: s.st_nlink > 1,
        });
        let group = match provider {
            "Ollama" if parts.first() == Some(&"manifests") => {
                let Some((tag, model)) = parts[1..]
                    .split_last()
                    .filter(|(_, model)| !model.is_empty())
                else {
                    self.skipped += 1;
                    return;
                };
                let model = model.join("/");
                let label = model
                    .strip_prefix("registry.ollama.ai/library/")
                    .or_else(|| model.strip_prefix("registry.ollama.ai/"))
                    .unwrap_or(&model);
                let group = (provider, format!("{label}:{tag}"), path.to_owned());
                let size = s.st_size.max(0) as u64;
                let manifest = if size <= 512 * 1024
                    && self.manifest_bytes.saturating_add(size) <= MAX_MANIFEST_BYTES
                {
                    self.manifest_bytes += size;
                    read_meta::<Manifest>(path, size).ok()
                } else {
                    None
                };
                if let Some(manifest) = manifest {
                    let mut keys = BTreeSet::new();
                    for layer in manifest.layers.into_iter().chain(manifest.config) {
                        if let Some(key) =
                            layer.digest.strip_prefix("sha256:").filter(|k| digest(k))
                        {
                            keys.insert(key.to_owned());
                        } else {
                            self.skipped += 1
                        }
                    }
                    self.manifests.push((group.clone(), keys));
                } else {
                    self.skipped += 1
                }
                group
            }
            "Ollama" => {
                let name = path
                    .file_name()
                    .and_then(|s| s.to_str())
                    .unwrap_or_default();
                if let Some(key) = name
                    .strip_prefix("sha256-")
                    .filter(|k| digest(k) && parts.len() == 2)
                {
                    self.blobs.insert(key.to_owned(), (id, path.to_owned()));
                    return;
                }
                (provider, "[local files]".into(), root.join("blobs"))
            }
            "Hugging Face" => {
                let repo = parts[0];
                let name = repo.trim_start_matches("models--").replace("--", "/");
                (provider, name, root.join(repo))
            }
            _ => {
                // LM Studio stores publisher/model/weights. Also accept flat
                // custom model directories under the default models root.
                let group = parts[..parts.len().saturating_sub(1).clamp(1, 2)].join("/");
                (provider, group.clone(), root.join(group))
            }
        };
        self.groups
            .entry(group)
            .or_default()
            .insert(id, path.to_owned());
    }

    fn finish(mut self, roots: Vec<String>) -> ModelReport {
        let mut referenced = HashSet::new();
        for (group, keys) in self.manifests {
            for key in keys {
                if let Some((id, path)) = self.blobs.get(&key) {
                    self.groups
                        .entry(group.clone())
                        .or_default()
                        .insert(*id, path.clone());
                    referenced.insert(key);
                } else {
                    self.missing += 1
                }
            }
        }
        for (key, (id, path)) in self.blobs {
            if !referenced.contains(&key) {
                let directory = path.parent().unwrap_or(&path).to_owned();
                self.groups
                    .entry(("Ollama", "[unmatched blobs]".into(), directory))
                    .or_default()
                    .insert(id, path);
            }
        }
        let mut seen = HashSet::new();
        for members in self.groups.values() {
            for (id, path) in members {
                if !seen.insert(*id) || self.hub_links.get(path).copied().unwrap_or(0) > 1 {
                    if let Some(w) = self.files.get_mut(id) {
                        w.shared = true
                    }
                }
            }
        }
        let mut models = Vec::new();
        for ((provider, name, path), members) in self.groups {
            let mut total = 0;
            let mut shared_bytes = 0;
            let mut largest = Vec::new();
            for (id, path) in members {
                let w = &self.files[&id];
                total += w.bytes;
                if w.shared {
                    shared_bytes += w.bytes
                }
                largest.push(Weight {
                    path,
                    bytes: w.bytes,
                    logical: w.logical,
                    shared: w.shared,
                });
            }
            largest.sort_by_key(|w| std::cmp::Reverse((w.bytes, w.logical)));
            let files = largest.len();
            largest.truncate(LARGEST);
            models.push(Model {
                provider,
                name,
                path,
                bytes: total,
                shared_bytes,
                files,
                largest,
            });
        }
        models.sort_by_key(|m| std::cmp::Reverse(m.bytes));
        ModelReport {
            at: Utc::now().timestamp(),
            bytes: self.files.values().map(|w| w.bytes).sum(),
            files: self.files.len() as u64,
            shared_bytes: self
                .files
                .values()
                .filter(|w| w.shared)
                .map(|w| w.bytes)
                .sum(),
            models,
            roots,
            skipped: self.skipped,
            missing: self.missing,
        }
    }
}

pub fn model_report() -> Result<ModelReport> {
    let home = home()?;
    let mut inventory = Models::default();
    let mut roots = Vec::new();
    for (provider, rel) in MODEL_ROOTS {
        let path = home.join(rel);
        match folder(&path) {
            Ok(handle) => {
                roots.push(path.to_string_lossy().into_owned());
                inventory.walk(provider, &path, &path, handle, 0)?;
            }
            Err(e) if e.kind() == io::ErrorKind::NotFound => (),
            Err(_) => inventory.skipped += 1,
        }
    }
    Ok(inventory.finish(roots))
}

pub fn reveal_model(path: &str) -> Result<()> {
    // Rebuild the result instead of trusting an IPC path, a lexical prefix,
    // or a previous snapshot that might have been redirected by a link.
    let path = Path::new(path);
    let exists = model_report()?
        .models
        .iter()
        .any(|m| m.path == path || m.largest.iter().any(|w| w.path == path));
    ensure!(
        exists && path.is_absolute() && path.canonicalize()? == path,
        "模型位置已变化，请重新扫描 · Refresh the model list"
    );
    ensure!(
        Command::new("/usr/bin/open")
            .arg("-R")
            .arg(path)
            .status()?
            .success(),
        "无法在访达中显示 · Finder could not reveal this location"
    );
    Ok(())
}
