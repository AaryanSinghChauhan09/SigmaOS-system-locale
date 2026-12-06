//! system-locale component binary — manages `/etc/default/locale`
//! (Debian `update-locale` equivalent).

use sigmaos_system_locale::default_locale as dl;
use std::path::PathBuf;
use std::process::exit;

const DEFAULT_FILE: &str = "/etc/default/locale";

fn opt_value(args: &[String], flag: &str, default: &str) -> String {
    args.windows(2)
        .find(|w| w[0] == flag)
        .map(|w| w[1].clone())
        .unwrap_or_else(|| default.to_string())
}

fn usage() -> ! {
    eprintln!("usage: sigmaos_system_locale <command> [args] [--file PATH]");
    eprintln!("commands:");
    eprintln!("  get <KEY>          print value of KEY");
    eprintln!("  set <KEY> <VALUE>  set KEY=VALUE (update-locale)");
    eprintln!("  unset <KEY>        remove KEY");
    eprintln!("  list               list all assignments");
    eprintln!("  keys               list valid locale keys");
    exit(2);
}

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    if args.is_empty() {
        usage();
    }
    let file = PathBuf::from(opt_value(&args, "--file", DEFAULT_FILE));
    let result: Result<(), String> = (|| {
        match args[0].as_str() {
            "get" => {
                if args.len() < 2 {
                    return Err("usage: get <KEY>".into());
                }
                let text = dl::read(&file).map_err(|e| e.to_string())?;
                match dl::get(&text, &args[1]) {
                    Some(v) => println!("{v}"),
                    None => return Err(format!("{}: not set", args[1])),
                }
            }
            "set" => {
                if args.len() < 3 {
                    return Err("usage: set <KEY> <VALUE>".into());
                }
                let text = dl::read(&file).map_err(|e| e.to_string())?;
                let out = dl::set(&text, &args[1], &args[2])?;
                dl::write(&file, &out).map_err(|e| e.to_string())?;
                println!("{}={}", args[1], args[2]);
            }
            "unset" => {
                if args.len() < 2 {
                    return Err("usage: unset <KEY>".into());
                }
                let text = dl::read(&file).map_err(|e| e.to_string())?;
                let out = dl::unset(&text, &args[1]);
                dl::write(&file, &out).map_err(|e| e.to_string())?;
                println!("unset {}", args[1]);
            }
            "list" => {
                let text = dl::read(&file).map_err(|e| e.to_string())?;
                for key in dl::LOCALE_KEYS {
                    if let Some(v) = dl::get(&text, key) {
                        println!("{key}={v}");
                    }
                }
            }
            "keys" => {
                for key in dl::LOCALE_KEYS {
                    println!("{key}");
                }
            }
            other => return Err(format!("unknown command: {other}")),
        }
        Ok(())
    })();
    match result {
        Ok(()) => {}
        Err(e) => {
            eprintln!("sigmaos_system_locale: {e}");
            if e.starts_with("unknown command") {
                usage();
            }
            exit(1);
        }
    }
}
