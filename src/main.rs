use clap::{Parser, Subcommand};

use prompt_blame::commands::{init, query, record, sql, sync};

#[derive(Parser)]
#[command(
    name = "prompt-blame",
    version,
    about = "Track prompts that created or modified code lines",
    long_about = "prompt-blame stores prompt-to-line mappings in a per-repo SQLite database so you can trace generated or modified code back to the exact prompt.",
    after_help = "Examples:\n  prompt-blame init\n  prompt-blame record --prompt \"Add auth\" --file src/auth.rs --lines 10-25\n  prompt-blame query src/auth.rs:42\n  prompt-blame query --verbose src/auth.rs:40-50\n  prompt-blame sql \"SELECT * FROM prompts\"\n  prompt-blame sync --all"
)]
struct Cli {
    #[command(subcommand)]
    command: Commands,
}

#[derive(Subcommand)]
enum Commands {
    Init(init::InitArgs),
    Record(record::RecordArgs),
    Query(query::QueryArgs),
    Sql(sql::SqlArgs),
    Sync(sync::SyncArgs),
}

fn main() -> anyhow::Result<()> {
    let cli = Cli::parse();
    let _ = &cli.command;
    match cli.command {
        Commands::Init(args) => init::run(&args),
        Commands::Record(args) => record::run(&args),
        Commands::Query(args) => query::run(&args),
        Commands::Sql(args) => sql::run(&args),
        Commands::Sync(args) => sync::run(&args),
    }
}
