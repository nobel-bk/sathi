//! Sathi (সাথী) — an open-source local AI assistant, built with Rust 🦀
//!
//! Your data never leaves your computer.
//!   * Brain: a local Ollama model (optional — offline tools work without it)
//!   * Memory: notes, tasks and expenses in one JSON file you own
//!   * Reports: CSV -> clean Markdown/HTML summary
//!   * Safety: shell commands run only after you approve them
//!
//! Quick start:
//!   sathi setup          check Ollama + create config
//!   sathi chat           talk to your assistant
//!   sathi ask "..."      one question
//!   sathi note add ...   remember something
//!   sathi task add ...   to-do list
//!   sathi expense add 500 lunch
//!   sathi report sales.csv
//!   sathi doctor         health check

use std::env;
use std::fs;
use std::io::{self, BufRead, Read, Write};
use std::net::TcpStream;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::Duration;

// ---------- tiny JSON helpers (zero dependencies) ----------

fn json_escape(s: &str) -> String {
    s.replace('\\', "\\\\")
        .replace('"', "\\\"")
        .replace('\n', "\\n")
        .replace('\r', "\\r")
        .replace('\t', "\\t")
}

fn json_unescape(s: &str) -> String {
    let mut out = String::new();
    let mut chars = s.chars();
    while let Some(c) = chars.next() {
        if c == '\\' {
            match chars.next() {
                Some('n') => out.push('\n'),
                Some('r') => out.push('\r'),
                Some('t') => out.push('\t'),
                Some('"') => out.push('"'),
                Some('\\') => out.push('\\'),
                Some('/') => out.push('/'),
                Some('u') => {
                    let hex: String = chars.by_ref().take(4).collect();
                    if let Ok(n) = u32::from_str_radix(&hex, 16) {
                        if let Some(ch) = char::from_u32(n) {
                            out.push(ch);
                        }
                    }
                }
                Some(other) => out.push(other),
                None => {}
            }
        } else {
            out.push(c);
        }
    }
    out
}

/// Extract a string field value from a flat JSON object (best effort).
fn json_string_field(json: &str, field: &str) -> Option<String> {
    let needle = format!("\"{field}\"");
    let start = json.find(&needle)? + needle.len();
    let rest = json[start..].trim_start().strip_prefix(':')?.trim_start();
    let rest = rest.strip_prefix('"')?;
    let mut value = String::new();
    let mut chars = rest.chars();
    while let Some(c) = chars.next() {
        match c {
            '\\' => {
                value.push('\\');
                if let Some(n) = chars.next() {
                    value.push(n);
                }
            }
            '"' => return Some(json_unescape(&value)),
            _ => value.push(c),
        }
    }
    None
}

// ---------- memory (notes / tasks / expenses) ----------

#[derive(Default, Clone)]
struct Memory {
    notes: Vec<String>,
    tasks: Vec<(bool, String)>,
    expenses: Vec<(f64, String)>,
}

fn data_dir() -> PathBuf {
    if let Ok(dir) = env::var("SATHI_HOME") {
        return PathBuf::from(dir);
    }
    let home = env::var("HOME")
        .or_else(|_| env::var("USERPROFILE"))
        .unwrap_or_else(|_| ".".into());
    PathBuf::from(home).join(".sathi")
}

fn memory_path() -> PathBuf {
    data_dir().join("memory.json")
}

fn load_memory() -> Memory {
    let text = fs::read_to_string(memory_path()).unwrap_or_default();
    let mut mem = Memory::default();
    for line in text.lines() {
        let line = line.trim();
        if let Some(v) = line.strip_prefix("note:") {
            mem.notes.push(json_unescape(v));
        } else if let Some(v) = line.strip_prefix("task:") {
            if let Some((done, text)) = v.split_once(':') {
                mem.tasks.push((done == "1", json_unescape(text)));
            }
        } else if let Some(v) = line.strip_prefix("expense:") {
            if let Some((amount, label)) = v.split_once(':') {
                if let Ok(amount) = amount.parse::<f64>() {
                    mem.expenses.push((amount, json_unescape(label)));
                }
            }
        }
    }
    mem
}

fn save_memory(mem: &Memory) -> io::Result<()> {
    fs::create_dir_all(data_dir())?;
    let mut out = String::new();
    for note in &mem.notes {
        out.push_str(&format!("note:{}\n", json_escape(note)));
    }
    for (done, text) in &mem.tasks {
        out.push_str(&format!(
            "task:{}:{}\n",
            if *done { 1 } else { 0 },
            json_escape(text)
        ));
    }
    for (amount, label) in &mem.expenses {
        out.push_str(&format!("expense:{amount}:{}\n", json_escape(label)));
    }
    fs::write(memory_path(), out)
}

// ---------- Ollama brain (local, optional) ----------

fn ollama_model() -> String {
    env::var("SATHI_MODEL").unwrap_or_else(|_| "qwen2.5:7b".into())
}

fn ollama_ask(prompt: &str, context: &str) -> Option<String> {
    let system = format!(
        "You are Sathi, a friendly local AI assistant. Answer briefly and helpfully. \
         The user's saved context:\n{context}"
    );
    let body = format!(
        "{{\"model\":\"{}\",\"stream\":false,\"messages\":[\
         {{\"role\":\"system\",\"content\":\"{}\"}},\
         {{\"role\":\"user\",\"content\":\"{}\"}}]}}",
        json_escape(&ollama_model()),
        json_escape(&system),
        json_escape(prompt)
    );
    let mut stream = TcpStream::connect_timeout(
        &"127.0.0.1:11434".parse().ok()?,
        Duration::from_secs(2),
    )
    .ok()?;
    stream.set_read_timeout(Some(Duration::from_secs(120))).ok()?;
    let request = format!(
        "POST /api/chat HTTP/1.1\r\nHost: 127.0.0.1:11434\r\n\
         Content-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{}",
        body.len(),
        body
    );
    stream.write_all(request.as_bytes()).ok()?;
    let mut response = String::new();
    stream.read_to_string(&mut response).ok()?;
    let json = response.split("\r\n\r\n").nth(1)?;
    // Ollama replies: {"message":{"role":"assistant","content":"..."}}
    let message_at = json.find("\"message\"")?;
    json_string_field(&json[message_at..], "content")
}

fn ollama_alive() -> bool {
    TcpStream::connect_timeout(&"127.0.0.1:11434".parse().unwrap(), Duration::from_millis(700))
        .is_ok()
}

fn memory_context(mem: &Memory) -> String {
    let mut ctx = String::new();
    if !mem.notes.is_empty() {
        ctx.push_str(&format!("Notes: {}\n", mem.notes.join("; ")));
    }
    let open: Vec<&str> = mem
        .tasks
        .iter()
        .filter(|(done, _)| !done)
        .map(|(_, t)| t.as_str())
        .collect();
    if !open.is_empty() {
        ctx.push_str(&format!("Open tasks: {}\n", open.join("; ")));
    }
    ctx
}

fn answer(prompt: &str) {
    let mem = load_memory();
    if ollama_alive() {
        print!("🤖 Sathi is thinking…");
        io::stdout().flush().ok();
        match ollama_ask(prompt, &memory_context(&mem)) {
            Some(reply) => println!("\r🤖 Sathi: {reply}"),
            None => println!(
                "\r⚠️  Ollama is running but the model did not reply. \
                 Try: ollama pull {}",
                ollama_model()
            ),
        }
    } else {
        println!("🤖 Sathi (offline mode — Ollama not running):");
        println!("   I can still help with notes, tasks, expenses and reports.");
        println!("   For full AI chat: install Ollama, then run `sathi setup`.");
        let lower = prompt.to_lowercase();
        if lower.contains("task") {
            list_tasks(&mem);
        } else if lower.contains("expense") || lower.contains("খরচ") {
            list_expenses(&mem);
        } else if lower.contains("note") {
            list_notes(&mem);
        }
    }
}

// ---------- tools ----------

fn list_notes(mem: &Memory) {
    if mem.notes.is_empty() {
        println!("📝 No notes yet. Add one: sathi note add <text>");
    }
    for (i, note) in mem.notes.iter().enumerate() {
        println!("📝 {}. {note}", i + 1);
    }
}

fn list_tasks(mem: &Memory) {
    if mem.tasks.is_empty() {
        println!("✅ No tasks yet. Add one: sathi task add <text>");
    }
    for (i, (done, text)) in mem.tasks.iter().enumerate() {
        println!("{} {}. {text}", if *done { "☑️" } else { "⬜" }, i + 1);
    }
}

fn list_expenses(mem: &Memory) {
    let mut total = 0.0;
    for (amount, label) in &mem.expenses {
        println!("💸 {amount:.2} — {label}");
        total += amount;
    }
    println!("🧾 Total expenses: {total:.2} ({} entries)", mem.expenses.len());
}

fn report_csv(path: &Path) {
    let text = match fs::read_to_string(path) {
        Ok(t) => t,
        Err(e) => {
            eprintln!("⚠️  Cannot read {}: {e}", path.display());
            return;
        }
    };
    let mut lines = text.lines().filter(|l| !l.trim().is_empty());
    let header: Vec<String> = lines.next().map(parse_csv_line).unwrap_or_default();
    let rows: Vec<Vec<String>> = lines.map(parse_csv_line).collect();

    let mut md = format!(
        "# 📊 Sathi report — {}\n\nRows: {}\n\n| {} |\n|{}|\n",
        path.file_name().and_then(|n| n.to_str()).unwrap_or("data"),
        rows.len(),
        header.join(" | "),
        header.iter().map(|_| "---").collect::<Vec<_>>().join("|")
    );
    for row in &rows {
        md.push_str(&format!("| {} |\n", row.join(" | ")));
    }
    // Numeric column totals
    md.push_str("\n## Totals\n\n");
    for (col, name) in header.iter().enumerate() {
        let mut sum = 0.0;
        let mut numeric = 0;
        for row in &rows {
            if let Some(cell) = row.get(col) {
                if let Ok(v) = cell.parse::<f64>() {
                    sum += v;
                    numeric += 1;
                }
            }
        }
        if numeric > 0 {
            md.push_str(&format!("- **{name}**: {sum:.2} ({numeric} values)\n"));
        }
    }
    let out = path.with_extension("report.md");
    match fs::write(&out, &md) {
        Ok(_) => println!("📊 Report written to {}\n\n{md}", out.display()),
        Err(e) => eprintln!("⚠️  Could not write report: {e}"),
    }
}

/// Parse one CSV line, honouring "quoted, fields" and "" escapes.
fn parse_csv_line(line: &str) -> Vec<String> {
    let mut fields = Vec::new();
    let mut current = String::new();
    let mut in_quotes = false;
    let mut chars = line.chars().peekable();
    while let Some(c) = chars.next() {
        match c {
            '"' if in_quotes && chars.peek() == Some(&'"') => {
                current.push('"');
                chars.next();
            }
            '"' => in_quotes = !in_quotes,
            ',' if !in_quotes => {
                fields.push(current.trim().to_string());
                current = String::new();
            }
            _ => current.push(c),
        }
    }
    fields.push(current.trim().to_string());
    fields
}

fn approve(question: &str) -> bool {
    print!("🔐 {question} [y/N] ");
    io::stdout().flush().ok();
    let mut line = String::new();
    io::stdin().lock().read_line(&mut line).is_ok()
        && matches!(line.trim().to_lowercase().as_str(), "y" | "yes")
}

fn run_approved(cmd: &str) {
    if !approve(&format!("Run this command?\n   $ {cmd}\nApprove?")) {
        println!("🚫 Cancelled. Nothing was run.");
        return;
    }
    let parts: Vec<&str> = cmd.split_whitespace().collect();
    if parts.is_empty() {
        return;
    }
    match Command::new(parts[0]).args(&parts[1..]).status() {
        Ok(s) => println!("✅ Finished (exit code: {})", s.code().unwrap_or(-1)),
        Err(e) => eprintln!("⚠️  Could not run: {e}"),
    }
}

fn search_files(root: &Path, needle: &str) {
    fn walk(dir: &Path, needle: &str, hits: &mut usize) {
        if let Ok(entries) = fs::read_dir(dir) {
            for entry in entries.flatten() {
                let path = entry.path();
                let name = entry.file_name().to_string_lossy().to_lowercase();
                let is_symlink = entry.file_type().map(|f| f.is_symlink()).unwrap_or(false);
                if path.is_dir() && !is_symlink {
                    if !matches!(name.as_str(), ".git" | "node_modules" | "target") {
                        walk(&path, needle, hits);
                    }
                } else if name.contains(needle) {
                    println!("📄 {}", path.display());
                    *hits += 1;
                }
            }
        }
    }
    let mut hits = 0;
    walk(root, &needle.to_lowercase(), &mut hits);
    println!("🔎 {hits} file(s) matched \"{needle}\"");
}

fn doctor() {
    println!("🩺 Sathi doctor");
    println!("  Data folder : {}", data_dir().display());
    println!(
        "  Memory file : {}",
        if memory_path().exists() { "found ✅" } else { "will be created on first save" }
    );
    println!(
        "  Ollama      : {}",
        if ollama_alive() {
            "running ✅"
        } else {
            "not running ⚠️  (offline tools still work)"
        }
    );
    println!("  Model       : {} (change with SATHI_MODEL)", ollama_model());
}

fn setup() {
    let _ = fs::create_dir_all(data_dir());
    doctor();
    if ollama_alive() {
        println!("\n✅ Ollama is ready. If the model is missing, run:");
        println!("   ollama pull {}", ollama_model());
        if approve(&format!("Download model {} now?", ollama_model())) {
            run_approved(&format!("ollama pull {}", ollama_model()));
        }
    } else {
        println!("\n📥 Install Ollama (free, local AI brain):");
        println!("   Windows/Mac : https://ollama.com/download");
        println!("   Linux       : curl -fsSL https://ollama.com/install.sh | sh");
        println!("   Then        : ollama pull {}", ollama_model());
        println!("\n💡 No Ollama? Sathi still manages notes, tasks, expenses and reports offline.");
    }
    println!("\n🚀 Start chatting:  sathi chat");
}

fn chat() {
    println!("🤖 Sathi — your local assistant. Type 'exit' to quit.");
    if !ollama_alive() {
        println!("   (Offline mode: Ollama not running — tools still work.)");
    }
    let stdin = io::stdin();
    loop {
        print!("\nYou: ");
        io::stdout().flush().ok();
        let mut line = String::new();
        if stdin.lock().read_line(&mut line).unwrap_or(0) == 0 {
            break;
        }
        let line = line.trim();
        if line.is_empty() {
            continue;
        }
        if matches!(line.to_lowercase().as_str(), "exit" | "quit" | "bye") {
            println!("🤖 Sathi: Bye! Your data stays on this computer. 👋");
            break;
        }
        answer(line);
    }
}

fn help() {
    println!(
        "🤖 Sathi (সাথী) — open-source local AI assistant, built with Rust 🦀\n\n\
         Usage:\n\
         \x20 sathi setup                 check Ollama + prepare config\n\
         \x20 sathi chat                  talk to your assistant\n\
         \x20 sathi ask \"<question>\"      one question\n\
         \x20 sathi note add <text>       remember something\n\
         \x20 sathi note list\n\
         \x20 sathi task add <text>       add a to-do\n\
         \x20 sathi task list | done <n>\n\
         \x20 sathi expense add <amount> <label>\n\
         \x20 sathi expense list\n\
         \x20 sathi report <file.csv>     CSV -> Markdown report with totals\n\
         \x20 sathi search <text> [path]  find files by name\n\
         \x20 sathi run \"<command>\"       run a command (asks approval first)\n\
         \x20 sathi doctor                health check\n\n\
         Brain: local Ollama model (default qwen2.5:7b, set SATHI_MODEL).\n\
         Data: ~/.sathi/memory.json — yours, local, never uploaded."
    );
}

fn main() {
    let args: Vec<String> = env::args().skip(1).collect();
    let cmd = args.first().map(|s| s.as_str()).unwrap_or("help");
    let rest = &args[1.min(args.len())..];
    let joined = rest.join(" ");

    match cmd {
        "setup" => setup(),
        "doctor" => doctor(),
        "chat" => chat(),
        "ask" => {
            if joined.is_empty() {
                eprintln!("Usage: sathi ask \"<question>\"");
            } else {
                answer(&joined);
            }
        }
        "note" => {
            let mut mem = load_memory();
            match rest.first().map(|s| s.as_str()) {
                Some("add") => {
                    let text = rest[1..].join(" ");
                    if text.is_empty() {
                        eprintln!("Usage: sathi note add <text>");
                    } else {
                        mem.notes.push(text);
                        save_memory(&mem).ok();
                        println!("📝 Noted. I will remember that.");
                    }
                }
                _ => list_notes(&mem),
            }
        }
        "task" => {
            let mut mem = load_memory();
            match rest.first().map(|s| s.as_str()) {
                Some("add") => {
                    let text = rest[1..].join(" ");
                    if text.is_empty() {
                        eprintln!("Usage: sathi task add <text>");
                    } else {
                        mem.tasks.push((false, text));
                        save_memory(&mem).ok();
                        println!("⬜ Task added.");
                    }
                }
                Some("done") => {
                    if let Some(n) = rest.get(1).and_then(|v| v.parse::<usize>().ok()) {
                        if let Some(task) = mem.tasks.get_mut(n.wrapping_sub(1)) {
                            task.0 = true;
                            let text = task.1.clone();
                            save_memory(&mem).ok();
                            println!("☑️ Done: {text}");
                        } else {
                            eprintln!("⚠️  No task #{n}");
                        }
                    }
                }
                _ => list_tasks(&mem),
            }
        }
        "expense" => {
            let mut mem = load_memory();
            match rest.first().map(|s| s.as_str()) {
                Some("add") => {
                    let amount = rest.get(1).and_then(|v| v.parse::<f64>().ok()).filter(|a| a.is_finite() && *a >= 0.0);
                    let label = rest[2.min(rest.len())..].join(" ");
                    match amount {
                        Some(amount) => {
                            mem.expenses
                                .push((amount, if label.is_empty() { "expense".into() } else { label }));
                            save_memory(&mem).ok();
                            println!("💸 Expense saved.");
                            list_expenses(&mem);
                        }
                        None => eprintln!("Usage: sathi expense add <amount> <label>"),
                    }
                }
                _ => list_expenses(&mem),
            }
        }
        "report" => {
            if let Some(file) = rest.first() {
                report_csv(Path::new(file));
            } else {
                eprintln!("Usage: sathi report <file.csv>");
            }
        }
        "search" => {
            if let Some(needle) = rest.first() {
                let root = rest.get(1).map(PathBuf::from).unwrap_or_else(|| ".".into());
                search_files(&root, needle);
            } else {
                eprintln!("Usage: sathi search <text> [path]");
            }
        }
        "run" => {
            if joined.is_empty() {
                eprintln!("Usage: sathi run \"<command>\"");
            } else {
                run_approved(&joined);
            }
        }
        _ => help(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn json_roundtrip() {
        let original = "hello \"Sathi\"\nline2 \\ path";
        assert_eq!(json_unescape(&json_escape(original)), original);
    }

    #[test]
    fn extracts_ollama_content() {
        let json = r#"{"message":{"role":"assistant","content":"Hello\nworld"}}"#;
        let at = json.find("\"message\"").unwrap();
        assert_eq!(
            json_string_field(&json[at..], "content").unwrap(),
            "Hello\nworld"
        );
    }

    #[test]
    fn csv_quoted_fields() {
        assert_eq!(
            parse_csv_line(r#"rice,"1,000",600"#),
            vec!["rice", "1,000", "600"]
        );
        assert_eq!(parse_csv_line("a,b,c"), vec!["a", "b", "c"]);
    }

    #[test]
    fn memory_roundtrip() {
        let dir = env::temp_dir().join(format!("sathi-test-{}", std::process::id()));
        env::set_var("SATHI_HOME", &dir);
        let mem = Memory {
            notes: vec!["buy milk".into()],
            tasks: vec![(false, "call Rahim".into()), (true, "done thing".into())],
            expenses: vec![(500.0, "lunch".into())],
        };
        save_memory(&mem).unwrap();
        let loaded = load_memory();
        assert_eq!(loaded.notes, mem.notes);
        assert_eq!(loaded.tasks, mem.tasks);
        assert_eq!(loaded.expenses, mem.expenses);
        let _ = fs::remove_dir_all(&dir);
    }
}
