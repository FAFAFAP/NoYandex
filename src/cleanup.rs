#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Options {
    pub yes: bool,
    pub dry_run: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Action {
    Run(Options),
    Help,
}

pub fn parse_args<I>(args: I) -> Result<Action, String>
where
    I: IntoIterator<Item = String>,
{
    let mut options = Options {
        yes: false,
        dry_run: false,
    };

    for argument in args {
        match argument.as_str() {
            "-h" | "--help" => return Ok(Action::Help),
            "-y" | "--yes" => options.yes = true,
            "--dry-run" => options.dry_run = true,
            _ => return Err(format!("unknown argument: {argument}")),
        }
    }

    Ok(Action::Run(options))
}

#[cfg(any(windows, test))]
pub fn is_yandex_browser_path(path: &str) -> bool {
    let normalized = path.replace('/', "\\").to_lowercase();
    normalized.contains("\\yandex\\yandex browser\\")
        || normalized.contains("\\yandex\\yandexbrowser\\")
}

#[cfg(test)]
mod tests {
    use super::{is_yandex_browser_path, parse_args, Action, Options};

    #[test]
    fn parses_default_options() {
        let action = parse_args(Vec::<String>::new()).unwrap();
        assert_eq!(
            action,
            Action::Run(Options {
                yes: false,
                dry_run: false,
            })
        );
    }

    #[test]
    fn parses_yes_and_dry_run() {
        let action = parse_args([String::from("--yes"), String::from("--dry-run")]).unwrap();
        assert_eq!(
            action,
            Action::Run(Options {
                yes: true,
                dry_run: true,
            })
        );
    }

    #[test]
    fn rejects_unknown_arguments() {
        assert!(parse_args([String::from("--unknown")]).is_err());
    }

    #[test]
    fn matches_yandex_browser_process_paths() {
        assert!(is_yandex_browser_path(
            r"C:\Program Files (x86)\Yandex\Yandex Browser\Application\browser.exe"
        ));
        assert!(is_yandex_browser_path(
            r"C:\Users\User\AppData\Local\Yandex\YandexBrowser\browser.exe"
        ));
        assert!(is_yandex_browser_path(
            "C:/Program Files/Yandex/Yandex Browser/Application/browser.exe"
        ));
    }

    #[test]
    fn ignores_other_software() {
        assert!(!is_yandex_browser_path(
            r"C:\Program Files\Yandex\Disk\yandex.exe"
        ));
        assert!(!is_yandex_browser_path(
            r"C:\Program Files\Google\Chrome\Application\chrome.exe"
        ));
        assert!(!is_yandex_browser_path(r"C:\Tools\browser.exe"));
    }
}
