//! Command-line options.

use std::ffi::OsString;
use std::path::PathBuf;

use key_tester_core::Tool;

pub const USAGE: &str = "\
Key Tester — reaction time, keyboard, click speed, mouse polling and display refresh tests.

Usage: key-tester [OPTIONS]

Options:
      --data-dir <DIR>  Where to keep saved data. Default: the platform's per-user
                        configuration folder + \"Key Tester\" (also settable with the
                        KEY_TESTER_DATA_DIR environment variable)
      --page <PAGE>     Open on a page: reaction-timer (default), keyboard-tester,
                        click-speed, polling-rate or refresh-rate
      --no-import       Don't import data from the Electron version of Key Tester
  -h, --help            Print this help
  -V, --version         Print the version

Logging is controlled with RUST_LOG (for example RUST_LOG=debug).
";

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Options {
    pub data_dir: Option<PathBuf>,
    pub page: Tool,
    pub import: bool,
}

#[derive(Debug, PartialEq, Eq)]
pub enum Command {
    Run(Options),
    Help,
    Version,
}

/// Parses arguments (without the program name).
pub fn parse(args: impl IntoIterator<Item = OsString>) -> Result<Command, String> {
    let mut options = Options {
        data_dir: None,
        page: Tool::DEFAULT,
        import: true,
    };
    let mut args = args.into_iter();
    while let Some(arg) = args.next() {
        let text = arg.to_string_lossy();
        let (flag, inline) = match text.split_once('=') {
            Some((flag, value)) if flag.starts_with("--") => {
                (flag.to_owned(), Some(OsString::from(value)))
            }
            _ => (text.into_owned(), None),
        };
        let mut value = |name: &str| {
            inline
                .clone()
                .or_else(|| args.next())
                .ok_or_else(|| format!("{name} needs a value"))
        };
        match flag.as_str() {
            "-h" | "--help" => return Ok(Command::Help),
            "-V" | "--version" => return Ok(Command::Version),
            "--no-import" => options.import = false,
            "--data-dir" => {
                let dir = PathBuf::from(value("--data-dir")?);
                if dir.as_os_str().is_empty() {
                    return Err("--data-dir must not be empty".to_owned());
                }
                options.data_dir = Some(dir);
            }
            "--page" => {
                let page = value("--page")?;
                let page = page.to_string_lossy();
                let path = format!("/{}", page.trim_start_matches(['#', '/']));
                options.page = Tool::ALL
                    .into_iter()
                    .find(|tool| tool.path() == path)
                    .ok_or_else(|| format!("unknown page {page:?}"))?;
            }
            other => return Err(format!("unexpected argument {other:?}")),
        }
    }
    Ok(Command::Run(options))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn run(args: &[&str]) -> Result<Command, String> {
        parse(args.iter().map(OsString::from))
    }

    #[test]
    fn defaults() {
        assert_eq!(
            run(&[]),
            Ok(Command::Run(Options {
                data_dir: None,
                page: Tool::ReactionTimer,
                import: true
            }))
        );
    }

    #[test]
    fn all_options() {
        let parsed = run(&[
            "--data-dir",
            "/tmp/kt",
            "--page=polling-rate",
            "--no-import",
        ]);
        assert_eq!(
            parsed,
            Ok(Command::Run(Options {
                data_dir: Some(PathBuf::from("/tmp/kt")),
                page: Tool::PollingRate,
                import: false
            }))
        );
        let parsed = run(&["--page", "#/refresh-rate"]).expect("parses");
        assert!(matches!(
            parsed,
            Command::Run(Options {
                page: Tool::RefreshRate,
                ..
            })
        ));
    }

    #[test]
    fn help_and_errors() {
        assert_eq!(run(&["--help"]), Ok(Command::Help));
        assert_eq!(run(&["-V"]), Ok(Command::Version));
        assert!(run(&["--page", "nope"]).is_err());
        assert!(run(&["--data-dir"]).is_err());
        assert!(run(&["--data-dir="]).is_err());
        assert!(run(&["--bogus"]).is_err());
    }
}
