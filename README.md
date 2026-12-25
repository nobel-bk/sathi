<div align="center">

# 🤖 Sathi — সাথী

### Your open-source local AI assistant, built with Rust 🦀

![Rust](https://img.shields.io/badge/Rust-000000?style=for-the-badge&logo=rust&logoColor=white)
![License](https://img.shields.io/badge/License-MIT-ff2e4d?style=for-the-badge)
![Local AI](https://img.shields.io/badge/AI-100%25_local-34d399?style=for-the-badge)

**Your data never leaves your computer.**

**🌐 Live demo: [sathi-theta-steel.vercel.app](https://sathi-theta-steel.vercel.app/)**

![Sathi UI](docs/screenshot.png)

</div>

---

Sathi is a personal AI assistant that runs **entirely on your own
computer** — for developers, business owners, students, anyone.

- 🧠 **Local AI brain** through [Ollama](https://ollama.com) — no cloud,
  no subscription, works offline
- 📝 **Memory** — notes, tasks and expenses it remembers for you
- 📊 **Reports** — turn a CSV into a clean report with totals
- 💸 **Expense tracking** for home or business
- 🔎 **File search** across your folders
- 🔐 **Approval first** — shell commands run only when you say yes
- 🛠️ **Offline tools** work even without the AI model

## 📥 Full setup (5 minutes)

### Step 1 — Install Sathi

With Rust/Cargo:

```bash
cargo install --git https://github.com/nobel-bk/sathi
```

No Rust yet? Install it from <https://rustup.rs> (one command), then run
the line above. Or build from source:

```bash
git clone https://github.com/nobel-bk/sathi.git
cd sathi
cargo build --release
./target/release/sathi doctor
```

### Step 2 — Install the AI brain (Ollama, free)

| System | How |
|---|---|
| Windows / Mac | Download from <https://ollama.com/download> |
| Linux | `curl -fsSL https://ollama.com/install.sh \| sh` |

### Step 3 — Download a model (one time)

```bash
ollama pull qwen2.5:7b
```

Recommended models:

| Your computer | Model | Command |
|---|---|---|
| 8 GB RAM | `qwen2.5:3b` | `ollama pull qwen2.5:3b` |
| 16 GB RAM | `qwen2.5:7b` ⭐ | `ollama pull qwen2.5:7b` |
| 32 GB+ / GPU | `qwen2.5:14b` | `ollama pull qwen2.5:14b` |

### Step 4 — First run

```bash
sathi setup    # checks everything, offers to download the model
sathi chat     # start talking to your assistant
```

That's it. No account, no API key, no monthly bill.

## 🎛️ Commands

```bash
sathi chat                          # talk to your assistant
sathi ask "plan my day"             # one question
sathi note add Roktobindu camp Friday
sathi note list
sathi task add Call donor Rahim
sathi task list
sathi task done 1
sathi expense add 500 lunch
sathi expense list                  # with total
sathi report sales.csv              # CSV -> Markdown report + totals
sathi search invoice ~/Documents    # find files by name
sathi run "git status"              # asks approval before running
sathi doctor                        # health check
```

## ⚙️ Configuration

| Variable | Meaning | Default |
|---|---|---|
| `SATHI_MODEL` | Ollama model name | `qwen2.5:7b` |
| `SATHI_HOME` | Data folder | `~/.sathi` |

Your memory lives in `~/.sathi/memory.json` — a plain file you own.
Back it up, move it, delete it: you are in control.

## 🔐 Safety by design

- The AI brain runs locally; nothing is uploaded anywhere.
- Sathi never runs a shell command without your explicit approval.
- Offline tools (notes/tasks/expenses/reports) need no AI at all.

## 🗺️ Roadmap

- [ ] Excel (.xlsx) reports and PDF export
- [ ] Email assistant (read/summarize, approval before sending)
- [ ] Browser automation with approval (Playwright)
- [ ] Scheduled tasks and reminders
- [ ] Voice input/output, Bangla-first mode
- [ ] Desktop dashboard app

## 📄 License

MIT © [Nobel Chandra Deb](https://github.com/nobel-bk)

<div align="center">

**কোড দিয়ে ওয়েবসাইট, রক্ত দিয়ে জীবন বাঁচানোর চেষ্টা।** 🩸

Made with ❤️ in Bangladesh 🇧🇩

</div>
