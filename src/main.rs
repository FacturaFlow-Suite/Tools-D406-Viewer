#![cfg_attr(
    all(target_os = "windows", not(debug_assertions)),
    windows_subsystem = "windows"
)]

mod nomenclatures;
mod saft;
mod ui;

use clap::Parser;
use std::path::PathBuf;
use std::process;

const APP_VERSION: &str = env!("CARGO_PKG_VERSION");

#[derive(Parser, Debug)]
#[command(
    name = "D406-Viewer",
    about = "FacturaFlow — SAF-T D406 Viewer & Editor",
    long_about = "Aplicație desktop nativă cross-platform pentru analiza, auditarea și editarea punctuală a fișierelor XML SAF-T D406.\n\nSuport schemă XML SAF-T ANAF: 16.02.2026 (v4.1.16)."
)]
struct Cli {
    /// Mod integrat (chemat din altă aplicație): blochează schimbarea fișierului XML, dar permite editarea și salvarea acestuia.
    #[arg(long = "no-interactive")]
    no_interactive: bool,

    /// Calea către fișierul XML SAF-T D406 de deschis.
    #[arg(long = "file")]
    file: Option<PathBuf>,

    /// Cale opțională de salvare pentru XML-ul modificat (implicit suprascrie fișierul deschis).
    #[arg(long = "output")]
    output: Option<PathBuf>,

    /// Pornește aplicația cu editarea dezactivată inițial.
    #[arg(long = "readonly")]
    readonly: bool,

    /// Afișează versiunea aplicației și data suportului de schemă XML SAF-T.
    #[arg(long = "version", short = 'V')]
    show_version: bool,

    /// Calea fișierului XML transmisă ca argument pozițional.
    positional_file: Option<PathBuf>,
}

fn main() {
    let cli = Cli::parse();

    if cli.show_version {
        println!(
            "D406-Viewer v{APP_VERSION} (Suport XML SAF-T ANAF: {}, v{})",
            ui::XML_SUPPORT_DATE,
            ui::XML_SCHEMA_VERSION
        );
        return;
    }

    let target_file = cli.file.or(cli.positional_file);

    if cli.no_interactive && target_file.is_none() {
        eprintln!(
            "Eroare: --no-interactive necesită specificarea unui fișier XML (ex: D406-Viewer --no-interactive /cale/D406.xml)"
        );
        process::exit(2);
    }

    let cfg = ui::AppConfig {
        no_interactive: cli.no_interactive,
        initial_file: target_file,
        output_file: cli.output,
        read_only: cli.readonly,
    };

    if let Err(err) = ui::run_app(cfg) {
        eprintln!("Eroare: {err}");
        process::exit(1);
    }
}
