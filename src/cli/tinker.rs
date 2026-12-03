use crate::database::connection::DatabasePool;
#[cfg(feature = "tinker")]
use rustyline::error::ReadlineError;
#[cfg(feature = "tinker")]
use rustyline::DefaultEditor;

#[cfg(not(feature = "tinker"))]
pub async fn run(_pool: &DatabasePool) -> Result<(), Box<dyn std::error::Error>> {
    Err("Feature 'tinker' tidak aktif pada build ini.".into())
}

#[cfg(feature = "tinker")]
pub async fn run(pool: &DatabasePool) -> Result<(), Box<dyn std::error::Error>> {
    let mut rl = DefaultEditor::new()?;
    // Load history jika ada
    let _ = rl.load_history(".pakem_tinker_history");

    println!("--------------------------------------------------");
    println!("   Canting Tinker — Interactive Console");
    println!("--------------------------------------------------");
    println!("Type 'help' for available commands.");
    println!("Type 'exit' or 'quit' to close the session.");
    println!();

    loop {
        let readline = rl.readline("pakem> ");
        match readline {
            Ok(line) => {
                let input = line.trim();
                if input.is_empty() {
                    continue;
                }

                let _ = rl.add_history_entry(input);

                match input {
                    "exit" | "quit" => break,
                    "help" => {
                        println!("Available Commands:");
                        println!("  User::all      Fetch all records from users table");
                        println!("  User::count    Count total records in users table");
                        println!("  sql <query>    Run a raw SQL query");
                        println!("  clear          Clear the terminal screen");
                        println!("  help           Show this help message");
                        println!("  exit/quit      Exit the console");
                    }
                    "clear" => {
                        print!("{}[2J{}[1;1H", 27 as char, 27 as char);
                    }
                    "User::all" => println!("❌ Command disabled in core framework."),
                    "User::count" => println!("❌ Command disabled in core framework."),
                    cmd if cmd.starts_with("sql ") => {
                        let query = &cmd[4..];
                        println!("🔍 Executing SQL: {}", query);
                        // Untuk raw SQL, kita bisa menggunakan sqlx secara langsung
                        match sqlx::query(query).execute(&pool.pool).await {
                            Ok(res) => {
                                println!("✅ Success! Rows affected: {}", res.rows_affected())
                            }
                            Err(e) => println!("❌ SQL Error: {}", e),
                        }
                    }
                    _ => {
                        println!(
                            "❓ Unknown command: '{}'. Type 'help' for assistance.",
                            input
                        );
                    }
                }
            }
            Err(ReadlineError::Interrupted) => {
                println!("CTRL-C");
                break;
            }
            Err(ReadlineError::Eof) => {
                println!("CTRL-D");
                break;
            }
            Err(err) => {
                println!("Error: {:?}", err);
                break;
            }
        }
    }

    let _ = rl.save_history(".pakem_tinker_history");
    println!("Bye!");
    Ok(())
}
