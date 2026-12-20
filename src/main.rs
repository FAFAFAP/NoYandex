mod cleanup;
#[cfg(windows)]
mod windows;

use cleanup::{parse_args, Action, Options};

fn main() {
    match parse_args(std::env::args().skip(1)) {
        Ok(Action::Help) => print_usage(),
        Ok(Action::Run(options)) => run(options),
        Err(message) => {
            eprintln!("error: {message}\n");
            print_usage();
            std::process::exit(2);
        }
    }
}

#[cfg(windows)]
fn run(options: Options) -> ! {
    std::process::exit(windows::run(options));
}

#[cfg(not(windows))]
fn run(_options: Options) -> ! {
    eprintln!("NoYandex supports Windows only.");
    std::process::exit(1);
}

fn print_usage() {
    println!(
        "NoYandex v2.0 - Yandex Browser uninstaller\n\nUsage:\n  NoYandex.exe          Remove Yandex Browser after confirmation\n  NoYandex.exe --yes    Remove without confirmation\n  NoYandex.exe --dry-run  List changes without applying them\n  NoYandex.exe --help   Show this help"
    );
}
