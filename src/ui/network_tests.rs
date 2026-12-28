//! Avatar decoding, issue links and relative times, the settings pages
//! (GitHub Auth, fonts, History, About) and the history's author card, all
//! without the network or the real keychain.
//!
//! Nothing here constructs [`AvatarService::new`](avatars::AvatarService::new), [`UreqTransport`](cthulhu_git::github::UreqTransport),
//! or the system keychain: `GitHubAuth` gets `memory_keychain()`.

use std::cell::RefCell;
use std::io::Cursor;
use std::path::PathBuf;
use std::rc::Rc;
use std::thread;
use std::time::Duration;

use cthulhu_git::git::{GraphCommit, GraphTip, Person, layout_graph};
use cthulhu_git::github::{ApiStatus, TokenError};
use eframe::egui::accesskit::{Role, Toggled};
use eframe::egui::output::OutputCommand;
use eframe::egui::{self, ColorImage};
use egui_kittest::Harness;
use egui_kittest::kittest::{NodeT, Queryable};
use image::ImageFormat;
use proptest::prelude::*;
use proptest::string::string_regex;
use proptest::test_runner::FileFailurePersistence;

use super::avatars;
use super::github_auth::{GitHubAuth, Stored};
use super::hover::{self, Segment};
use super::settings::{self, AboutInfo, SettingsView};
use super::terminal::Terminal;
use super::test_support::{
    Offline, assert_exact, button_label, buttons_labeled, describe_actions, open_typefaces,
    opened_graph, press, show_repo,
};
use super::theme;
use super::{Action, OpenedRepo};

const DAY_SECS: i64 = 24 * 60 * 60;
/// `ghp_` plus 36 characters: the shape of a classic personal access token.
const FAKE_TOKEN: &str = "ghp_networktesttokenvalueXXXXXXXXXXXXXXX";
const TOKEN_LINK: &str = "Open GitHub's token form, already set to read-only";
const AVATAR_CHECKBOX: &str = "Show author avatars";
const HOVER_SUMMARY: &str = "Lanterns for the night expedition";
const HOVER_AUTHOR: &str = "Ada Voss";
const HOVER_COAUTHOR: &str = "Herbert West";
const POSSIBLE_LATER: [&str; 5] = [
    "Pull requests on each branch label: number, title, state and reviews",
    "CI status for each commit, beside its hash",
    "Titles of the issues and pull requests a message mentions, in the hover",
    "Releases and tags with their notes",
    "Who approved or merged a pull request",
];

/// No network and an empty environment.
fn offline_auth() -> GitHubAuth {
    super::github_auth::tests::offline()
}

fn proptest_config() -> ProptestConfig {
    ProptestConfig {
        cases: 64,
        failure_persistence: Some(Box::new(FileFailurePersistence::Off)),
        ..ProptestConfig::default()
    }
}

fn arb_issue_text() -> impl Strategy<Value = String> {
    prop_oneof![
        string_regex("\\PC{0,36}").expect("any-character regex"),
        string_regex("(GH-|#|[A-Za-z0-9_.]|ünïcode|✓| |/){0,20}").expect("marker regex"),
    ]
}

/// The two formats `decode` keeps. Any other is refused by format: see the
/// BMP and TIFF cases.
fn raster_formats() -> [ImageFormat; 2] {
    [ImageFormat::Png, ImageFormat::Jpeg]
}

fn encode_image(
    width: u32,
    height: u32,
    format: ImageFormat,
    pixel: impl Fn(u32, u32) -> [u8; 4],
) -> Vec<u8> {
    let image = image::RgbaImage::from_fn(width, height, |x, y| image::Rgba(pixel(x, y)));
    let mut bytes = Vec::new();
    image::DynamicImage::ImageRgba8(image)
        .write_to(&mut Cursor::new(&mut bytes), format)
        .unwrap_or_else(|error| panic!("encode {format:?} {width}x{height}: {error}"));
    bytes
}

fn solid(width: u32, height: u32, format: ImageFormat) -> Vec<u8> {
    encode_image(width, height, format, |_, _| [20, 40, 80, 255])
}

/// Left/top third red, middle third green, right/bottom third blue.
fn banded(width: u32, height: u32, format: ImageFormat, vertical: bool) -> Vec<u8> {
    encode_image(width, height, format, move |x, y| {
        let along = if vertical { y } else { x };
        let limit = if vertical { height } else { width };
        let third = limit / 3;
        if along < third {
            [220, 0, 0, 255]
        } else if along < third * 2 {
            [0, 200, 0, 255]
        } else {
            [0, 0, 220, 255]
        }
    })
}

fn assert_square(bytes: &[u8], side: usize, what: &str) {
    let image = avatars::decode(bytes).unwrap_or_else(|| panic!("{what} was refused"));
    assert_eq!(image.size, [side, side], "{what}");
    assert!(side <= 96, "{what}");
}

fn rgba_at(image: &ColorImage, x: usize, y: usize) -> [u8; 4] {
    image.pixels[y * image.size[0] + x].to_array()
}

/// Center-crop keeps the middle band. A stretch would paint the ends red and blue.
fn assert_middle_band(image: &ColorImage, vertical: bool, what: &str) {
    let (width, height) = (image.size[0], image.size[1]);
    let samples = if vertical {
        [
            (width / 2, height / 4),
            (width / 2, height / 2),
            (width / 2, 3 * height / 4),
        ]
    } else {
        [
            (width / 4, height / 2),
            (width / 2, height / 2),
            (3 * width / 4, height / 2),
        ]
    };
    for (x, y) in samples {
        let [red, green, blue, alpha] = rgba_at(image, x, y);
        assert!(
            green > 180 && red < 40 && blue < 40 && alpha > 200,
            "{what} pixel {x},{y} is {red},{green},{blue},{alpha}; expected the middle band"
        );
    }
}

#[test]
fn decode_squares_png_and_jpeg() {
    for format in raster_formats() {
        let name = format!("{format:?}");
        assert_square(&solid(48, 48, format), 48, &format!("{name} 48"));
        assert_square(&solid(96, 96, format), 96, &format!("{name} 96"));
        assert_square(&solid(97, 97, format), 96, &format!("{name} 97"));
        assert_square(&solid(300, 200, format), 96, &format!("{name} 300x200"));
        assert_square(&solid(180, 90, format), 90, &format!("{name} 180x90"));
        assert_square(&solid(1024, 16, format), 16, &format!("{name} 1024x16"));
        assert_square(&solid(16, 1024, format), 16, &format!("{name} 16x1024"));
        // The largest side allowed on both: the memory cap must leave room.
        assert_square(&solid(1024, 1024, format), 96, &format!("{name} 1024"));
        let wide = banded(120, 40, format, false);
        assert_square(&wide, 40, &format!("{name} wide"));
        let tall = banded(40, 120, format, true);
        assert_square(&tall, 40, &format!("{name} tall"));
        if format != ImageFormat::Jpeg {
            assert_middle_band(
                &avatars::decode(&wide).expect("wide"),
                false,
                &format!("{name} wide crop"),
            );
            assert_middle_band(
                &avatars::decode(&tall).expect("tall"),
                true,
                &format!("{name} tall crop"),
            );
        }
    }
}

#[test]
fn decode_refuses_oversize_corrupt_empty_and_other_formats() {
    for format in raster_formats() {
        let name = format!("{format:?}");
        assert!(
            avatars::decode(&solid(1025, 16, format)).is_none(),
            "{name} wide"
        );
        assert!(
            avatars::decode(&solid(16, 1025, format)).is_none(),
            "{name} tall"
        );
        let bytes = solid(32, 24, format);
        assert!(
            avatars::decode(&bytes[..bytes.len() / 3]).is_none(),
            "{name} truncated"
        );
        // A one-byte JPEG change can still decode. Wipe the payload after the
        // header so the container is no longer a picture.
        let mut corrupt = bytes.clone();
        let keep = 4.min(corrupt.len());
        for byte in &mut corrupt[keep..] {
            *byte = 0;
        }
        assert!(avatars::decode(&corrupt).is_none(), "{name} corrupt");
    }
    assert!(avatars::decode(b"").is_none(), "empty");
    assert!(avatars::decode(b"not an image").is_none());
    assert!(avatars::decode(b"GIF89a").is_none(), "gif header only");
    assert!(
        avatars::decode(b"\xff\xd8\xff").is_none(),
        "jpeg header only"
    );
    assert!(
        avatars::decode(&[137, 80, 78, 71, 13, 10, 26, 10]).is_none(),
        "png signature only"
    );
    assert!(avatars::decode(&[0, 1, 2, 3, 4, 5, 6, 7]).is_none());
    // Only PNG and JPEG, whatever else the clipboard compiles into `image`:
    // BMP on Windows, TIFF on macOS.
    for (format, bytes) in [("bmp", bmp_1x1()), ("tiff", tiff_1x1())] {
        assert!(avatars::decode(&bytes).is_none(), "{format}");
    }
}

/// A 1x1 8-bit gray TIFF: header, one IFD of nine entries, one pixel.
fn tiff_1x1() -> Vec<u8> {
    let mut file = b"II*\0".to_vec();
    file.extend(8u32.to_le_bytes());
    file.extend(9u16.to_le_bytes());
    // (tag, type: 3 short or 4 long, value): width, height, bits, no
    // compression, black is zero, strip offset, samples, rows, strip bytes.
    for (tag, kind, value) in [
        (256u16, 3u16, 1u32),
        (257, 3, 1),
        (258, 3, 8),
        (259, 3, 1),
        (262, 3, 1),
        (273, 4, 122),
        (277, 3, 1),
        (278, 3, 1),
        (279, 4, 1),
    ] {
        file.extend(tag.to_le_bytes());
        file.extend(kind.to_le_bytes());
        file.extend(1u32.to_le_bytes());
        file.extend(value.to_le_bytes());
    }
    file.extend(0u32.to_le_bytes());
    file.push(200);
    file
}

/// A 1x1 24-bit BMP: file header, info header, one padded row.
fn bmp_1x1() -> Vec<u8> {
    let mut file = b"BM".to_vec();
    for field in [58u32, 0, 54, 40, 1, 1] {
        file.extend(field.to_le_bytes());
    }
    file.extend([1, 0, 24, 0]);
    file.extend([0u8; 24]);
    file.extend([0, 0, 255, 0]);
    file
}

fn is_github_name(value: &str) -> bool {
    !value.is_empty()
        && value
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || matches!(c, '_' | '.' | '-'))
}

fn assert_issue_segments(text: &str) {
    let segments = hover::issue_segments(text);
    let rebuilt: String = segments
        .iter()
        .map(|segment| match segment {
            Segment::Text(part) | Segment::Issue { label: part, .. } => *part,
        })
        .collect();
    assert_eq!(rebuilt, text, "{segments:?}");
    for segment in segments {
        let Segment::Issue {
            label,
            owner,
            repo,
            number,
        } = segment
        else {
            continue;
        };
        assert!(number >= 1, "{text:?} {label:?}");
        let digits = number.to_string();
        assert!(
            label.ends_with(&digits),
            "{label:?} does not end with {digits}"
        );
        let trailing: String = label
            .chars()
            .rev()
            .take_while(char::is_ascii_digit)
            .collect::<String>()
            .chars()
            .rev()
            .collect();
        assert_eq!(trailing, digits, "{text:?} {label:?}");
        match (owner, repo) {
            (None, None) => {}
            (Some(owner), Some(repo)) => {
                assert!(is_github_name(owner), "{owner:?}");
                assert!(is_github_name(repo), "{repo:?}");
                assert!(
                    label.contains(&format!("{owner}/{repo}")),
                    "{label:?} missing {owner}/{repo}"
                );
            }
            other => panic!("owner/repo pair {other:?} in {text:?}"),
        }
    }
}

proptest! {
    #![proptest_config(proptest_config())]

    #[test]
    fn issue_segments_cover_every_string(text in arb_issue_text()) {
        assert_issue_segments(&text);
    }
}

fn time_rank(text: &str) -> (u8, u64) {
    if text == "just now" {
        return (0, 0);
    }
    let mut words = text.split(' ');
    let count: u64 = words
        .next()
        .and_then(|word| word.parse().ok())
        .unwrap_or_else(|| panic!("no count in {text:?}"));
    let unit = words
        .next()
        .unwrap_or_else(|| panic!("no unit in {text:?}"));
    let ago = words.next().unwrap_or_else(|| panic!("no ago in {text:?}"));
    assert_eq!(ago, "ago", "{text:?}");
    assert!(words.next().is_none(), "trailing words in {text:?}");
    let rank = match unit {
        "minute" | "minutes" => 1,
        "hour" | "hours" => 2,
        "day" | "days" => 3,
        "week" | "weeks" => 4,
        "month" | "months" => 5,
        "year" | "years" => 6,
        other => panic!("unknown unit {other} in {text:?}"),
    };
    if count == 1 {
        assert!(!unit.ends_with('s'), "plural for one: {text:?}");
    } else {
        assert!(unit.ends_with('s'), "singular for {count}: {text:?}");
    }
    (rank, count)
}

fn assert_monotonic_seconds(start: i64, end: i64) {
    assert!(start <= end);
    let mut previous = time_rank(&hover::relative_time(start, 0));
    let mut seconds = start;
    while seconds < end {
        seconds += 1;
        let rank = time_rank(&hover::relative_time(seconds, 0));
        assert!(
            previous <= rank,
            "at {seconds}s, {} {previous:?} then {} {rank:?}",
            hover::relative_time(seconds - 1, 0),
            hover::relative_time(seconds, 0),
        );
        previous = rank;
    }
}

#[test]
fn relative_time_larger_differences_do_not_shrink() {
    assert_eq!(hover::relative_time(0, 0), "just now");
    assert_eq!(hover::relative_time(10, 10_000), "just now");
    assert_eq!(hover::relative_time(i64::MIN, i64::MAX), "just now");
    let huge = time_rank(&hover::relative_time(i64::MAX, 0));
    assert_eq!(huge.0, 6, "i64::MAX should be years, got {huge:?}");
    assert!(huge.1 >= 1);
    assert_eq!(time_rank(&hover::relative_time(i64::MAX, i64::MIN)), huge);

    // Every second across the minute/hour/day/week boundaries, the month
    // boundary (30 days) and the year boundary (365 days). Unit rank is the
    // primary key, so "1 week" is after "6 days" and "1 year" is after
    // "12 months".
    assert_monotonic_seconds(0, 8 * DAY_SECS);
    assert_monotonic_seconds(28 * DAY_SECS, 32 * DAY_SECS);
    assert_monotonic_seconds(360 * DAY_SECS, 370 * DAY_SECS);

    let mut previous = time_rank(&hover::relative_time(0, 0));
    for day in 1..=30 * 365 {
        let rank = time_rank(&hover::relative_time(day * DAY_SECS, 0));
        assert!(
            previous <= rank,
            "day {day}: {previous:?} then {rank:?} {}",
            hover::relative_time(day * DAY_SECS, 0)
        );
        previous = rank;
    }
}

fn for_each_node(harness: &Harness<'_, ()>, mut visit: impl FnMut(&egui_kittest::Node<'_>)) {
    let root = harness.root();
    visit(&root);
    for node in root.children_recursive() {
        visit(&node);
    }
}

fn node_strings(node: &egui_kittest::Node<'_>) -> Vec<String> {
    let access = node.accesskit_node();
    let mut texts = Vec::new();
    if let Some(label) = access.label() {
        texts.push(label);
    }
    if let Some(value) = access.value() {
        texts.push(value);
    }
    if let Some(description) = access.description() {
        texts.push(description);
    }
    if let Some(url) = access.url() {
        texts.push(url.to_owned());
    }
    if let Some(placeholder) = access.placeholder() {
        texts.push(placeholder.to_owned());
    }
    texts
}

fn tree_contains(harness: &Harness<'_, ()>, needle: &str) -> bool {
    let mut found = false;
    for_each_node(harness, |node| {
        if node_strings(node).iter().any(|text| text.contains(needle)) {
            found = true;
        }
    });
    found
}

fn label_dump(harness: &Harness<'_, ()>) -> String {
    let mut lines = Vec::new();
    for_each_node(harness, |node| {
        let role = node.accesskit_node().role();
        for text in node_strings(node) {
            lines.push(format!("{role:?} {text}"));
        }
    });
    lines.join("\n")
}

fn click_label(harness: &mut Harness<'_, ()>, label: &str) {
    {
        harness.get_by_label(label).click();
    }
    harness.step();
}

fn password_field<'a>(harness: &'a Harness<'_, ()>) -> egui_kittest::Node<'a> {
    harness
        .query_by_role(Role::PasswordInput)
        .unwrap_or_else(|| harness.get_by_role(Role::TextInput))
}

fn password_display(harness: &Harness<'_, ()>) -> String {
    let field = password_field(harness);
    let own = field.value().unwrap_or_default();
    if !own.is_empty() {
        return own;
    }
    field.children().filter_map(|child| child.value()).collect()
}

/// The settings harness, the GitHub Auth state it edits, and the actions it returned.
type SettingsHarness = (
    Harness<'static, ()>,
    Rc<RefCell<GitHubAuth>>,
    Rc<RefCell<Vec<Action>>>,
);

/// What the Terminal page's preview shows in place of a shell.
const PREVIEW_EXITED: &str = "exit 0";

/// The interface and terminal faces the settings page is drawn with.
type FontChoice = Rc<RefCell<(Option<String>, Option<String>)>>;

/// The faces in the open list, in its order; none while it is closed.
fn listed_faces(harness: &Harness<'_, ()>) -> Vec<String> {
    let faces = || {
        super::fonts::UI_FACES
            .iter()
            .chain(super::fonts::TERMINAL_FACES)
    };
    harness
        .query_all_by_role(Role::Button)
        .map(|node| button_label(&node))
        .filter(|name| name == "Hack" || faces().any(|face| face.name == name))
        .collect()
}

/// `cwd` is the open repository, which gives the Terminal page its preview. The
/// preview holds [`PREVIEW_EXITED`], so no test starts the shell of whoever
/// runs it. With `fonts`, the chosen faces are installed before the page draws,
/// the way the app does each frame; without, egui keeps its own fonts. `api`
/// is what the avatar lookups learned from GitHub.
fn open_settings_with(
    about: AboutInfo,
    settings_writable: bool,
    github: GitHubAuth,
    cwd: Option<PathBuf>,
    fonts: Option<FontChoice>,
    api: ApiStatus,
) -> SettingsHarness {
    let github = Rc::new(RefCell::new(github));
    let github_ui = Rc::clone(&github);
    let actions = Rc::new(RefCell::new(Vec::new()));
    let actions_ui = Rc::clone(&actions);
    let mut fonts = fonts.map(|chosen| (chosen, super::fonts::FontService::default()));
    let mut page_state = settings::PageState::default();
    page_state.preview = cwd.as_ref().map(|_| Terminal::Exited {
        message: PREVIEW_EXITED.to_owned(),
    });
    let view = SettingsView {
        author_avatars: true,
        startup_animation: true,
        shortcuts: std::collections::BTreeMap::new(),
        api_status: api,
        busy: false,
        syncing: None,
        settings_unread: (!settings_writable).then(|| "The settings could not be read.".to_owned()),
        error: None,
        about,
    };
    let harness = Harness::builder()
        .with_size(egui::Vec2::new(1100.0, 1600.0))
        .with_pixels_per_point(1.0)
        .build_ui(move |ui| {
            theme::apply(ui.ctx(), theme::DEFAULT_THEME);
            // The app collects finished keychain and network tasks every frame.
            github_ui.borrow_mut().poll(ui.ctx());
            let (ui_font, terminal_font) = match &mut fonts {
                Some((chosen, service)) => {
                    let (ui_font, terminal_font) = chosen.borrow().clone();
                    service.sync(ui.ctx(), ui_font.as_deref(), terminal_font.as_deref());
                    (ui_font, terminal_font)
                }
                None => (None, None),
            };
            let produced = settings::show(
                ui,
                ui_font.as_deref(),
                terminal_font.as_deref(),
                &mut page_state,
                cwd.as_deref(),
                &view,
                &mut github_ui.borrow_mut(),
            );
            *actions_ui.borrow_mut() = produced;
        });
    (harness, github, actions)
}

fn open_settings() -> SettingsHarness {
    open_settings_with(
        AboutInfo::current("2.43.0"),
        true,
        offline_auth(),
        None,
        None,
        ApiStatus::default(),
    )
}

/// egui appends [`OutputCommand`]s across passes. A click is the suffix when
/// the previous commands are still in front; otherwise the frame replaced them.
fn commands_since<'a>(
    previous: &[OutputCommand],
    harness: &'a Harness<'_, ()>,
) -> &'a [OutputCommand] {
    let commands = &harness.output().platform_output.commands;
    commands.trim_prefix(previous)
}

fn opened_url<'a>(commands: &'a [OutputCommand], url: &str) -> Option<&'a str> {
    commands.iter().find_map(|command| match command {
        OutputCommand::OpenUrl(open) if open.url == url => Some(open.url.as_str()),
        _ => None,
    })
}

/// Typing only edits the draft: no keychain or network task starts and
/// nothing is stored.
fn type_fake_token(harness: &mut Harness<'_, ()>, github: &RefCell<GitHubAuth>) {
    password_field(harness).click();
    harness.step();
    password_field(harness).type_text(FAKE_TOKEN);
    harness.step();
    let auth = github.borrow();
    assert_eq!(auth.draft, FAKE_TOKEN, "the field did not take the token");
    assert!(!auth.busy(), "typing started a keychain or network task");
    assert!(!auth.has_token(), "typing stored a token");
    assert_eq!(auth.stored(), Stored::None);
    assert!(auth.notice().is_none(), "typing produced a notice");
}

fn assert_no_token_material(text: &str) {
    for needle in ["?", "@", "ghp_", "github_pat_", FAKE_TOKEN] {
        assert!(!text.contains(needle), "{text:?} contains {needle}");
    }
}

#[test]
fn settings_hides_the_token_and_history_toggles_avatars() {
    let (mut harness, github, actions) = open_settings();
    // Only typing here: Save is tested by
    // `a_saved_token_cannot_be_undone_back_into_the_field`, and the buttons by
    // `the_github_buttons_follow_the_field_the_token_and_the_running_task`.
    click_label(&mut harness, "GitHub Auth");
    assert!(
        harness.query_by_label_contains("Paste it here").is_some(),
        "GitHub Auth did not open\n{}",
        label_dump(&harness)
    );
    assert!(
        harness.query_by_label("Use GH_TOKEN").is_none(),
        "Use GH_TOKEN without GH_TOKEN or GITHUB_TOKEN"
    );

    // The readable name is the requirement. egui exposes this hyperlink as a
    // label node rather than Role::Link.
    harness.get_by_label(TOKEN_LINK);
    for feature in POSSIBLE_LATER {
        assert!(
            harness.query_by_label_contains(feature).is_some(),
            "missing {feature}\n{}",
            label_dump(&harness)
        );
    }
    let bullets = harness
        .query_all_by(|node: &egui_kittest::kittest::AccessKitNode<'_>| {
            node.role() == Role::Label && node.value().is_some_and(|text| text.starts_with("– "))
        })
        .count();
    assert_eq!(bullets, 5, "possible-later items\n{}", label_dump(&harness));

    assert!(
        harness.query_by_role(Role::PasswordInput).is_some(),
        "token field is not a password input\n{}",
        label_dump(&harness)
    );
    type_fake_token(&mut harness, &github);
    let shown = password_display(&harness);
    assert_eq!(
        shown.chars().count(),
        FAKE_TOKEN.chars().count(),
        "password display {shown:?}"
    );
    assert!(
        shown.chars().all(|c| c == '\u{2022}'),
        "password display {shown:?}"
    );
    assert!(
        !tree_contains(&harness, FAKE_TOKEN),
        "token leaked into the accessibility tree\n{}",
        label_dump(&harness)
    );

    click_label(&mut harness, "History");
    assert!(
        !tree_contains(&harness, FAKE_TOKEN),
        "token leaked on the History page\n{}",
        label_dump(&harness)
    );
    {
        let checkbox = harness.get_by_role_and_label(Role::CheckBox, AVATAR_CHECKBOX);
        assert_eq!(checkbox.accesskit_node().toggled(), Some(Toggled::True));
        checkbox.click();
    }
    harness.step();
    assert_exact(&actions.borrow(), &["SetAuthorAvatars(false)"]);
}

/// Ctrl+Z after Save must not bring the token back from egui's undo history.
/// With an unreadable settings file the token stays in this session, so Save
/// never reaches the keychain.
#[test]
fn a_saved_token_cannot_be_undone_back_into_the_field() {
    let (mut harness, github, _actions) = open_settings_with(
        AboutInfo::current("2.43.0"),
        false,
        offline_auth(),
        None,
        None,
        ApiStatus::default(),
    );
    click_label(&mut harness, "GitHub Auth");
    password_field(&harness).click();
    harness.step();
    password_field(&harness).type_text(FAKE_TOKEN);
    // egui keeps an undo point once the text has been still for a second.
    harness.run_steps(8);
    let capacity = github.borrow().draft.capacity();
    click_label(&mut harness, "Save");
    // The field stays disabled until the save task has finished.
    for _ in 0..500 {
        if !github.borrow().busy() {
            break;
        }
        thread::sleep(Duration::from_millis(10));
        harness.step();
    }
    password_field(&harness).click();
    harness.step();
    harness.key_press_modifiers(egui::Modifiers::COMMAND, egui::Key::Z);
    harness.run_steps(2);
    let auth = github.borrow();
    let unsaved = Stored::Session { older: false };
    assert_eq!(auth.stored(), unsaved, "{:?}", auth.notice());
    assert_eq!(auth.draft, "", "undo brought the saved token back");
    assert!(
        auth.draft.capacity() >= capacity,
        "the allocation was freed with the token still in it"
    );
}

#[cfg(unix)]
const GITHUB_BUTTONS: [&str; 5] = [
    "Save",
    "Import from GitHub CLI",
    "Use GH_TOKEN",
    "Verify",
    "Remove token",
];

#[cfg(unix)]
/// Whether each of [`GITHUB_BUTTONS`] is enabled.
fn github_buttons(harness: &Harness<'_, ()>) -> [bool; 5] {
    GITHUB_BUTTONS.map(|label| !harness.get_by_label(label).accesskit_node().is_disabled())
}

/// Waits for the keychain or GitHub CLI task, stepping the frames that collect it.
fn finish_github_task(harness: &mut Harness<'_, ()>, github: &RefCell<GitHubAuth>) {
    for _ in 0..500 {
        if !github.borrow().busy() {
            return;
        }
        thread::sleep(Duration::from_millis(10));
        harness.step();
    }
    panic!("the GitHub task did not finish");
}

/// A keychain that fails may still hold a token: the page says so, and Remove
/// can be pressed, again after a delete that failed.
#[test]
fn a_keychain_that_fails_leaves_the_token_to_be_removed() {
    let locked = || TokenError::Locked("locked".to_owned());
    // (case, the keychain's answer to a read, the status line)
    let cases = [
        (
            "the read failed",
            Err(locked()),
            "A token is saved, but the keychain has not given it yet.",
        ),
        (
            "the read worked",
            Ok(Some(FAKE_TOKEN)),
            "Token saved in the system keychain.",
        ),
    ];
    for (case, read, status) in cases {
        let keychain = super::github_auth::tests::keychain_that_answers(read, Err(locked()));
        let mut auth = GitHubAuth::new(std::sync::Arc::new(Offline), |_| None, keychain);
        auth.load(&egui::Context::default());
        let (mut harness, github, _actions) = open_settings_with(
            AboutInfo::current("2.43.0"),
            true,
            auth,
            None,
            None,
            ApiStatus::default(),
        );
        click_label(&mut harness, "GitHub Auth");
        for press in 0..2 {
            finish_github_task(&mut harness, &github);
            harness.run_steps(2);
            if press == 0 {
                assert!(
                    harness.query_by_label(status).is_some(),
                    "{case:?}\n{}",
                    label_dump(&harness)
                );
            }
            for button in ["Verify", "Remove token"] {
                // A removed token leaves nothing to verify.
                let on = button == "Remove token" || press == 0;
                assert_eq!(
                    !harness.get_by_label(button).accesskit_node().is_disabled(),
                    on,
                    "{case:?}: {button} after {press} presses"
                );
            }
            click_label(&mut harness, "Remove token");
        }
    }
}

/// Import runs the first `gh` on the `PATH` it is given, and the `Use GH_TOKEN`
/// button reads the environment it is given, never the process's. While a task runs no
/// button starts another, and leaving the field does not save. The settings
/// file is unreadable, so Save keeps the token for this session and never
/// reaches the keychain.
#[cfg(unix)]
#[test]
fn the_github_buttons_follow_the_field_the_token_and_the_running_task() {
    type Step = fn(&mut Harness<'static, ()>, &RefCell<GitHubAuth>);
    const FROM_ENV: &str = "ghp_fromtheenvironmentvalueXXXXXXXXXXXXX";
    const FROM_GH: &str = "ghp_fromgithubclivalueXXXXXXXXXXXXXXXXXX";
    let bin = tempfile::TempDir::new().expect("bin");
    // gh answers once the test opens the gate, so the import is still running
    // while the buttons are read.
    let gate = bin.path().join("gate");
    let gh = bin.path().join("gh");
    crate::ui::test_support::harness::write_executable(
        &gh,
        &format!(
            "#!/bin/sh\nwhile [ ! -e '{}' ]; do sleep 0.01; done\nprintf {FROM_GH}\n",
            gate.display()
        ),
    );
    let path = bin.path().as_os_str().to_owned();
    let auth = GitHubAuth::new(
        std::sync::Arc::new(Offline),
        move |name| match name {
            "PATH" => Some(path.clone()),
            "GH_TOKEN" => Some(FROM_ENV.into()),
            _ => None,
        },
        super::github_auth::tests::memory_keychain(),
    );
    let (mut harness, github, _actions) = open_settings_with(
        AboutInfo::current("2.43.0"),
        false,
        auth,
        None,
        None,
        ApiStatus::default(),
    );
    click_label(&mut harness, "GitHub Auth");
    // (case, what the user does, a token in use, GITHUB_BUTTONS enabled)
    let steps: [(&str, Step, bool, [bool; 5]); 5] = [
        (
            "empty field",
            |_, _| {},
            false,
            [false, true, true, false, false],
        ),
        (
            "filled from GH_TOKEN",
            |harness, _| {
                click_label(harness, "Use GH_TOKEN");
                // The page reads the field and the task before the buttons
                // that change them, so it shows the change a frame later.
                harness.step();
            },
            false,
            [true, true, true, false, false],
        ),
        (
            "left the field with Tab",
            |harness, _| {
                password_field(harness).click();
                harness.step();
                harness.key_press(egui::Key::Tab);
                harness.run_steps(2);
            },
            false,
            [true, true, true, false, false],
        ),
        (
            "saved with Enter",
            |harness, github| {
                password_field(harness).click();
                harness.step();
                harness.key_press(egui::Key::Enter);
                harness.step();
                finish_github_task(harness, github);
            },
            true,
            [false, true, true, true, true],
        ),
        (
            "importing",
            |harness, _| {
                click_label(harness, "Import from GitHub CLI");
                harness.step();
            },
            true,
            [false; 5],
        ),
    ];
    for (case, step, has_token, enabled) in steps {
        step(&mut harness, &github);
        assert_eq!(
            github.borrow().has_token(),
            has_token,
            "{case:?}: {:?}",
            github.borrow().notice()
        );
        assert_eq!(
            github_buttons(&harness),
            enabled,
            "{case:?}: {GITHUB_BUTTONS:?}"
        );
    }
    assert!(
        github.borrow().draft.is_empty(),
        "Save left the token in the field"
    );
    std::fs::write(&gate, "").expect("gate");
    finish_github_task(&mut harness, &github);
    let auth = github.borrow();
    // Compared without printing: a draft from the real gh would be a real token.
    assert!(
        auth.draft == FROM_GH,
        "Import did not run the gh on the given PATH: {:?}",
        auth.notice()
    );
    assert_eq!(
        auth.notice(),
        Some(&super::github_auth::Notice::Info(
            "Filled from GitHub CLI. Press Save to keep it.".to_owned()
        ))
    );
}

#[test]
fn about_shows_the_commit_and_a_repository_url_without_a_token() {
    // Fixed strings. AboutInfo::current would embed the real build commit.
    const COMMIT: &str = "0123456789abcdef0123456789abcdef01234567";
    let version = env!("CARGO_PKG_VERSION");
    let version_date = "2026-10-24";
    let license = env!("CARGO_PKG_LICENSE");
    let git_version = "2.43.0";
    let repository = env!("CARGO_PKG_REPOSITORY");
    let releases = format!("{repository}/releases");

    let (mut harness, github, _actions) = open_settings_with(
        AboutInfo {
            version: version.to_owned(),
            version_date: version_date.to_owned(),
            commit: COMMIT.to_owned(),
            license: license.to_owned(),
            description: env!("CARGO_PKG_DESCRIPTION").to_owned(),
            repository: repository.to_owned(),
            git_version: git_version.to_owned(),
        },
        true,
        offline_auth(),
        None,
        None,
        ApiStatus::default(),
    );

    click_label(&mut harness, "GitHub Auth");
    assert!(
        harness.query_by_label_contains("Paste it here").is_some(),
        "GitHub Auth did not open\n{}",
        label_dump(&harness)
    );
    type_fake_token(&mut harness, &github);

    click_label(&mut harness, "About");
    assert_eq!(
        github.borrow().draft,
        FAKE_TOKEN,
        "leaving GitHub Auth dropped the typed token"
    );

    let mut tops = Vec::new();
    for label in ["Terminal", "History", "GitHub Auth", "About"] {
        tops.push(harness.get_by_label(label).rect().top());
    }
    let about_top = tops[3];
    assert!(
        tops[..3].iter().all(|top| about_top > *top),
        "About top {about_top}, nav tops {tops:?}"
    );

    for label in [
        version,
        version_date,
        COMMIT,
        license,
        git_version,
        repository,
    ] {
        harness.get_by_label(label);
    }

    let previous = harness.output().platform_output.commands.clone();
    click_label(&mut harness, repository);
    let fresh = commands_since(&previous, &harness);
    let opened = opened_url(fresh, repository).unwrap_or_else(|| {
        panic!(
            "no OpenUrl for the repository\nfresh: {fresh:?}\nall: {:?}",
            harness.output().platform_output.commands
        )
    });
    assert_no_token_material(opened);

    let previous = harness.output().platform_output.commands.clone();
    click_label(&mut harness, &releases);
    let fresh = commands_since(&previous, &harness);
    let opened = opened_url(fresh, &releases).unwrap_or_else(|| {
        panic!(
            "no new OpenUrl for releases\nfresh: {fresh:?}\nall: {:?}",
            harness.output().platform_output.commands
        )
    });
    assert_no_token_material(opened);

    assert!(
        !tree_contains(&harness, FAKE_TOKEN),
        "token leaked on the About page\n{}",
        label_dump(&harness)
    );

    let previous = harness.output().platform_output.commands.clone();
    click_label(&mut harness, "Copy version info");
    let fresh = commands_since(&previous, &harness);
    let copied = fresh.iter().find_map(|command| match command {
        OutputCommand::CopyText(text)
            if text.contains(version)
                && text.contains(COMMIT)
                && text.contains("https://github.com/don-linux/Cthulhu-Git") =>
        {
            Some(text.as_str())
        }
        _ => None,
    });
    let copied = copied
        .unwrap_or_else(|| panic!("CopyText missing version, commit, or repository\n{fresh:?}"));
    assert_no_token_material(copied);
}

#[test]
fn appearance_and_terminal_offer_different_bundled_faces() {
    let repo = tempfile::TempDir::new().expect("repo");
    let (mut harness, _github, actions) = open_settings_with(
        AboutInfo::current("2.43.0"),
        true,
        offline_auth(),
        Some(repo.path().to_owned()),
        None,
        ApiStatus::default(),
    );
    open_typefaces(&mut harness);
    assert_eq!(
        listed_faces(&harness),
        [
            "Ubuntu Sans",
            "Cascadia Code NF",
            "Ubuntu",
            "Ubuntu Mono",
            "IBM Plex Sans",
            "Obel Mono",
            "Aspekta",
            "Inter",
        ]
    );

    click_face(&mut harness, "Inter");
    assert_exact(&actions.borrow(), &["SetUiFont(Some(\"inter\"))"]);

    click_label(&mut harness, "Terminal");
    assert!(
        !painted_fonts(&harness, PREVIEW_EXITED).is_empty(),
        "no shell preview with a repository open"
    );
    open_typefaces(&mut harness);
    assert_eq!(
        listed_faces(&harness),
        [
            "Hack",
            "OpenMono Nerd",
            "Meslo LGS NF",
            "Obel Mono",
            "Departure Mono",
        ]
    );

    click_face(&mut harness, "Departure Mono");
    assert_exact(
        &actions.borrow(),
        &["SetTerminalFont(Some(\"departure-mono\"))"],
    );
}

fn open_font_settings(
    ui_font: Option<String>,
    terminal_font: Option<String>,
) -> (Harness<'static, ()>, Rc<RefCell<Vec<Action>>>, FontChoice) {
    let chosen = Rc::new(RefCell::new((ui_font, terminal_font)));
    let (mut harness, _github, actions) = open_settings_with(
        AboutInfo::current("2.43.0"),
        true,
        offline_auth(),
        None,
        Some(Rc::clone(&chosen)),
        ApiStatus::default(),
    );
    // The builder already ran the pass that queues the faces.
    harness.step();
    (harness, actions, chosen)
}

/// Scrolls to a face of the open list and clicks it.
fn click_face(harness: &mut Harness<'_, ()>, name: &str) {
    settings_button(harness, name).scroll_to_me();
    harness.run_steps(2);
    settings_button(harness, name).click();
    harness.step();
}

/// The list of typefaces opens from the page's button, in the middle of the
/// window and with the face in use in view. Choosing one, Close, Escape and a
/// click outside each close it, and only choosing another face stores it.
#[test]
fn the_typeface_list_opens_over_the_window_and_closes() {
    const LOW: egui::Vec2 = egui::Vec2::new(1100.0, 420.0);
    type Leave = fn(&mut Harness<'_, ()>);
    // (case, how the list is left, what that stores)
    let cases: [(&str, Leave, &[&str]); 5] = [
        (
            "another face",
            |harness| click_face(harness, "Aspekta"),
            &["SetUiFont(Some(\"aspekta\"))"],
        ),
        (
            "the face in use",
            |harness| click_face(harness, "Inter"),
            &[],
        ),
        ("Close", |harness| click_label(harness, "Close"), &[]),
        (
            "Escape",
            |harness| {
                harness.key_press(egui::Key::Escape);
                harness.step();
            },
            &[],
        ),
        (
            "a click outside",
            |harness| {
                let outside = egui::pos2(20.0, LOW.y - 20.0);
                harness.hover_at(outside);
                harness.step();
                for pressed in [true, false] {
                    press(harness, outside, egui::PointerButton::Primary, pressed);
                }
                harness.step();
            },
            &[],
        ),
    ];
    for (case, leave, stored) in cases {
        let (mut harness, actions, _chosen) = open_font_settings(Some("inter".to_owned()), None);
        harness.set_size(LOW);
        harness.step();
        assert!(
            listed_faces(&harness).is_empty(),
            "{case:?}: open before the click"
        );
        // Twice: the list scrolls to the face in use each time it opens.
        for opening in ["first", "second"] {
            let case = (case, opening);
            open_typefaces(&mut harness);
            assert!(
                is_marked(&harness, "Inter"),
                "{case:?}: Inter is not marked"
            );
            let above = harness.get_by_label("Every face here is bundled with the app.");
            let window = harness.ctx.content_rect();
            let row = settings_button(&harness, "Inter").rect();
            assert!(
                (row.center().x - window.center().x).abs() < 20.0,
                "{case:?}: {row:?} is not in the middle of {window:?}"
            );
            assert!(
                above.rect().bottom() <= row.top() && row.bottom() <= window.bottom(),
                "{case:?}: the face in use is out of view at {row:?} in {window:?}"
            );
            leave(&mut harness);
            assert_exact(&actions.borrow(), stored);
            harness.run_steps(2);
            assert!(listed_faces(&harness).is_empty(), "{case:?}: still open");
        }
    }
}

/// The pages of Settings, as its side bar names them.
const PAGES: [&str; 6] = [
    "Appearance",
    "Terminal",
    "History",
    "Shortcuts",
    "GitHub Auth",
    "About",
];

/// kittest panics on a glyph no loaded face has. Each interface face draws
/// every settings page and both lists of typefaces.
#[test]
fn every_interface_face_draws_every_settings_page() {
    for face in super::fonts::UI_FACES {
        let (mut harness, _, _) = open_font_settings(Some(face.id.to_owned()), None);
        for page in PAGES {
            settings_button(&harness, page).click();
            harness.run_steps(2);
            if ["Appearance", "Terminal"].contains(&page) {
                open_typefaces(&mut harness);
                click_label(&mut harness, "Close");
            }
        }
    }
}

#[test]
fn obel_on_one_surface_does_not_change_the_other() {
    let (mut harness, actions, chosen) =
        open_font_settings(Some("ubuntu-sans".to_owned()), Some("builtin".to_owned()));
    open_typefaces(&mut harness);
    click_face(&mut harness, "Obel Mono");
    assert_exact(&actions.borrow(), &["SetUiFont(Some(\"obel-mono\"))"]);
    chosen.borrow_mut().0 = Some("obel-mono".to_owned());
    harness.step();
    settings_button(&harness, "Interface typeface: Obel Mono");

    click_label(&mut harness, "Terminal");
    assert!(
        actions
            .borrow()
            .iter()
            .all(|action| !matches!(action, Action::SetUiFont(_))),
        "opening Terminal changed the interface face: {:?}",
        describe_actions(&actions.borrow())
    );
    settings_button(&harness, "Terminal typeface: Hack");
    open_typefaces(&mut harness);
    click_face(&mut harness, "Obel Mono");
    assert_exact(&actions.borrow(), &["SetTerminalFont(Some(\"obel-mono\"))"]);
    assert_eq!(chosen.borrow().0.as_deref(), Some("obel-mono"));
}

/// The one button named `name`: a page in the side bar, or a face in the open
/// list.
fn settings_button<'a>(harness: &'a Harness<'_, ()>, name: &str) -> egui_kittest::Node<'a> {
    let mut found = buttons_labeled(harness, name);
    assert_eq!(
        found.len(),
        1,
        "buttons named {name:?}\n{}",
        label_dump(harness)
    );
    found.remove(0)
}

fn is_marked(harness: &Harness<'_, ()>, name: &str) -> bool {
    settings_button(harness, name).accesskit_node().toggled() == Some(Toggled::True)
}

/// Each page marks its own button in the side bar, and draws its header and
/// what it says.
#[test]
fn each_settings_page_marks_its_button_and_draws_its_text() {
    let (mut harness, _github, _actions) = open_settings_with(
        AboutInfo::current("2.43.0"),
        true,
        offline_auth(),
        None,
        None,
        ApiStatus {
            token_rejected: true,
            ..ApiStatus::default()
        },
    );
    // (case: the page, text it draws)
    let cases: [(&str, &[&str]); 6] = [
        (
            "Terminal",
            &["Typeface for the terminal only. OpenMono Nerd is the default."],
        ),
        (
            "History",
            &["Author pictures and the width of the history columns."],
        ),
        ("Shortcuts", &["They work anywhere in the window."]),
        (
            "GitHub Auth",
            &[
                "Optional. Without a token, public repositories still show avatars.",
                "No token. Public repositories only.",
                "GitHub rejected the token; requests continue without it.",
            ],
        ),
        ("About", &["Copy version info"]),
        (
            "Appearance",
            &[
                "The startup animation and the typeface of the interface.",
                "Commit hashes keep the built-in monospace.",
            ],
        ),
    ];
    for (case, texts) in cases {
        settings_button(&harness, case).click();
        // The side bar is drawn before the click changes the page.
        harness.run_steps(2);
        let marked: Vec<&str> = PAGES
            .into_iter()
            .filter(|page| is_marked(&harness, page))
            .collect();
        assert_eq!(marked, [case], "{case:?}");
        for text in texts {
            assert!(
                harness.query_by_label(text).is_some(),
                "{case:?}: no {text:?}\n{}",
                label_dump(&harness)
            );
        }
    }
}

/// The Terminal page names the saved face, its list marks that one and no
/// other, and it warns only about a face that is not bundled. Choosing the default face stores no id, the
/// same as never having chosen.
#[test]
fn the_terminal_page_marks_the_saved_face_and_stores_no_id_for_the_default() {
    const CLEARED: &str = "SetTerminalFont(None)";
    // (case, the saved terminal font, the row marked, what choosing the
    // default face stores)
    let cases = [
        ("nothing saved", None, "OpenMono Nerd", "[]"),
        ("built-in", Some("builtin"), "Hack", CLEARED),
        ("built-in in capitals", Some("BUILTIN"), "Hack", CLEARED),
        (
            "another bundled face",
            Some("obel-mono"),
            "Obel Mono",
            CLEARED,
        ),
    ];
    let rows: Vec<&str> = std::iter::once("Hack")
        .chain(super::fonts::TERMINAL_FACES.iter().map(|face| face.name))
        .collect();
    for (case, saved, expected, stored) in cases {
        let (mut harness, actions, _chosen) = open_font_settings(None, saved.map(str::to_owned));
        click_label(&mut harness, "Terminal");
        harness.step();
        settings_button(&harness, &format!("Terminal typeface: {expected}"));
        open_typefaces(&mut harness);
        let marked: Vec<&str> = rows
            .iter()
            .copied()
            .filter(|row| is_marked(&harness, row))
            .collect();
        assert_eq!(marked, [expected], "{case:?}");
        assert!(
            harness.query_by_label_contains("is not bundled").is_none(),
            "{case:?}: a bundled face is reported\n{}",
            label_dump(&harness)
        );
        click_face(&mut harness, "OpenMono Nerd");
        assert_eq!(describe_actions(&actions.borrow()), stored, "{case:?}");
    }
}

#[test]
fn unknown_font_name_is_reported_and_does_not_pick_a_bundled_id() {
    let (mut harness, actions, chosen) = open_font_settings(
        Some("JetBrains Mono".to_owned()),
        Some("Fira Code".to_owned()),
    );
    assert!(
        actions.borrow().is_empty(),
        "opening Appearance rewrote the font: {:?}",
        describe_actions(&actions.borrow())
    );
    harness.get_by_label("\"JetBrains Mono\" is not bundled. The interface is using Ubuntu Sans.");
    settings_button(&harness, "Interface typeface: Ubuntu Sans");

    click_label(&mut harness, "Terminal");
    assert!(
        actions.borrow().is_empty(),
        "opening Terminal rewrote the font: {:?}",
        describe_actions(&actions.borrow())
    );
    harness.get_by_label("\"Fira Code\" is not bundled. The terminal is using OpenMono Nerd.");
    settings_button(&harness, "Terminal typeface: OpenMono Nerd");
    assert_eq!(chosen.borrow().0.as_deref(), Some("JetBrains Mono"));
    assert_eq!(chosen.borrow().1.as_deref(), Some("Fira Code"));
}

#[test]
fn about_puts_the_copyright_opposite_copy_version_info() {
    let (mut harness, _github, _actions) = open_settings();
    click_label(&mut harness, "About");
    let title = harness.get_by_label("Cthulhu Git").rect();
    let logo = harness.get_by_label("Cthulhu Git logo").rect();
    let subtitle = harness.get_by_label(env!("CARGO_PKG_DESCRIPTION")).rect();
    assert!(
        logo.top() > title.bottom() && subtitle.top() > logo.bottom(),
        "logo should sit between the title and the description ({title:?}, {logo:?}, {subtitle:?})"
    );
    // Sizes are compared with each other, never with fixed pixels.
    let notice = harness.get_by_label("© 2026 Don Linux").rect();
    let copy = harness.get_by_label("Copy version info").rect();
    let releases = format!("{}/releases", env!("CARGO_PKG_REPOSITORY"));
    let link = harness.get_by_label(&releases).rect();
    let below_link = notice.top() - link.bottom();
    assert!(
        below_link > 0.0 && below_link < copy.height(),
        "the copyright should follow the links, not the bottom of a stretched card ({notice:?}, {link:?})"
    );
    assert!(
        notice.y_range().contains(copy.center().y)
            && notice.left() < link.left()
            && copy.right() > link.right(),
        "copyright {notice:?} and copy {copy:?} should share a row at opposite ends of the links {link:?}"
    );
}

/// Its directory does not exist, so the card shows loading or git's error.
fn hover_repo() -> OpenedRepo {
    let oid = "ab".repeat(20);
    let commits = [GraphCommit {
        oid: oid.clone(),
        summary: HOVER_SUMMARY.to_owned(),
        parents: Vec::new(),
        author: Person::new(HOVER_AUTHOR, "ada@miskatonic.test"),
        co_authors: vec![Person::new(HOVER_COAUTHOR, "west@arkham.test")],
    }];
    let tips = [GraphTip {
        name: "main".to_owned(),
        oid,
        color: 0,
        principal: true,
        current: true,
    }];
    let mut repo = opened_graph("missing-repo", layout_graph(&commits, &tips));
    repo.info.root = PathBuf::from("/cthulhu-network-missing/repo");
    repo
}

/// Rests the pointer on the leftmost cell named `label` long enough for a
/// card to open.
fn hover_leftmost(harness: &mut Harness<'_, ()>, label: &str, what: &str) {
    {
        let cell = harness
            .query_all_by_label(label)
            .min_by(|left, right| left.rect().left().total_cmp(&right.rect().left()))
            .unwrap_or_else(|| panic!("{what} cell missing\n{}", label_dump(harness)));
        cell.hover();
    }
    harness.run_steps(60);
}

fn hover_is_loading_or_error(text: &str) -> bool {
    text.contains("Loading…")
        || text.contains("Could not run git")
        || text.contains("Git was not found")
        || text.contains("is not a directory")
        || text.contains("is not inside a Git repository")
        || text.contains("No such file")
        || text.contains("failed (")
}

#[test]
fn history_hover_card_names_the_author_and_coauthor() {
    let mut repo = hover_repo();
    assert_eq!(repo.graph.rows.len(), 1);
    assert_eq!(repo.graph.rows[0].summary, HOVER_SUMMARY);
    assert_eq!(repo.graph.rows[0].author.name, HOVER_AUTHOR);
    assert_eq!(repo.graph.rows[0].co_authors.len(), 1);
    assert_eq!(repo.graph.rows[0].co_authors[0].name, HOVER_COAUTHOR);

    let mut harness = Harness::builder()
        .with_size(egui::Vec2::new(1500.0, 640.0))
        .with_pixels_per_point(1.0)
        .build_ui(move |ui| {
            theme::apply(ui.ctx(), theme::DEFAULT_THEME);
            let _ = show_repo(ui, &mut repo, false, false, false);
        });

    let author_label = format!("{HOVER_AUTHOR}, {HOVER_COAUTHOR}");
    hover_leftmost(&mut harness, HOVER_SUMMARY, "message");

    let message_hover = label_dump(&harness);
    assert!(
        !message_hover.contains("Co-author") && !message_hover.contains("Loading…"),
        "message hover opened the card\n{message_hover}"
    );

    hover_leftmost(&mut harness, &author_label, "author");

    // The read fails as soon as git starts: the folder does not exist. The
    // card trades its loading line for git's error.
    let mut text = label_dump(&harness);
    for _ in 0..50 {
        if !text.contains("Loading…") {
            break;
        }
        thread::sleep(Duration::from_millis(100));
        harness.run_steps(2);
        text = label_dump(&harness);
    }
    assert!(text.contains(HOVER_AUTHOR), "{text}");
    assert!(text.contains(HOVER_COAUTHOR), "{text}");
    assert!(text.contains("Co-author"), "{text}");
    assert!(
        hover_is_loading_or_error(&text) && !text.contains("Loading…"),
        "card did not show git's error\n{text}"
    );
    let hash_fonts = painted_fonts(&harness, &"ab".repeat(20));
    assert!(
        !hash_fonts.is_empty()
            && hash_fonts
                .iter()
                .all(|font| font.family == egui::FontFamily::Monospace),
        "the card's hash is not monospace: {hash_fonts:?}"
    );
}

/// The fonts of every painted text that reads exactly `exact`.
fn painted_fonts(harness: &Harness<'_>, exact: &str) -> Vec<egui::FontId> {
    fn walk(shape: &egui::Shape, exact: &str, found: &mut Vec<egui::FontId>) {
        match shape {
            egui::Shape::Text(text) if text.galley.text() == exact => found.extend(
                text.galley
                    .job
                    .sections
                    .iter()
                    .map(|section| section.format.font_id.clone()),
            ),
            egui::Shape::Vec(shapes) => shapes.iter().for_each(|shape| walk(shape, exact, found)),
            _ => {}
        }
    }
    let mut found = Vec::new();
    for clipped in &harness.output().shapes {
        walk(&clipped.shape, exact, &mut found);
    }
    found
}
