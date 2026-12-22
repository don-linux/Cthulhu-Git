//! Author avatars: a few download threads, a disk cache, GPU textures, and
//! initials when there is no picture.
//!
//! The URLs come from [`AvatarResolver`]; this module only fetches, decodes
//! and keeps the results. Nothing is requested while avatars are off.

use std::collections::{HashMap, VecDeque};
use std::fs;
use std::io::Cursor;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::mpsc::{self, Receiver, Sender};
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::{Duration, Instant, SystemTime};

use cthulhu_git::git::Person;
use cthulhu_git::github::{
    ApiStatus, AvatarQuery, AvatarResolver, FetchError, GitHubRepo, HttpError, HttpResponse,
    MAX_BODY, RepoContext, Token, Transport, UreqTransport, fetch_image, sha256_hex,
};
use cthulhu_git::settings::write_atomically;
use eframe::egui::epaint::RectShape;
use eframe::egui::{
    Align2, Color32, ColorImage, Context, CornerRadius, FontId, Painter, Pos2, Rect, TextureHandle,
    TextureOptions, Vec2,
};

use super::theme::Palette;

const WORKERS: usize = 4;
const IMAGE_TTL: Duration = Duration::from_hours(168);
/// Short, so a new Gravatar shows up within a day.
const MISS_TTL: Duration = Duration::from_hours(24);
/// Decoder limits: avatars are 96 px, nothing legitimate is near these.
const MAX_SIDE: u32 = 1024;
const MAX_DECODE_BYTES: u64 = 16 * 1024 * 1024;
const TEXTURE_SIDE: u32 = 96;

/// Wait before asking again when the API failed for a passing reason.
const RETRY_AFTER: Duration = Duration::from_secs(120);

enum Entry {
    Pending,
    Ready(TextureHandle),
    Missing,
    /// No picture, but the API could not tell: see [`Loaded::Undecided`].
    Undecided {
        repo: Option<GitHubRepo>,
        commit: bool,
    },
    /// Nothing yet, but the API may answer later (it was paused or failed).
    Retry(Instant),
}

struct Job {
    key: String,
    emails: Vec<String>,
    repo: Option<RepoContext>,
    authored: Option<String>,
}

enum Loaded {
    Image(ColorImage),
    Missing,
    /// No picture, and the API could not tell whether there is one. With what
    /// the lookup had to ask about: another repository, or the first commit
    /// this person wrote, asks again.
    Undecided {
        repo: Option<GitHubRepo>,
        commit: bool,
    },
    RetryAt(Instant),
}

struct Done {
    key: String,
    loaded: Loaded,
    /// The token generation the lookup ran with.
    generation: u64,
}

/// Pictures kept on the GPU. Older ones are dropped and reloaded from the
/// disk cache if they scroll back into view.
const MAX_TEXTURES: usize = 512;

pub struct AvatarService {
    shared: Shared,
    /// The newest token, applied by the worker after it drops cached misses.
    /// A miss read before that is reported with [`Shared::applied`], not with
    /// the generation the job was queued under.
    latest: Arc<Mutex<(u64, Option<Token>)>>,
    entries: HashMap<String, Entry>,
    ready: VecDeque<String>,
    jobs: Option<Sender<Job>>,
    done_tx: Sender<Done>,
    done_rx: Receiver<Done>,
}

/// What the service shares with the threads that look avatars up.
#[derive(Clone)]
struct Shared {
    /// Read by the workers too, so a queued lookup stops when avatars are
    /// turned off.
    enabled: Arc<AtomicBool>,
    cache: Option<DiskCache>,
    /// Held by a worker for a whole API round trip. The UI thread never locks it.
    resolver: Arc<Mutex<AvatarResolver>>,
    /// Copied out of the resolver after each lookup, for the settings page.
    status: Arc<Mutex<ApiStatus>>,
    /// Bumped by [`AvatarService::set_token`], so a lookup that ran with the
    /// old token does not leave a stale "no avatar", and stops asking the API
    /// with it.
    generation: Arc<AtomicU64>,
    applied: Arc<AtomicU64>,
}

impl AvatarService {
    /// `cache_dir` is the per-user cache folder; `None` keeps avatars in memory only.
    pub fn new(cache_dir: Option<PathBuf>, enabled: bool) -> Self {
        Self::with_transport(Arc::new(UreqTransport::default()), cache_dir, enabled)
    }

    /// Never fetches and draws initials only. For tests: with avatars off, the
    /// app still builds [`Self::new`] and turns it on with [`Self::set_enabled`].
    pub fn disabled() -> Self {
        Self::with_transport(Arc::new(Offline), None, false)
    }

    /// [`Self::new`] with the transport given.
    pub(crate) fn with_transport(
        transport: Arc<dyn Transport>,
        cache_dir: Option<PathBuf>,
        enabled: bool,
    ) -> Self {
        let (done_tx, done_rx) = mpsc::channel();
        Self {
            shared: Shared {
                enabled: Arc::new(AtomicBool::new(enabled)),
                cache: cache_dir.map(|dir| DiskCache { dir }),
                resolver: Arc::new(Mutex::new(AvatarResolver::new(transport))),
                status: Arc::new(Mutex::new(ApiStatus::default())),
                generation: Arc::new(AtomicU64::new(0)),
                applied: Arc::new(AtomicU64::new(0)),
            },
            latest: Arc::new(Mutex::new((0, None))),
            entries: HashMap::new(),
            ready: VecDeque::new(),
            jobs: None,
            done_tx,
            done_rx,
        }
    }

    /// Turning avatars off stops the queued lookups; only a request already
    /// on the wire finishes.
    pub fn set_enabled(&mut self, enabled: bool) {
        self.shared.enabled.store(enabled, Ordering::SeqCst);
    }

    /// A different token may reach more repositories: the API answers and the
    /// "no avatar" marks are forgotten, pictures already found are kept.
    /// Returns at once; the resolver takes the token on a thread of its own,
    /// because a worker may be holding it for a request.
    pub fn set_token(&mut self, token: Option<Token>) {
        let generation = self.shared.generation.fetch_add(1, Ordering::SeqCst) + 1;
        *lock(&self.latest) = (generation, token);
        self.entries.retain(|_, entry| {
            !matches!(
                entry,
                Entry::Missing | Entry::Undecided { repo: Some(_), .. } | Entry::Retry(_)
            )
        });
        let shared = self.shared.clone();
        let latest = Arc::clone(&self.latest);
        thread::spawn(move || {
            // Held to the end: two changes in a row run two of these threads,
            // in any order, and the older one must not undo the newer.
            let mut resolver = lock(&shared.resolver);
            let (generation, token) = lock(&latest).clone();
            // The other thread applied it. Again would drop what the resolver
            // learned since, such as a rate-limit pause.
            if shared.applied.load(Ordering::Acquire) == generation {
                return;
            }
            resolver.set_token(token);
            *lock(&shared.status) = resolver.status().clone();
            // Drop the misses first. Publishing the generation before that
            // lets a disk miss be kept as the answer for the new token.
            if let Some(cache) = &shared.cache {
                cache.clear_misses();
            }
            shared.applied.store(generation, Ordering::Release);
        });
    }

    /// Never waits on a request in flight.
    pub fn api_status(&self) -> ApiStatus {
        lock(&self.shared.status).clone()
    }

    /// Uploads the pictures that finished downloading. Call once per frame.
    pub fn poll(&mut self, ctx: &Context) {
        let generation = self.shared.generation.load(Ordering::SeqCst);
        while let Ok(done) = self.done_rx.try_recv() {
            let entry = match done.loaded {
                Loaded::Image(image) => {
                    self.ready.push_back(done.key.clone());
                    Entry::Ready(ctx.load_texture(
                        format!("avatar-{}", sha256_hex(&done.key)),
                        image,
                        TextureOptions::LINEAR,
                    ))
                }
                // Asked with a token that has since changed: ask again.
                _ if done.generation != generation => {
                    self.entries.remove(&done.key);
                    continue;
                }
                Loaded::Missing => Entry::Missing,
                Loaded::Undecided { repo, commit } => Entry::Undecided { repo, commit },
                Loaded::RetryAt(at) => Entry::Retry(at),
            };
            self.entries.insert(done.key, entry);
        }
        while self.ready.len() > MAX_TEXTURES {
            if let Some(old) = self.ready.pop_front()
                && matches!(self.entries.get(&old), Some(Entry::Ready(_)))
            {
                self.entries.remove(&old);
            }
        }
    }

    /// The picture for `person`, once it has arrived. The first call queues
    /// the lookup. `authored` is a commit this person wrote, for the API.
    pub fn texture(
        &mut self,
        ctx: &Context,
        person: &Person,
        repo: Option<&RepoContext>,
        authored: Option<&str>,
    ) -> Option<TextureHandle> {
        if !self.shared.enabled.load(Ordering::SeqCst) {
            return None;
        }
        let key = person.email_key();
        if key.is_empty() {
            return None;
        }
        match self.entries.get(&key) {
            Some(Entry::Ready(texture)) => return Some(texture.clone()),
            Some(Entry::Pending | Entry::Missing) => return None,
            Some(Entry::Undecided {
                repo: asked,
                commit,
            }) if repo.is_none_or(|context| {
                asked.as_ref() == Some(&context.repo) && (*commit || authored.is_none())
            }) =>
            {
                return None;
            }
            Some(Entry::Retry(at)) if Instant::now() < *at => return None,
            Some(Entry::Undecided { .. } | Entry::Retry(_)) | None => {}
        }
        self.entries.insert(key.clone(), Entry::Pending);
        let job = Job {
            key,
            emails: person.emails(),
            repo: repo.cloned(),
            authored: authored.map(str::to_owned),
        };
        if self
            .sender(ctx)
            .is_none_or(|sender| sender.send(job).is_err())
        {
            self.jobs = None;
        }
        None
    }

    fn sender(&mut self, ctx: &Context) -> Option<&Sender<Job>> {
        if self.jobs.is_none() {
            let (sender, receiver) = mpsc::channel::<Job>();
            let receiver = Arc::new(Mutex::new(receiver));
            for index in 0..WORKERS {
                let receiver = Arc::clone(&receiver);
                let shared = self.shared.clone();
                let done = self.done_tx.clone();
                let ctx = ctx.clone();
                let spawned = thread::Builder::new()
                    .name(format!("avatar-{index}"))
                    .spawn(move || {
                        loop {
                            let Ok(job) = lock(&receiver).recv() else {
                                return;
                            };
                            let (loaded, generation) = load(&job, &shared);
                            if done
                                .send(Done {
                                    key: job.key,
                                    loaded,
                                    generation,
                                })
                                .is_err()
                            {
                                return;
                            }
                            ctx.request_repaint();
                        }
                    });
                if spawned.is_err() {
                    return None;
                }
            }
            self.jobs = Some(sender);
        }
        self.jobs.as_ref()
    }
}

/// A poisoned lock only means a worker panicked mid-request; the state is
/// still usable.
fn lock<T>(mutex: &Mutex<T>) -> std::sync::MutexGuard<'_, T> {
    mutex
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner)
}

fn load(job: &Job, shared: &Shared) -> (Loaded, u64) {
    let cache = shared.cache.as_ref();
    // Read before the cache: a token is applied after the misses on disk are
    // dropped, so one found here was not written under a newer token.
    let applied = shared.applied.load(Ordering::Acquire);
    let seen = |loaded| (loaded, applied);
    // Avatars were turned off while this lookup waited. `RetryAt(now)` ends
    // the pending entry, so turning them back on asks again.
    let stopped = || seen(Loaded::RetryAt(Instant::now()));
    let off = || !shared.enabled.load(Ordering::SeqCst);
    match cache.map(|cache| cache.lookup(&job.key)) {
        Some(Cached::Image(bytes)) => {
            if let Some(image) = decode(&bytes) {
                return seen(Loaded::Image(image));
            }
        }
        Some(Cached::Miss) => return seen(Loaded::Missing),
        Some(Cached::Unknown) | None => {}
    }
    // A newer token, or none, waits for the resolver lock this lookup holds.
    let replaced =
        || shared.generation.load(Ordering::SeqCst) != shared.applied.load(Ordering::Acquire);
    let now = super::now_unix();
    let (answer, transport, asked_with) = {
        let mut resolver = lock(&shared.resolver);
        // Read under the lock, so it names the token this lookup asks with
        // even if a newer one is applied before it ends.
        let asked_with = shared.applied.load(Ordering::Acquire);
        // Checked before each request, with the lock held: lookups queue on
        // it while one asks the API. A token removed or replaced meanwhile is
        // not sent again; the answer stays provisional and is asked anew.
        let answer = resolver.resolve(
            &AvatarQuery {
                emails: &job.emails,
                repo: job.repo.as_ref(),
                authored: job.authored.as_deref(),
            },
            now,
            &|| !off() && !replaced(),
        );
        *lock(&shared.status) = resolver.status().clone();
        (answer, resolver.transport(), asked_with)
    };
    let seen = |loaded| (loaded, asked_with);
    let mut retryable = false;
    for url in &answer.urls {
        if off() {
            return stopped();
        }
        match fetch_image(transport.as_ref(), url) {
            Ok(bytes) => {
                if let Some(image) = decode(&bytes) {
                    if let Some(cache) = cache {
                        cache.store_image(&job.key, &bytes);
                    }
                    return seen(Loaded::Image(image));
                }
            }
            Err(FetchError::Missing) => {}
            Err(FetchError::Unavailable) => retryable = true,
        }
    }
    if retryable {
        return seen(Loaded::RetryAt(Instant::now() + RETRY_AFTER));
    }
    if answer.provisional {
        // The API may still find this person: do not remember a miss.
        let wait = answer
            .retry_at
            .map_or(RETRY_AFTER, |at| {
                Duration::from_secs(at.saturating_sub(now))
            })
            .max(Duration::from_secs(1));
        return seen(Loaded::RetryAt(Instant::now() + wait));
    }
    // Not final, so it stays off the disk.
    if answer.undecided {
        return seen(Loaded::Undecided {
            repo: job.repo.as_ref().map(|context| context.repo.clone()),
            commit: job.authored.is_some(),
        });
    }
    // Setting a token clears the misses on disk. One found without it and
    // written after that would hide the person until it expires.
    if let Some(cache) = cache
        && asked_with == shared.generation.load(Ordering::SeqCst)
    {
        cache.store_miss(&job.key);
    }
    seen(Loaded::Missing)
}

/// PNG or JPEG within [`MAX_SIDE`], cropped square and scaled to
/// [`TEXTURE_SIDE`] when larger.
pub(crate) fn decode(bytes: &[u8]) -> Option<ColorImage> {
    let mut reader = image::ImageReader::new(Cursor::new(bytes))
        .with_guessed_format()
        .ok()?;
    // Whatever other crates enable in `image`, only these two are decoded.
    if !matches!(
        reader.format(),
        Some(image::ImageFormat::Png | image::ImageFormat::Jpeg)
    ) {
        return None;
    }
    let mut limits = image::Limits::default();
    limits.max_image_width = Some(MAX_SIDE);
    limits.max_image_height = Some(MAX_SIDE);
    limits.max_alloc = Some(MAX_DECODE_BYTES);
    reader.limits(limits);
    let mut picture = reader.decode().ok()?;
    if picture.width() != picture.height() || picture.width() > TEXTURE_SIDE {
        let side = picture.width().min(picture.height()).min(TEXTURE_SIDE);
        picture = picture.resize_to_fill(side, side, image::imageops::FilterType::Triangle);
    }
    let rgba = picture.to_rgba8();
    let size = [rgba.width() as usize, rgba.height() as usize];
    Some(ColorImage::from_rgba_unmultiplied(size, rgba.as_raw()))
}

enum Cached {
    Image(Vec<u8>),
    Miss,
    Unknown,
}

/// `<sha256(address)>.img` for a picture, `.miss` for "nothing found".
/// Best effort: a write that fails only means the lookup runs again.
#[derive(Clone)]
struct DiskCache {
    dir: PathBuf,
}

impl DiskCache {
    fn path(&self, key: &str, extension: &str) -> PathBuf {
        self.dir.join(format!("{}.{extension}", sha256_hex(key)))
    }

    fn lookup(&self, key: &str) -> Cached {
        let image = self.path(key, "img");
        // Plain files no larger than a download, so a planted symlink or a
        // huge file is never read.
        let small_file = fs::symlink_metadata(&image)
            .is_ok_and(|meta| meta.file_type().is_file() && meta.len() <= MAX_BODY);
        if small_file
            && fresh(&image, IMAGE_TTL)
            && let Ok(bytes) = fs::read(&image)
        {
            return Cached::Image(bytes);
        }
        if fresh(&self.path(key, "miss"), MISS_TTL) {
            return Cached::Miss;
        }
        Cached::Unknown
    }

    fn store_image(&self, key: &str, bytes: &[u8]) {
        let _ = self.write(&self.path(key, "img"), bytes);
        let _ = fs::remove_file(self.path(key, "miss"));
    }

    fn store_miss(&self, key: &str) {
        let _ = self.write(&self.path(key, "miss"), b"");
    }

    fn write(&self, path: &Path, bytes: &[u8]) -> std::io::Result<()> {
        fs::create_dir_all(&self.dir)?;
        write_atomically(path, bytes)
    }

    fn clear_misses(&self) {
        let Ok(entries) = fs::read_dir(&self.dir) else {
            return;
        };
        for entry in entries.flatten() {
            let path = entry.path();
            if path
                .extension()
                .is_some_and(|extension| extension == "miss")
            {
                let _ = fs::remove_file(path);
            }
        }
    }
}

fn fresh(path: &std::path::Path, ttl: Duration) -> bool {
    fs::symlink_metadata(path)
        .ok()
        .filter(|meta| meta.file_type().is_file())
        .and_then(|meta| meta.modified().ok())
        .and_then(|modified| SystemTime::now().duration_since(modified).ok())
        .is_some_and(|age| age < ttl)
}

/// Refuses every request.
pub(crate) struct Offline;

impl Transport for Offline {
    fn get_once(&self, _: &str, _: &[(&str, String)]) -> Result<HttpResponse, HttpError> {
        Err(HttpError::NotAllowed)
    }
}

/// Up to two letters: the first of the first and last words of the name, or
/// the first letter of the address.
pub fn initials(person: &Person) -> String {
    let mut letters = person
        .name
        .split_whitespace()
        .filter_map(|word| word.chars().next())
        .filter(|letter| letter.is_alphanumeric());
    let first = letters
        .next()
        .or_else(|| person.email.chars().find(|c| c.is_alphanumeric()))
        .unwrap_or('?');
    std::iter::once(first)
        .chain(letters.next_back())
        .map(single_upper)
        .collect()
}

/// The uppercase letter, unless uppercasing makes more than one (`ß` is
/// `SS`, `ﬃ` is `FFI`): then the letter as written, so initials stay two.
fn single_upper(letter: char) -> char {
    let mut upper = letter.to_uppercase();
    match (upper.next(), upper.next()) {
        (Some(only), None) => only,
        _ => letter,
    }
}

/// A lane color picked from the address, so a person keeps one color.
fn initials_color(person: &Person) -> usize {
    person
        .email_key()
        .bytes()
        .fold(0x811c_9dc5_u32, |hash, byte| {
            (hash ^ u32::from(byte)).wrapping_mul(0x0100_0193)
        }) as usize
}

/// A round avatar, or initials on a faded lane color. `ring` draws a border
/// in that color, so stacked avatars stay apart.
pub fn paint_avatar(
    painter: &Painter,
    center: Pos2,
    diameter: f32,
    person: &Person,
    texture: Option<&TextureHandle>,
    palette: &Palette,
    ring: Option<Color32>,
) {
    let radius = diameter / 2.0;
    if let Some(ring) = ring {
        painter.circle_filled(center, radius + 1.5, ring);
    }
    let rect = Rect::from_center_size(center, Vec2::splat(diameter));
    if let Some(texture) = texture {
        let corner = CornerRadius::same(radius.round().clamp(0.0, 255.0) as u8);
        painter.add(
            RectShape::filled(rect, corner, Color32::WHITE).with_texture(
                texture.id(),
                Rect::from_min_max(Pos2::ZERO, Pos2::new(1.0, 1.0)),
            ),
        );
        return;
    }
    let color = initials_color(person);
    painter.circle_filled(center, radius, palette.background);
    painter.circle_filled(center, radius, palette.graph_chip(color, true));
    painter.text(
        center,
        Align2::CENTER_CENTER,
        initials(person),
        FontId::proportional(diameter * 0.42),
        palette.graph_color(color),
    );
}

#[cfg(test)]
mod tests {
    use super::*;

    fn person(name: &str, email: &str) -> Person {
        Person::new(name, email)
    }

    #[test]
    fn initials_use_the_first_and_last_words() {
        assert_eq!(initials(&person("Ada Voss", "a@b")), "AV");
        assert_eq!(initials(&person("Herbert West Jr", "a@b")), "HJ");
        assert_eq!(initials(&person("cthulhu", "a@b")), "C");
        assert_eq!(initials(&person("  ", "zed@b")), "Z");
        assert_eq!(initials(&person("", "")), "?");
        assert_eq!(initials(&person("ñandú ébano", "a@b")), "ÑÉ");
        assert_eq!(initials(&person("- Cursor Agent", "a@b")), "CA");
        assert_eq!(initials(&person("ß ß", "a@b")), "ßß");
        assert_eq!(initials(&person("ŉ ﬁ", "a@b")), "ŉﬁ");
        assert_eq!(initials(&person("ßeta Smith", "a@b")), "ßS");
        assert_eq!(initials(&person("", "\u{fb03}x@b")), "\u{fb03}");
    }

    /// One address keeps one lane color however it is written, and people
    /// spread over the lanes instead of sharing one.
    #[test]
    fn a_person_keeps_one_color_and_people_spread_over_the_lanes() {
        let palette = crate::ui::theme::DEFAULT_THEME.palette;
        let color =
            |name: &str, email: &str| palette.graph_color(initials_color(&person(name, email)));
        assert_eq!(
            color("Ada", "Ada@Miskatonic.test"),
            color("Someone else", " ada@miskatonic.test "),
            "one address, two spellings"
        );
        let people = [
            "ada", "west", "wilbur", "lavinia", "herbert", "randolph", "asenath", "keziah",
            "robert", "nahum", "henry", "walter",
        ];
        let colors: std::collections::HashSet<Color32> = people
            .iter()
            .map(|name| color(name, &format!("{name}@miskatonic.test")))
            .collect();
        assert!(
            colors.len() >= cthulhu_git::git::LANE_COLORS / 2,
            "{} people share {} colors",
            people.len(),
            colors.len()
        );
    }

    fn png(width: u32, height: u32) -> Vec<u8> {
        let mut bytes = Vec::new();
        image::RgbaImage::from_pixel(width, height, image::Rgba([10, 20, 30, 255]))
            .write_to(&mut Cursor::new(&mut bytes), image::ImageFormat::Png)
            .expect("encode");
        bytes
    }

    #[test]
    fn the_disk_cache_keeps_pictures_and_misses_apart() {
        let dir = tempfile::TempDir::new().expect("temp dir");
        let cache = DiskCache {
            dir: dir.path().join("avatars"),
        };
        assert!(matches!(
            cache.lookup("ada@miskatonic.test"),
            Cached::Unknown
        ));
        cache.store_miss("ada@miskatonic.test");
        assert!(matches!(cache.lookup("ada@miskatonic.test"), Cached::Miss));
        cache.store_image("ada@miskatonic.test", b"bytes");
        assert!(
            matches!(cache.lookup("ada@miskatonic.test"), Cached::Image(bytes) if bytes == b"bytes")
        );
        cache.store_miss("west@arkham.test");
        cache.clear_misses();
        assert!(matches!(cache.lookup("west@arkham.test"), Cached::Unknown));
        let names: Vec<String> = fs::read_dir(dir.path().join("avatars"))
            .expect("dir")
            .map(|entry| {
                entry
                    .expect("entry")
                    .file_name()
                    .to_string_lossy()
                    .into_owned()
            })
            .collect();
        assert_eq!(names.len(), 1, "{names:?}");
        assert!(
            !names[0].contains("ada"),
            "file names are hashed: {names:?}"
        );
    }

    /// A picture is kept for a week and a miss for a day, then asked again.
    #[test]
    fn the_disk_cache_keeps_an_entry_for_its_age() {
        const DAY: Duration = Duration::from_hours(24);
        let rows = [
            ("a picture of three days", "img", 3 * DAY, true),
            ("a picture of eight days", "img", 8 * DAY, false),
            (
                "a miss of 25 hours",
                "miss",
                DAY + Duration::from_hours(1),
                false,
            ),
        ];
        for (case, extension, age, kept) in rows {
            let dir = tempfile::TempDir::new().expect("temp dir");
            let cache = DiskCache {
                dir: dir.path().to_path_buf(),
            };
            if extension == "img" {
                cache.store_image("old@example.test", b"bytes");
            } else {
                cache.store_miss("old@example.test");
            }
            fs::File::options()
                .write(true)
                .open(cache.path("old@example.test", extension))
                .and_then(|file| file.set_modified(SystemTime::now() - age))
                .expect("age the file");
            let found = !matches!(cache.lookup("old@example.test"), Cached::Unknown);
            assert_eq!(found, kept, "{case:?}");
        }
    }

    /// The cache writes nothing larger than a download, so a bigger file was
    /// planted and is never read.
    #[test]
    fn the_disk_cache_reads_no_picture_larger_than_a_download() {
        for (case, len, read) in [
            ("at the cap", MAX_BODY, true),
            ("past the cap", MAX_BODY + 1, false),
        ] {
            let dir = tempfile::TempDir::new().expect("temp dir");
            let cache = DiskCache {
                dir: dir.path().to_path_buf(),
            };
            fs::File::create(cache.path("big@example.test", "img"))
                .and_then(|file| file.set_len(len))
                .expect("plant the picture");
            let found = matches!(cache.lookup("big@example.test"), Cached::Image(_));
            assert_eq!(found, read, "{case:?}");
        }
    }

    /// A new token may find what the old one could not: the misses and the
    /// waits go. The pictures, the lookups in flight and the misses that had
    /// no repository to ask about stay.
    #[test]
    fn a_new_token_forgets_only_what_it_may_change() {
        let ctx = Context::default();
        let mut service = AvatarService::disabled();
        let picture = ctx.load_texture(
            "picture",
            decode(&png(8, 8)).expect("png"),
            TextureOptions::LINEAR,
        );
        let rows = [
            ("a picture", Entry::Ready(picture), true),
            ("a lookup in flight", Entry::Pending, true),
            (
                "a miss without a repository",
                Entry::Undecided {
                    repo: None,
                    commit: false,
                },
                true,
            ),
            (
                "a miss in a repository the API does not show",
                Entry::Undecided {
                    repo: Some(lanterns().repo),
                    commit: true,
                },
                false,
            ),
            ("a miss", Entry::Missing, false),
            ("a wait", Entry::Retry(Instant::now()), false),
        ];
        let mut expected = Vec::new();
        for (case, entry, kept) in rows {
            service.entries.insert(case.to_owned(), entry);
            expected.push((case, kept));
        }
        service.set_token(None);
        for (case, kept) in expected {
            assert_eq!(service.entries.contains_key(case), kept, "{case:?}");
        }
    }

    /// Only the newest pictures stay on the GPU; an older one is read again
    /// from the disk cache when it scrolls back.
    #[test]
    fn the_oldest_picture_leaves_the_gpu_past_the_cap() {
        let ctx = Context::default();
        let mut service = AvatarService::disabled();
        let picture = decode(&png(8, 8)).expect("png");
        let key = |index: usize| format!("{index}@example.test");
        let ready = |service: &AvatarService| {
            service
                .entries
                .values()
                .filter(|entry| matches!(entry, Entry::Ready(_)))
                .count()
        };
        for index in 0..=MAX_TEXTURES {
            service
                .done_tx
                .send(Done {
                    key: key(index),
                    loaded: Loaded::Image(picture.clone()),
                    generation: 0,
                })
                .expect("send");
            if index + 1 == MAX_TEXTURES {
                service.poll(&ctx);
                assert_eq!(ready(&service), MAX_TEXTURES, "at the cap");
            }
        }
        service.poll(&ctx);
        assert_eq!(ready(&service), MAX_TEXTURES, "past the cap");
        assert!(
            !service.entries.contains_key(&key(0)),
            "the oldest is still kept"
        );
        assert!(service.entries.contains_key(&key(1)));
    }

    #[test]
    fn a_disabled_service_never_queues_work() {
        let ctx = Context::default();
        let mut service = AvatarService::disabled();
        let ada = person("Ada", "ada@miskatonic.test");
        assert!(service.texture(&ctx, &ada, None, None).is_none());
        assert!(service.jobs.is_none());
        assert!(service.entries.is_empty());
    }

    /// The fake network: one reply per kind of host, every URL recorded.
    /// With a hold, the first request waits until the test sends on it.
    struct Net {
        api: Reply,
        avatar: Reply,
        gravatar: Reply,
        /// Every URL asked, and whether the request carried the token.
        asked: Mutex<Vec<(String, bool)>>,
        hold: Mutex<Option<Receiver<()>>>,
        held: AtomicBool,
    }

    #[derive(Debug, Clone, Copy)]
    enum Reply {
        Picture,
        /// 200 with [`NO_ACCOUNT`].
        NoAccount,
        Status(u16),
        TimedOut,
        /// 403 with no requests left, and a reset GitHub puts a minute ago
        /// by this machine's clock.
        LimitEnded,
    }

    #[derive(Debug, Clone, Copy, PartialEq, Eq)]
    enum Host {
        Api,
        /// `api.github.com`, with the token.
        ApiWithToken,
        /// `avatars.githubusercontent.com` or `github.com/<login>.png`.
        Avatar,
        Gravatar,
    }

    fn host(url: &str) -> Host {
        if url.starts_with("https://api.github.com/") {
            Host::Api
        } else if url.starts_with("https://gravatar.com/") {
            Host::Gravatar
        } else {
            Host::Avatar
        }
    }

    impl Transport for Net {
        fn get_once(
            &self,
            url: &str,
            headers: &[(&str, String)],
        ) -> Result<HttpResponse, HttpError> {
            let token = headers
                .iter()
                .any(|(name, _)| name.eq_ignore_ascii_case("Authorization"));
            self.asked.lock().unwrap().push((url.to_owned(), token));
            let hold = self.hold.lock().unwrap().take();
            if let Some(hold) = hold {
                self.held.store(true, Ordering::SeqCst);
                let _ = hold.recv_timeout(Duration::from_secs(5));
                self.held.store(false, Ordering::SeqCst);
            }
            let reply = match host(url) {
                Host::Api | Host::ApiWithToken => self.api,
                Host::Avatar => self.avatar,
                Host::Gravatar => self.gravatar,
            };
            let (status, headers, body) = match reply {
                Reply::Picture => (200, Vec::new(), png(8, 8)),
                Reply::NoAccount => (200, Vec::new(), NO_ACCOUNT.to_vec()),
                Reply::Status(status) => (status, Vec::new(), Vec::new()),
                Reply::TimedOut => return Err(HttpError::TimedOut),
                Reply::LimitEnded => {
                    let reset = SystemTime::now() - Duration::from_secs(60);
                    let reset = reset
                        .duration_since(std::time::UNIX_EPOCH)
                        .expect("clock")
                        .as_secs();
                    let headers = vec![
                        ("x-ratelimit-remaining".to_owned(), "0".to_owned()),
                        ("x-ratelimit-reset".to_owned(), reset.to_string()),
                    ];
                    (403, headers, Vec::new())
                }
            };
            Ok(HttpResponse {
                status,
                headers,
                body,
            })
        }
    }

    #[derive(Debug, Clone, Copy)]
    enum Step {
        /// `texture` for every person, with or without a GitHub
        /// repository, then wait for the answers or for a held request.
        Ask {
            repo: bool,
        },
        /// The same in another GitHub repository.
        AskElsewhere,
        /// The same in the first repository, with this commit as theirs.
        AskAsAuthor(&'static str),
        /// Turn avatars off while the first request is held, then let it go.
        TurnOff,
        TurnOn,
        /// Set a token, and wait until lookups ask with it.
        SetToken,
        /// Remove the token while the first request is held, let it go, and
        /// wait until lookups ask without it.
        RemoveToken,
        /// Let the held request go, then wait for the answers.
        Release,
        /// Every retry is due.
        Expire,
    }

    #[derive(Debug, Clone, Copy, PartialEq, Eq)]
    enum End {
        Picture,
        Missing,
        Undecided,
        /// Asked again on the next frame that draws the person.
        RetryNow,
        RetryLater,
    }

    struct Lookup {
        case: &'static str,
        people: &'static [&'static str],
        api: Reply,
        avatar: Reply,
        gravatar: Reply,
        hold: bool,
        /// A token is set first; the API answers 401 to it.
        rejected_token: bool,
        steps: &'static [Step],
        /// Every request, in order.
        asked: &'static [Host],
        end: End,
        miss_file: bool,
    }

    const NOREPLY: &str = "1+ada@users.noreply.github.com";

    /// A listing with one commit by Ada, whose address has no account.
    const NO_ACCOUNT: &[u8] = br#"[{
        "sha": "cd",
        "commit": { "author": { "email": "ada@miskatonic.test" } },
        "author": null
    }]"#;

    /// One person and every host answers 404, without a hold or a token.
    /// Each row names what it changes; `case`, `steps`, `asked` and `end` always.
    const NOTHING_FOUND: Lookup = Lookup {
        case: "",
        people: &["ada@miskatonic.test"],
        api: Reply::Status(404),
        avatar: Reply::Status(404),
        gravatar: Reply::Status(404),
        hold: false,
        rejected_token: false,
        steps: &[],
        asked: &[],
        end: End::Missing,
        miss_file: false,
    };

    /// Turned off while the API, held, has not answered yet.
    const TURNED_OFF_WHILE_ASKED: Lookup = Lookup {
        hold: true,
        steps: &[Step::Ask { repo: true }, Step::TurnOff],
        asked: &[Host::Api],
        end: End::RetryNow,
        ..NOTHING_FOUND
    };

    const LOOKUPS: &[Lookup] = &[
        Lookup {
            case: "nothing without a repository: not final, and not asked again without one",
            steps: &[Step::Ask { repo: false }, Step::Ask { repo: false }],
            asked: &[Host::Gravatar],
            end: End::Undecided,
            ..NOTHING_FOUND
        },
        Lookup {
            case: "nothing without a repository, then the API is asked in a GitHub one",
            api: Reply::NoAccount,
            steps: &[Step::Ask { repo: false }, Step::Ask { repo: true }],
            asked: &[Host::Gravatar, Host::Api, Host::Gravatar],
            end: End::Missing,
            miss_file: true,
            ..NOTHING_FOUND
        },
        Lookup {
            case: "GitHub links no account to the address: final in every repository",
            api: Reply::NoAccount,
            steps: &[Step::Ask { repo: true }, Step::AskElsewhere],
            asked: &[Host::Api, Host::Gravatar],
            end: End::Missing,
            miss_file: true,
            ..NOTHING_FOUND
        },
        Lookup {
            case: "a repository the API does not show: asked again only in another one",
            steps: &[
                Step::Ask { repo: true },
                Step::Ask { repo: true },
                Step::AskElsewhere,
            ],
            // A 404 for the head is an unpushed commit: the default branch is listed next.
            asked: &[
                Host::Api,
                Host::Api,
                Host::Gravatar,
                Host::Api,
                Host::Api,
                Host::Gravatar,
            ],
            end: End::Undecided,
            ..NOTHING_FOUND
        },
        Lookup {
            case: "first seen as a co-author: asked once more with a commit they wrote",
            people: &["west@arkham.test"],
            api: Reply::NoAccount,
            steps: &[
                Step::Ask { repo: true },
                Step::AskAsAuthor("ef"),
                Step::AskAsAuthor("ef"),
                Step::Ask { repo: true },
            ],
            asked: &[Host::Api, Host::Gravatar, Host::Api, Host::Gravatar],
            end: End::Undecided,
            ..NOTHING_FOUND
        },
        Lookup {
            case: "first seen as a co-author, then their commit has no account: final",
            people: &["west@arkham.test"],
            api: Reply::NoAccount,
            steps: &[Step::Ask { repo: true }, Step::AskAsAuthor("cd")],
            asked: &[Host::Api, Host::Gravatar, Host::Gravatar],
            end: End::Missing,
            miss_file: true,
            ..NOTHING_FOUND
        },
        Lookup {
            case: "a timeout tries the next URL",
            people: &[NOREPLY],
            avatar: Reply::TimedOut,
            gravatar: Reply::Picture,
            steps: &[Step::Ask { repo: false }],
            asked: &[Host::Avatar, Host::Gravatar],
            end: End::Picture,
            ..NOTHING_FOUND
        },
        Lookup {
            case: "every URL timed out: no miss is stored, a retry waits, and a due one asks again",
            people: &[NOREPLY],
            avatar: Reply::TimedOut,
            gravatar: Reply::TimedOut,
            steps: &[
                Step::Ask { repo: false },
                Step::Ask { repo: false },
                Step::Expire,
                Step::Ask { repo: false },
            ],
            asked: &[Host::Avatar, Host::Gravatar, Host::Avatar, Host::Gravatar],
            end: End::RetryLater,
            ..NOTHING_FOUND
        },
        Lookup {
            case: "turned off mid-lookup: the next URL waits until it is back on",
            people: &[NOREPLY],
            gravatar: Reply::Picture,
            hold: true,
            steps: &[
                Step::Ask { repo: false },
                Step::TurnOff,
                Step::TurnOn,
                Step::Ask { repo: false },
            ],
            asked: &[Host::Avatar, Host::Avatar, Host::Gravatar],
            end: End::Picture,
            ..NOTHING_FOUND
        },
        Lookup {
            case: "turned off while the API answers one person: the queued one asks nothing",
            people: &["ada@miskatonic.test", "west@arkham.test"],
            api: Reply::Status(500),
            ..TURNED_OFF_WHILE_ASKED
        },
        Lookup {
            case: "turned off while the API lists the head: the default branch is not listed",
            ..TURNED_OFF_WHILE_ASKED
        },
        Lookup {
            case: "turned off while a token is rejected: the API is not asked again without it",
            api: Reply::Status(401),
            rejected_token: true,
            asked: &[Host::ApiWithToken],
            ..TURNED_OFF_WHILE_ASKED
        },
        Lookup {
            case: "a rate limit already over by this clock: the next lookup asks the API again",
            api: Reply::LimitEnded,
            steps: &[
                Step::Ask { repo: true },
                Step::Expire,
                Step::Ask { repo: true },
            ],
            asked: &[Host::Api, Host::Gravatar, Host::Api, Host::Gravatar],
            end: End::RetryLater,
            ..NOTHING_FOUND
        },
        Lookup {
            case: "the API fails for now: asked again later, no miss stored",
            api: Reply::Status(500),
            steps: &[Step::Ask { repo: true }],
            asked: &[Host::Api, Host::Gravatar],
            end: End::RetryLater,
            ..NOTHING_FOUND
        },
        Lookup {
            case: "a rejected token is dropped and the API asked without it",
            api: Reply::Status(401),
            rejected_token: true,
            steps: &[Step::Ask { repo: true }],
            asked: &[Host::ApiWithToken, Host::Api, Host::Gravatar],
            end: End::Undecided,
            ..NOTHING_FOUND
        },
        Lookup {
            case: "a token removed while the API lists the head: the default branch is listed without it",
            hold: true,
            steps: &[
                Step::SetToken,
                Step::Ask { repo: true },
                Step::RemoveToken,
                Step::Ask { repo: true },
            ],
            // The first lookup stops before its second request and is asked
            // anew once the token is gone.
            asked: &[
                Host::ApiWithToken,
                Host::Gravatar,
                Host::Api,
                Host::Api,
                Host::Gravatar,
            ],
            end: End::Undecided,
            ..NOTHING_FOUND
        },
        Lookup {
            case: "a token set before a lookup without it finds nothing: asked again, not read from disk",
            people: &[NOREPLY],
            hold: true,
            steps: &[
                Step::Ask { repo: true },
                Step::SetToken,
                Step::Release,
                Step::Ask { repo: true },
            ],
            asked: &[Host::Avatar, Host::Gravatar, Host::Avatar, Host::Gravatar],
            end: End::Missing,
            miss_file: true,
            ..NOTHING_FOUND
        },
        Lookup {
            case: "a picture, then avatars off: initials",
            gravatar: Reply::Picture,
            steps: &[Step::Ask { repo: false }, Step::TurnOff],
            asked: &[Host::Gravatar],
            end: End::Picture,
            ..NOTHING_FOUND
        },
    ];

    fn pending(service: &AvatarService, people: &[Person]) -> bool {
        people.iter().any(|person| {
            matches!(
                service.entries.get(&person.email_key()),
                Some(Entry::Pending)
            )
        })
    }

    fn lanterns() -> RepoContext {
        RepoContext {
            repo: GitHubRepo {
                owner: "miskatonic".to_owned(),
                name: "lanterns".to_owned(),
            },
            head: "ab".repeat(20),
        }
    }

    /// Waits until lookups ask with the token set last.
    fn until_applied(service: &AvatarService) {
        let deadline = Instant::now() + Duration::from_secs(5);
        while service.shared.applied.load(Ordering::SeqCst)
            != service.shared.generation.load(Ordering::SeqCst)
            && Instant::now() < deadline
        {
            thread::sleep(Duration::from_millis(5));
        }
    }

    /// Polls until no lookup is pending, or until `stop` says so.
    fn settle(
        service: &mut AvatarService,
        ctx: &Context,
        people: &[Person],
        stop: impl Fn() -> bool,
    ) {
        let deadline = Instant::now() + Duration::from_secs(5);
        while Instant::now() < deadline {
            service.poll(ctx);
            if !pending(service, people) || stop() {
                return;
            }
            thread::sleep(Duration::from_millis(10));
        }
    }

    #[test]
    fn a_lookup_ends_with_a_picture_a_miss_or_a_retry() {
        let context = lanterns();
        let mut elsewhere = lanterns();
        "whalers".clone_into(&mut elsewhere.repo.name);
        for row in LOOKUPS {
            let case = row.case;
            let (release, hold) = mpsc::channel();
            let net = Arc::new(Net {
                api: row.api,
                avatar: row.avatar,
                gravatar: row.gravatar,
                asked: Mutex::new(Vec::new()),
                hold: Mutex::new(row.hold.then_some(hold)),
                held: AtomicBool::new(false),
            });
            let dir = tempfile::TempDir::new().expect("temp dir");
            let ctx = Context::default();
            let mut service = AvatarService::with_transport(
                Arc::clone(&net) as Arc<dyn Transport>,
                Some(dir.path().to_path_buf()),
                true,
            );
            let people: Vec<Person> = row
                .people
                .iter()
                .map(|email| person("Someone", email))
                .collect();
            let held = || net.held.load(Ordering::SeqCst);
            if row.rejected_token {
                service.set_token(Some(
                    Token::parse("ghp_rejectedtokenvalue").expect("a valid test token"),
                ));
                until_applied(&service);
            }
            for step in row.steps {
                match *step {
                    Step::Ask { .. } | Step::AskElsewhere | Step::AskAsAuthor(_) => {
                        let (repo, authored) = match step {
                            Step::Ask { repo: false } => (None, None),
                            Step::AskElsewhere => (Some(&elsewhere), None),
                            Step::AskAsAuthor(commit) => (Some(&context), Some(*commit)),
                            _ => (Some(&context), None),
                        };
                        for someone in &people {
                            service.texture(&ctx, someone, repo, authored);
                        }
                        settle(&mut service, &ctx, &people, held);
                    }
                    Step::TurnOff => {
                        settle(&mut service, &ctx, &people, || row.hold && held());
                        service.set_enabled(false);
                        let _ = release.send(());
                        settle(&mut service, &ctx, &people, || false);
                    }
                    Step::TurnOn => service.set_enabled(true),
                    Step::SetToken => {
                        service.set_token(Some(
                            Token::parse("ghp_lanternkeeperstoken").expect("a valid test token"),
                        ));
                        until_applied(&service);
                    }
                    Step::RemoveToken => {
                        settle(&mut service, &ctx, &people, || row.hold && held());
                        service.set_token(None);
                        let _ = release.send(());
                        settle(&mut service, &ctx, &people, || false);
                        until_applied(&service);
                    }
                    Step::Release => {
                        let _ = release.send(());
                        settle(&mut service, &ctx, &people, || false);
                    }
                    Step::Expire => {
                        for entry in service.entries.values_mut() {
                            if let Entry::Retry(at) = entry {
                                *at = Instant::now();
                            }
                        }
                    }
                }
            }
            let asked: Vec<Host> = net
                .asked
                .lock()
                .unwrap()
                .iter()
                .map(|(url, token)| match host(url) {
                    Host::Api if *token => Host::ApiWithToken,
                    other => other,
                })
                .collect();
            assert_eq!(asked, row.asked, "{case:?}");
            let now = Instant::now();
            for someone in &people {
                let end = match service.entries.get(&someone.email_key()) {
                    Some(Entry::Ready(_)) => End::Picture,
                    Some(Entry::Missing) => End::Missing,
                    Some(Entry::Undecided { .. }) => End::Undecided,
                    Some(Entry::Retry(at)) if *at > now => End::RetryLater,
                    Some(Entry::Retry(_)) => End::RetryNow,
                    Some(Entry::Pending) | None => panic!("{case:?}: no answer for {someone:?}"),
                };
                assert_eq!(end, row.end, "{case:?}: {someone:?}");
                if end == End::Picture {
                    let on = service.shared.enabled.load(Ordering::SeqCst);
                    let shown = service.texture(&ctx, someone, None, None).is_some();
                    assert_eq!(
                        shown, on,
                        "{case:?}: a picture shows only while avatars are on"
                    );
                }
            }
            assert_eq!(
                service.api_status().token_rejected,
                row.rejected_token,
                "{case:?}"
            );
            let miss_file = fs::read_dir(dir.path()).expect("cache dir").any(|entry| {
                entry
                    .expect("entry")
                    .path()
                    .extension()
                    .is_some_and(|extension| extension == "miss")
            });
            assert_eq!(miss_file, row.miss_file, "{case:?}");
        }
    }

    /// A token removed right after it was set, while a lookup holds the
    /// resolver, is not asked with: the threads that apply the changes end in
    /// any order. One round can pass by luck, so there are many.
    #[test]
    fn the_last_of_several_token_changes_is_the_one_applied() {
        const ROUNDS: usize = 60;
        let ctx = Context::default();
        let someone = [person("Someone", "ada@miskatonic.test")];
        let repo = lanterns();
        for round in 0..ROUNDS {
            let net = Arc::new(Net {
                api: Reply::Status(404),
                avatar: Reply::Status(404),
                gravatar: Reply::Status(404),
                asked: Mutex::default(),
                hold: Mutex::default(),
                held: AtomicBool::new(false),
            });
            let mut service =
                AvatarService::with_transport(Arc::clone(&net) as Arc<dyn Transport>, None, true);
            let resolver = Arc::clone(&service.shared.resolver);
            let lookup = lock(&resolver);
            for _ in 0..10 {
                service.set_token(Some(
                    Token::parse("ghp_removedtokenvalue").expect("a valid test token"),
                ));
                service.set_token(None);
            }
            drop(lookup);
            // Each thread holds a handle until it ends.
            let deadline = Instant::now() + Duration::from_secs(5);
            while Arc::strong_count(&service.latest) > 1 && Instant::now() < deadline {
                thread::sleep(Duration::from_millis(1));
            }
            assert_eq!(
                service.shared.applied.load(Ordering::SeqCst),
                service.shared.generation.load(Ordering::SeqCst),
                "round {round}: an older change was applied last"
            );
            service.texture(&ctx, &someone[0], Some(&repo), None);
            settle(&mut service, &ctx, &someone, || false);
            let asked = net.asked.lock().unwrap();
            assert!(!asked.is_empty(), "round {round}: nothing was asked");
            assert!(
                asked.iter().all(|(_, token)| !token),
                "round {round}: asked with the removed token"
            );
        }
    }

    /// A planted `{hash}.img.{pid}.tmp` symlink must not be followed. The
    /// outside file keeps its bytes and the cache path receives the image.
    #[cfg(unix)]
    #[test]
    fn avatar_cache_does_not_follow_temp_symlink() {
        use std::os::unix::fs::symlink;

        let cache_dir = tempfile::TempDir::new().expect("cache dir");
        let outside = tempfile::TempDir::new().expect("outside dir");
        let cache = DiskCache {
            dir: cache_dir.path().to_path_buf(),
        };
        let key = "ada@miskatonic.test";
        let image = cache.path(key, "img");
        let tmp = image.with_added_extension(format!("{}.tmp", std::process::id()));
        let target = outside.path().join("precious.txt");
        let original = b"precious-outside-target\n";
        assert!(target.is_absolute());
        assert!(!target.starts_with(cache_dir.path()));
        fs::create_dir_all(cache_dir.path()).expect("cache dir exists");
        fs::write(&target, original).expect("target");
        symlink(&target, &tmp).expect("temp symlink");
        assert!(
            fs::symlink_metadata(&tmp)
                .expect("temp meta")
                .file_type()
                .is_symlink()
        );

        cache.store_image(key, b"image-bytes");

        assert_eq!(
            fs::read(&target).expect("target after store"),
            original,
            "store_image followed the temp symlink and modified a file outside the cache"
        );
        assert_eq!(
            fs::read(&image).expect("cached image"),
            b"image-bytes",
            "the cache path should hold the image after the planted symlink is replaced"
        );
        assert!(
            fs::symlink_metadata(&image)
                .expect("image meta")
                .file_type()
                .is_file()
        );
        assert!(!tmp.exists(), "temp path must not remain");
    }

    /// A miss written for the previous token must not be reported as the
    /// answer of a token that has not been applied yet, and an answer for a
    /// token since replaced is dropped, so the next frame asks again.
    #[test]
    fn a_miss_counts_for_the_token_it_was_read_under() {
        let dir = tempfile::TempDir::new().expect("temp dir");
        let cache = DiskCache {
            dir: dir.path().to_path_buf(),
        };
        let key = "ada@miskatonic.test";
        cache.store_miss(key);
        let job = Job {
            key: key.to_owned(),
            emails: vec![key.to_owned()],
            repo: None,
            authored: None,
        };
        let shared = Shared {
            enabled: Arc::new(AtomicBool::new(true)),
            cache: Some(cache),
            resolver: Arc::new(Mutex::new(AvatarResolver::new(Arc::new(Offline)))),
            status: Arc::default(),
            generation: Arc::new(AtomicU64::new(6)),
            applied: Arc::new(AtomicU64::new(5)),
        };
        let (loaded, generation) = load(&job, &shared);
        assert!(matches!(loaded, Loaded::Missing));
        assert_eq!(
            generation, 5,
            "the miss belongs to the token already applied, not the one just queued"
        );
        let ctx = Context::default();
        for (case, answered_under, kept) in [
            ("a token since replaced", generation, false),
            ("the current token", generation + 1, true),
        ] {
            let mut service = AvatarService::disabled();
            service
                .shared
                .generation
                .store(generation + 1, Ordering::SeqCst);
            service
                .done_tx
                .send(Done {
                    key: key.to_owned(),
                    loaded: Loaded::Missing,
                    generation: answered_under,
                })
                .expect("send");
            service.poll(&ctx);
            assert_eq!(service.entries.contains_key(key), kept, "{case:?}");
        }
    }
}
