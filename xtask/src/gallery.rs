//! `cargo xtask gallery [--check]`: the screenshot gallery for newcomers in `docs/gallery/`,
//! taken from the demo build for the screens listed in `docs/gallery/screens.toml`.

use std::collections::BTreeSet;
use std::io::ErrorKind;
use std::path::Path;

use serde::Deserialize;

use crate::failure::Failure;
use crate::util::{cmd, has_ext, read, root, run as run_cmd, say, write_atomic};
use crate::{gallery_check, shots};

/// Gate name in messages.
pub(crate) const GATE: &str = "gallery";
/// Folder of the gallery, from the root.
pub(crate) const DIR: &str = "docs/gallery";
/// Largest total size of the gallery's images, in bytes.
pub(crate) const BUDGET: u64 = 4 * 1024 * 1024;

/// One screen of the gallery.
#[derive(Deserialize)]
pub(crate) struct Screen {
    /// Shot name in `crates/ui/shots.toml`.
    pub(crate) shot: String,
    area: String,
    caption: String,
    /// Files and folders whose changes make the image stale.
    pub(crate) sources: Vec<String>,
}

#[derive(Deserialize)]
struct Screens {
    screen: Vec<Screen>,
}

/// The curated screens, in gallery order.
pub(crate) fn screens() -> Result<Vec<Screen>, Failure> {
    let text = read(GATE, &format!("{DIR}/screens.toml"))?;
    let parsed: Screens = toml::from_str(&text)
        .map_err(|error| Failure::new(GATE, &format!("screens.toml: {error}")))?;
    Ok(parsed.screen)
}

/// The image of a shot, from the root.
pub(crate) fn image(shot: &str) -> String {
    format!("{DIR}/{shot}.webp")
}

/// The gallery's images on disk, as file names.
pub(crate) fn images_on_disk() -> Result<BTreeSet<String>, Failure> {
    let entries = std::fs::read_dir(root().join(DIR))
        .map_err(|error| Failure::new(GATE, &format!("cannot list {DIR}: {error}")))?;
    Ok(entries
        .flatten()
        .filter_map(|entry| entry.file_name().into_string().ok())
        .filter(|name| has_ext(name, "webp"))
        .collect())
}

/// Total size of the gallery's images, in bytes.
pub(crate) fn total_size() -> Result<u64, Failure> {
    let dir = root().join(DIR);
    Ok(images_on_disk()?
        .iter()
        .filter_map(|name| std::fs::metadata(dir.join(name)).ok())
        .map(|meta| meta.len())
        .sum())
}

/// Megabytes, for messages.
pub(crate) fn megabytes(bytes: u64) -> String {
    let tenths = bytes.saturating_mul(10) / (1024 * 1024);
    format!("{}.{} MB", tenths / 10, tenths % 10)
}

fn require_cwebp() -> Result<(), Failure> {
    match cmd("cwebp", &["-version"]).output() {
        Ok(_) => Ok(()),
        Err(error) if error.kind() == ErrorKind::NotFound => Err(Failure::new(
            GATE,
            "`cwebp` not found: install libwebp's tools (`webp` or `libwebp-tools` package)",
        )),
        Err(error) => Err(Failure::new(
            GATE,
            &format!("cannot start `cwebp`: {error}"),
        )),
    }
}

fn compress(png: &str, viewport: &str, out: &Path) -> Result<(), Failure> {
    let width = if viewport == "phone" { "540" } else { "1280" };
    let out_arg = out.display().to_string();
    let args = [
        "-quiet", "-q", "78", "-m", "6", "-resize", width, "0", png, "-o", &out_arg,
    ];
    run_cmd(GATE, &mut cmd("cwebp", &args))
}

fn remove_unlisted(listed: &BTreeSet<String>) -> Result<(), Failure> {
    for name in images_on_disk()?.difference(listed) {
        std::fs::remove_file(root().join(DIR).join(name))
            .map_err(|error| Failure::new(GATE, &format!("cannot remove {name}: {error}")))?;
        say(&format!("- removed {name}, no longer listed"));
    }
    Ok(())
}

fn readme(screens: &[Screen], phones: &BTreeSet<String>) -> String {
    let mut parts = vec![String::from(concat!(
        "<!-- Written by `cargo xtask gallery` from screens.toml: edit captions there. -->\n",
        "# Screenshot gallery\n\n",
        "What Writer Aid looks like, for newcomers. Every picture is taken by script\n",
        "(`cargo xtask gallery`) from the demo build, never drawn or edited by hand. The names,\n",
        "scenes and notes shown are the synthetic demo vault, not anyone's writing.\n\n",
        "Run `cargo xtask gallery` when the UI changes; `cargo xtask gallery --check` lists the\n",
        "pictures whose screen's code changed since they were taken. For every screen in every\n",
        "state, run `cargo xtask shots` (listed in [shots.toml](../../crates/ui/shots.toml)).\n",
    ))];
    let mut area = "";
    for screen in screens {
        if screen.area != area {
            area = &screen.area;
            parts.push(format!("\n## {area}\n"));
        }
        let width = if phones.contains(&screen.shot) {
            300
        } else {
            720
        };
        parts.push(format!(
            "\n<img src=\"{}.webp\" alt=\"{}\" width=\"{width}\">\n\n{}\n",
            screen.shot,
            screen.caption.replace('"', "&quot;"),
            screen.caption
        ));
    }
    parts.concat()
}

fn generate() -> Result<(), Failure> {
    let screens = screens()?;
    require_cwebp()?;
    let wanted: BTreeSet<&str> = screens.iter().map(|screen| screen.shot.as_str()).collect();
    let taken = shots::take(&|name| wanted.contains(name))?;
    if let Some(missing) = wanted
        .iter()
        .find(|name| !taken.iter().any(|(shot, _)| shot.name == **name))
    {
        return Err(Failure::new(
            GATE,
            &format!("`{missing}` is not in shots.toml"),
        ));
    }
    let mut phones = BTreeSet::new();
    for (shot, png) in &taken {
        compress(png, &shot.viewport, &root().join(image(&shot.name)))?;
        if shot.viewport == "phone" {
            phones.insert(shot.name.clone());
        }
    }
    let listed = wanted.iter().map(|name| format!("{name}.webp")).collect();
    remove_unlisted(&listed)?;
    gallery_check::record(&screens)?;
    write_atomic(
        &root().join(DIR).join("README.md"),
        readme(&screens, &phones).as_bytes(),
    )
    .map_err(|error| Failure::new(GATE, &format!("cannot write README.md: {error}")))?;
    let total = total_size()?;
    if total > BUDGET {
        return Err(Failure::new(
            GATE,
            &format!(
                "{} is over the {} budget: list fewer screens or lower the quality",
                megabytes(total),
                megabytes(BUDGET)
            ),
        ));
    }
    say(&format!(
        "✓ {} images, {} of {}",
        taken.len(),
        megabytes(total),
        megabytes(BUDGET)
    ));
    Ok(())
}

/// Runs the command.
pub(crate) fn run(args: &[String]) -> Result<(), Failure> {
    if args.iter().any(|arg| arg == "--check") {
        gallery_check::report()
    } else {
        generate()
    }
}
