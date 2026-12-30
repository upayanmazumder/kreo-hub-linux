//! Build tasks for kreo-hub-linux. Run them with `cargo xtask <task>`.

use std::fs;
use std::path::{Path, PathBuf};

use anyhow::Context;
use clap::{Parser, Subcommand};
use clap_complete::Shell;
use clap_mangen::roff::{Roff, bold, roman};

/// The binary that the completions complete.
const CLI: &str = "kreo-hub";

#[derive(Debug, Parser)]
#[command(name = "xtask", about = "Runs kreo-hub-linux build tasks")]
struct Args {
    #[command(subcommand)]
    task: Task,
}

#[derive(Debug, Subcommand)]
enum Task {
    /// Writes the man pages and the shell completions.
    DistAssets {
        /// The output directory.
        #[arg(long)]
        out: PathBuf,
    },
}

fn main() -> anyhow::Result<()> {
    match Args::parse().task {
        Task::DistAssets { out } => {
            for path in dist_assets(&out)? {
                println!("wrote {}", path.display());
            }
            Ok(())
        }
    }
}

/// A man page section that clap does not render, such as EXIT STATUS.
struct Extra {
    title: &'static str,
    items: &'static [(&'static str, &'static str)],
}

/// One man page: the command, the manual section and the extra sections.
struct Page {
    command: clap::Command,
    section: &'static str,
    extras: &'static [Extra],
}

/// The man pages in `docs/spec/install-layout.md`.
fn pages() -> [Page; 3] {
    [
        Page {
            command: kreo_hub::command(),
            section: "1",
            extras: &[
                Extra {
                    title: "EXIT STATUS",
                    items: &[
                        ("0", "Success."),
                        ("1", "Failure. This includes a daemon that is not running."),
                        ("2", "Invalid argument."),
                    ],
                },
                Extra {
                    title: "SEE ALSO",
                    items: &[("kreo-hubd(8), kreo-hub-settings(1)", "")],
                },
            ],
        },
        Page {
            command: daemon_command(),
            section: "8",
            extras: &[
                Extra {
                    title: "EXIT STATUS",
                    items: &[
                        (
                            "0",
                            "The daemon got SIGTERM or SIGINT, or the Hub exited with status 0.",
                        ),
                        ("1", "Failure. systemd restarts the service."),
                        ("78", "Kreo KB Hub is not installed. Run kreo-hub setup."),
                    ],
                },
                Extra {
                    title: "FILES",
                    items: &[
                        (
                            "$XDG_STATE_HOME/kreo-hub-linux/settings.toml",
                            "The saved settings. The fallback for $XDG_STATE_HOME is ~/.local/state.",
                        ),
                        (
                            "$XDG_DATA_HOME/kreo-hub-linux/prefix",
                            "The private Wine prefix of the Hub. The fallback for $XDG_DATA_HOME is ~/.local/share.",
                        ),
                    ],
                },
                Extra {
                    title: "SEE ALSO",
                    items: &[("kreo-hub(1), kreo-hub-settings(1)", "")],
                },
            ],
        },
        Page {
            command: settings_command(),
            section: "1",
            extras: &[Extra {
                title: "SEE ALSO",
                items: &[("kreo-hub(1), kreo-hubd(8)", "")],
            }],
        },
    ]
}

/// `kreo-hubd` takes no arguments. This command only describes it for the man page.
fn daemon_command() -> clap::Command {
    clap::Command::new("kreo-hubd")
        .version(env!("CARGO_PKG_VERSION"))
        .about("Run Kreo KB Hub under Wine and serve its D-Bus interface")
        .long_about(
            "kreo-hubd starts Kreo KB Hub under Wine and keeps its window hidden. \
             It owns dev.upayan.KreoHub1 on the session bus and shows a tray icon. \
             It applies the saved lighting or music mode. \
             It keeps music lighting working when the playback output changes or the keyboard sleeps.\n\n\
             The kreo-hub.service user unit starts kreo-hubd. Use kreo-hub to control it.",
        )
        .disable_help_flag(true)
        .disable_version_flag(true)
}

/// `kreo-hub-settings` takes no arguments. This command only describes it for the man page.
fn settings_command() -> clap::Command {
    clap::Command::new("kreo-hub-settings")
        .version(env!("CARGO_PKG_VERSION"))
        .about("Change the Kreo KB Hub lighting in a window")
        .long_about(
            "kreo-hub-settings opens one window with the keyboard lighting presets, \
             the music lighting options and buttons for the Hub editors. \
             It talks to kreo-hubd over D-Bus. A banner shows when the daemon is not running.",
        )
        .disable_help_flag(true)
        .disable_version_flag(true)
}

/// Renders a man page with clap_mangen and appends the extra sections.
fn render(page: &Page) -> anyhow::Result<Vec<u8>> {
    let name = page.command.get_name().to_owned();
    let man = clap_mangen::Man::new(page.command.clone()).section(page.section);
    let mut out = Vec::new();
    man.render_title(&mut out)
        .and_then(|()| man.render_name_section(&mut out))
        .and_then(|()| man.render_synopsis_section(&mut out))
        .and_then(|()| man.render_description_section(&mut out))
        .with_context(|| format!("cannot render the {name} man page"))?;
    if page.command.get_arguments().any(|arg| !arg.is_positional()) {
        man.render_options_section(&mut out)
            .with_context(|| format!("cannot render the {name} options"))?;
    }
    let mut roff = Roff::new();
    if page.command.has_subcommands() {
        commands_section(&mut roff, &page.command);
    }
    for extra in page.extras {
        roff.control("SH", [extra.title]);
        for (term, text) in extra.items {
            if text.is_empty() {
                roff.text([roman(*term)]);
            } else {
                roff.control("TP", [])
                    .text([roman(*term)])
                    .text([roman(*text)]);
            }
        }
    }
    roff.to_writer(&mut out)
        .with_context(|| format!("cannot render the {name} extra sections"))?;
    man.render_version_section(&mut out)
        .with_context(|| format!("cannot render the {name} version"))?;
    Ok(out)
}

/// Lists each subcommand with its arguments. The spec installs one page per binary, so the page
/// cannot point to a page per subcommand.
fn commands_section(roff: &mut Roff, command: &clap::Command) {
    let mut command = command.clone();
    command.build();
    roff.control("SH", ["COMMANDS"]);
    for sub in command
        .get_subcommands()
        .filter(|sub| sub.get_name() != "help")
    {
        let mut synopsis = vec![bold(sub.get_name().to_owned())];
        for arg in sub.get_arguments().filter(|arg| !is_builtin(arg)) {
            synopsis.push(roman(" ".to_owned()));
            synopsis.push(roman(usage(arg)));
        }
        roff.control("TP", []).text(synopsis);
        roff.text([roman(sentence(sub.get_about()))]);
        for arg in sub.get_arguments().filter(|arg| !is_builtin(arg)) {
            let mut line = format!("{}: {}", usage_name(arg), sentence(arg.get_help()));
            let values = arg
                .get_possible_values()
                .iter()
                .filter(|value| !value.is_hide_set())
                .map(|value| value.get_name().to_owned())
                .collect::<Vec<_>>();
            if takes_value(arg) && !values.is_empty() {
                line.push_str(&format!(" One of: {}.", values.join(", ")));
            }
            roff.control("br", []).text([roman(line)]);
        }
    }
}

/// Whether clap added the argument, such as `--help`.
fn is_builtin(arg: &clap::Arg) -> bool {
    matches!(arg.get_id().as_str(), "help" | "version")
}

/// The argument as it appears in the synopsis, such as `[--gain 0.5-2.0]` or `<SLUG|INDEX>`.
fn usage(arg: &clap::Arg) -> String {
    if arg.is_positional() {
        return usage_name(arg);
    }
    match value_name(arg) {
        Some(value) if takes_value(arg) => format!("[{} {value}]", usage_name(arg)),
        _ => format!("[{}]", usage_name(arg)),
    }
}

/// The flag such as `--gain`, or the value name of a positional argument such as `<SLUG|INDEX>`.
fn usage_name(arg: &clap::Arg) -> String {
    match arg.get_long() {
        Some(long) => format!("--{long}"),
        None => format!(
            "<{}>",
            value_name(arg).unwrap_or_else(|| arg.get_id().to_string().to_uppercase())
        ),
    }
}

fn takes_value(arg: &clap::Arg) -> bool {
    arg.get_num_args().is_some_and(|range| range.takes_values())
}

/// The help text as a sentence that ends with a period.
fn sentence(text: Option<&clap::builder::StyledStr>) -> String {
    let mut text = text.map(ToString::to_string).unwrap_or_default();
    if !text.is_empty() && !text.ends_with('.') {
        text.push('.');
    }
    text
}

fn value_name(arg: &clap::Arg) -> Option<String> {
    arg.get_value_names()
        .and_then(|names| names.first())
        .map(ToString::to_string)
}

/// Writes `man/` with the three man pages and `completions/` for bash, zsh and fish under `out`.
///
/// Returns the written files.
fn dist_assets(out: &Path) -> anyhow::Result<Vec<PathBuf>> {
    let mut written = Vec::new();

    let man_dir = out.join("man");
    fs::create_dir_all(&man_dir).with_context(|| format!("cannot create {}", man_dir.display()))?;
    for page in pages() {
        let path = man_dir.join(format!("{}.{}", page.command.get_name(), page.section));
        fs::write(&path, render(&page)?)
            .with_context(|| format!("cannot write {}", path.display()))?;
        written.push(path);
    }

    let completions = out.join("completions");
    fs::create_dir_all(&completions)
        .with_context(|| format!("cannot create {}", completions.display()))?;
    let mut command = kreo_hub::command();
    for shell in [Shell::Bash, Shell::Zsh, Shell::Fish] {
        let path = clap_complete::generate_to(shell, &mut command, CLI, &completions)
            .with_context(|| format!("cannot write the {shell} completions"))?;
        written.push(path);
    }
    Ok(written)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn writes_the_man_pages_and_completions() -> anyhow::Result<()> {
        let out = tempfile::tempdir()?;
        let written = dist_assets(out.path())?;
        let names = written
            .iter()
            .map(|path| path.strip_prefix(out.path()).map(Path::to_string_lossy))
            .collect::<Result<Vec<_>, _>>()?;
        assert_eq!(
            names,
            [
                "man/kreo-hub.1",
                "man/kreo-hubd.8",
                "man/kreo-hub-settings.1",
                "completions/kreo-hub.bash",
                "completions/_kreo-hub",
                "completions/kreo-hub.fish",
            ]
        );
        Ok(())
    }

    #[test]
    fn the_cli_page_lists_the_commands_and_exit_codes() -> anyhow::Result<()> {
        let out = tempfile::tempdir()?;
        dist_assets(out.path())?;
        let page = fs::read_to_string(out.path().join("man/kreo-hub.1"))?;
        assert!(page.starts_with(".ie"), "{page}");
        assert!(page.contains(r#".TH kreo-hub 1"#), "{page}");
        for word in [
            "setup",
            "doctor",
            "lighting",
            "presets",
            "EXIT STATUS",
            "kreo\\-hubd(8)",
        ] {
            assert!(page.contains(word), "{word} is missing from {page}");
        }
        Ok(())
    }

    #[test]
    fn the_daemon_page_is_in_section_8() -> anyhow::Result<()> {
        let out = tempfile::tempdir()?;
        dist_assets(out.path())?;
        let page = fs::read_to_string(out.path().join("man/kreo-hubd.8"))?;
        assert!(page.contains(".TH kreo-hubd 8"), "{page}");
        assert!(page.contains("78"), "{page}");
        assert!(!page.contains("OPTIONS"), "{page}");
        Ok(())
    }

    #[test]
    fn the_completions_cover_the_commands() -> anyhow::Result<()> {
        let out = tempfile::tempdir()?;
        dist_assets(out.path())?;
        let fish = fs::read_to_string(out.path().join("completions/kreo-hub.fish"))?;
        for word in ["setup", "lighting", "completions"] {
            assert!(fish.contains(word), "{word} is missing from {fish}");
        }
        Ok(())
    }
}
