use clap::{Parser, Subcommand};

use prompt_blame::commands::{init, query, record, sql, sync};

#[derive(Parser)]
#[command(name = "prompt-blame", version, about = "Track prompts that created code lines")]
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
    match cli.command {
        Commands::Init(args) => init::run(&args),
        Commands::Record(args) => record::run(&args),
        Commands::Query(args) => query::run(&args),
        Commands::Sql(args) => sql::run(&args),
        Commands::Sync(args) => sync::run(&args),
    }
}
