use clap::{Parser, Subcommand};
use pakem::cli;

#[derive(Parser)]
#[command(name = "pakem")]
#[command(about = "Pakem Framework CLI", long_about = None)]
struct Cli {
    #[command(subcommand)]
    command: Commands,
}

#[derive(Subcommand)]
enum Commands {
    /// Create a new Pakem project
    #[command(name = "new")]
    New {
        /// Name of the project
        name: String,
        /// Database engine to configure: sqlite, postgres, mysql, all [default: sqlite]
        #[arg(short, long, default_value = "sqlite")]
        db: String,
    },
    /// Generate a new controller
    #[command(name = "make:controller")]
    MakeController {
        /// Name of the controller (e.g. UserController)
        name: String,
    },
    /// Generate a new model
    #[command(name = "make:model")]
    MakeModel {
        /// Name of the model (e.g. Product)
        name: String,
    },
    /// Generate a new migration
    #[command(name = "make:migration")]
    MakeMigration {
        /// Name of the migration (e.g. create_products_table)
        name: String,
    },
    /// Generate a new background job
    #[command(name = "make:job")]
    MakeJob {
        /// Name of the job (e.g. SendEmailJob)
        name: String,
    },
    /// Generate a new Pakem Live reactive component
    #[command(name = "make:live")]
    MakeLive {
        /// Name of the live component (e.g. Counter)
        name: String,
    },
    /// Generate a new request for validation
    #[command(name = "make:request")]
    MakeRequest {
        /// Name of the request (e.g. StoreUserRequest)
        name: String,
    },
    /// Generate a new service class
    #[command(name = "make:service")]
    MakeService {
        /// Name of the service (e.g. UserService)
        name: String,
    },
    /// Start the HTTP server
    #[command(name = "serve")]
    Serve,
    /// Watch for changes and auto-reload the server
    #[command(name = "watch")]
    Watch,
    /// Generate a full CRUD scaffolding (Model, Controller, Migration, Views)
    #[command(name = "make:crud")]
    MakeCrud {
        /// Name of the entity (e.g. Patient)
        name: String,
        /// Fields for the entity (e.g. name:string price:integer)
        #[arg(num_args = 0..)]
        fields: Vec<String>,
    },
    /// Generate a full Authentication scaffolding (Register, Login, Views)
    #[command(name = "make:auth")]
    MakeAuth,
    /// Run all pending database migrations
    #[command(name = "migrate")]
    Migrate,
    /// Check the status of database migrations
    #[command(name = "migrate:status")]
    MigrateStatus,
    /// Rollback the last applied migration
    #[command(name = "migrate:rollback")]
    MigrateRollback,
    /// Seed the database with records
    #[command(name = "db:seed")]
    DbSeed,
    /// Generate a new seeder
    #[command(name = "make:seeder")]
    MakeSeeder {
        /// Name of the seeder (e.g. UserSeeder)
        name: String,
    },
    /// Generate a new factory
    #[command(name = "make:factory")]
    MakeFactory {
        /// Name of the factory (e.g. UserFactory)
        name: String,
    },
    /// Start an interactive REPL session
    #[command(name = "tinker")]
    Tinker,
    /// Generate Dockerfile and docker-compose.yml
    #[command(name = "make:docker")]
    MakeDocker,
    /// Generate Nginx configuration
    #[command(name = "make:nginx")]
    MakeNginx,
    /// Generate Supervisor configuration
    #[command(name = "make:supervisor")]
    MakeSupervisor,
    /// Set the application encryption key (APP_KEY)
    #[command(name = "key:generate")]
    KeyGenerate {
        /// Display the key instead of modifying files
        #[arg(long)]
        show: bool,

        /// Force the operation to run when in production
        #[arg(long)]
        force: bool,
    },
    /// Create a symbolic link from "public/storage" to "storage/app/public"
    #[command(name = "storage:link")]
    StorageLink,
    /// Run full backup (Database & Storage)
    #[command(name = "backup:run")]
    BackupRun,
    /// Generate a new WASM plugin starter crate in plugins/<name>
    #[command(name = "plugin:new")]
    PluginNew {
        /// Name of the plugin (e.g. rupiah, markdown, sensor)
        name: String,
    },
    /// Compile WASM plugin crate(s) to target wasm32 and copy to plugins/<name>.wasm
    #[command(name = "plugin:build")]
    PluginBuild {
        /// Name of the plugin (optional, builds all if omitted)
        name: Option<String>,
    },
    /// List all installed WASM plugins and Indonesian Script files
    #[command(name = "plugin:list")]
    PluginList,
    /// Clean build artifacts, target cache, and temporary files
    #[command(name = "clean")]
    Clean {
        /// Force full clean (cargo clean) instead of smart sweep
        #[arg(long)]
        purge: bool,
    },
}

#[tokio::main]
async fn main() {
    dotenvy::dotenv().ok();
    let cli = Cli::parse();

    match cli.command {
        Commands::New { name, db } => {
            cli::handle_new(&name, &db).await;
        }
        Commands::MakeController { name } => {
            cli::handle_make_controller(&name).await;
        }
        Commands::MakeModel { name } => {
            cli::handle_make_model(&name).await;
        }
        Commands::MakeMigration { name } => {
            cli::handle_make_migration(&name).await;
        }
        Commands::MakeJob { name } => {
            cli::handle_make_job(&name).await;
        }
        Commands::MakeLive { name } => {
            cli::handle_make_live(&name).await;
        }
        Commands::MakeRequest { name } => {
            cli::handle_make_request(&name).await;
        }
        Commands::MakeService { name } => {
            cli::handle_make_service(&name).await;
        }
        Commands::MakeCrud { name, fields } => {
            cli::handle_make_crud(&name, fields).await;
        }
        Commands::MakeAuth => {
            cli::handle_make_auth().await;
        }
        Commands::Migrate => {
            println!("🔄 Running migrations via cargo...");
            let _ = std::process::Command::new("cargo")
                .arg("run")
                .arg("--")
                .arg("migrate")
                .status();
        }
        Commands::MigrateStatus => {
            let _ = std::process::Command::new("cargo")
                .arg("run")
                .arg("--")
                .arg("migrate:status")
                .status();
        }
        Commands::MigrateRollback => {
            let _ = std::process::Command::new("cargo")
                .arg("run")
                .arg("--")
                .arg("migrate:rollback")
                .status();
        }
        Commands::DbSeed => {
            println!("🌱 Seeding database via cargo...");
            let _ = std::process::Command::new("cargo")
                .arg("run")
                .arg("--")
                .arg("db:seed")
                .status();
        }
        Commands::MakeSeeder { name } => {
            cli::handle_make_seeder(&name).await;
        }
        Commands::MakeFactory { name } => {
            cli::handle_make_factory(&name).await;
        }
        Commands::Tinker => {
            println!("🔍 Starting Tinker via cargo...");
            let _ = std::process::Command::new("cargo")
                .arg("run")
                .arg("--")
                .arg("tinker")
                .status();
        }
        Commands::MakeDocker => {
            cli::handle_make_docker().await;
        }
        Commands::MakeNginx => {
            cli::handle_make_nginx().await;
        }
        Commands::MakeSupervisor => {
            cli::handle_make_supervisor().await;
        }
        Commands::BackupRun => {
            cli::handle_backup().await;
        }
        Commands::KeyGenerate { show, force } => {
            cli::handle_key_generate(show, force);
        }
        Commands::StorageLink => {
            cli::handle_storage_link();
        }
        Commands::Serve => {
            println!("🚀 Starting Pakem Server...");
            let mut child = std::process::Command::new("cargo")
                .arg("run")
                .spawn()
                .expect("Failed to start server");

            let _ = child.wait();
        }
        Commands::Watch => {
            println!("👀 Pakem is watching your code... (Auto-reload enabled)");
            let mut child = std::process::Command::new("cargo")
                .arg("watch")
                .arg("-x")
                .arg("run")
                .spawn()
                .expect("Failed to start cargo-watch. Make sure it's installed: cargo install cargo-watch");

            let _ = child.wait();
        }
        Commands::PluginNew { name } => {
            cli::handle_plugin_new(&name).await;
        }
        Commands::PluginBuild { name } => {
            cli::handle_plugin_build(name.as_deref()).await;
        }
        Commands::PluginList => {
            cli::handle_plugin_list().await;
        }
        Commands::Clean { purge } => {
            cli::handle_clean(purge).await;
        }
    }
}
