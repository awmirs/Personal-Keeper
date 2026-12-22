# Personal Keeper

A self-hosted, offline-first personal knowledge base and vault. Securely store notes, bookmarks, clipboard snippets, todos, contacts, and encrypted credentials — all accessible through a single, modern web interface.

[![Rust](https://img.shields.io/badge/rust-stable-orange.svg)](https://www.rust-lang.org/)
[![TypeScript](https://img.shields.io/badge/TypeScript-5.x-blue.svg)](https://www.typescriptlang.org/)
[![React](https://img.shields.io/badge/React-18.x-61DAFB.svg)](https://reactjs.org/)
[![License](https://img.shields.io/badge/license-MIT-green.svg)](LICENSE)

<p align="center">
  <img src="images/todos_screenshot.png" alt="Todos Vault" width="32%" />
  <img src="images/settings_screenshot.png" alt="Settings" width="32%" />
  <img src="images/bookmarks_screenshot.png" alt="Bookmarks Vault" width="32%" />
</p>

---

## Features

- **Notes** — Full‑text Markdown notes with syntax highlighting and live preview.
- **Clipboard** — Quick snippets with copy‑to‑clipboard and auto‑direction (RTL/LTR) support.
- **Todos** — Task list with completion tracking.
- **Bookmarks** — Store URLs with titles, descriptions, favicon and thumbnail (binary) support.
- **Contacts** — Phone, email, address and notes for every contact.
- **Credentials Vault** — Encrypt passwords, notes and TOTP secrets with AES‑256‑GCM.
    - Master password protected; all sensitive fields are encrypted at rest.
    - Lock/unlock the vault on demand.
- **Global Search** — Search across all vaults at once (Ctrl+K / Cmd+K).
- **Dark Mode** — Automatic or manual toggle; remembers your preference.
- **Authentication** — User registration and login with JWT (access + refresh tokens).
- **Responsive** — Works on desktop and mobile with a collapsible sidebar.
- **Self‑contained** — Single binary backend (Rust) with embedded SQLite, serves the frontend in production.

---

## Prerequisites

- **Rust** (stable, 1.70+ recommended) — [install Rust](https://rustup.rs/)
- **Node.js** (18+) and **npm** (9+) — [install Node.js](https://nodejs.org/)

---

## Installation & Setup

### 1. Clone the repository

```bash
git clone https://github.com/your-username/personal-keeper.git
cd personal-keeper
```

### 2. Backend

The backend uses SQLite, so no external database is required.

```bash
# From the project root, copy the environment file and edit it
cp .env.example .env
# Open .env and set a strong, random JWT_SECRET
```

### 3. Frontend

```bash
cd frontend
npm install
```

---

## Running the Application

### Development

During development you can run the backend and frontend separately. The Vite dev server will proxy API requests to the backend automatically.

**Start the backend:**

```bash
cargo run -p api
```
The server will start on http://0.0.0.0:8080.

**Start the frontend dev server:**

```bash
cd frontend
npx vite --host 0.0.0.0
```
Open http://localhost:5173 in your browser. All API calls are forwarded to the backend.

### Production

1. **Build the frontend:**
   ```bash
   cd frontend
   npx tsc && npx vite build
   ```
   This outputs static files to `frontend/dist`.

2. **Run the backend** (it serves the frontend from `./frontend/dist` automatically):
   ```bash
   cargo run --release
   ```
   Visit http://localhost:8080. The SPA fallback handles client‑side routing.

> **Note**: In production, set `JWT_SECRET` to a long, random string (e.g., `openssl rand -hex 32`).

---

## Configuration

All configuration is done via environment variables. For convenience, create a `.env` file in the project root.

| Variable     | Description                             | Default                      |
|--------------|-----------------------------------------|------------------------------|
| `JWT_SECRET` | Secret key for signing JWT tokens       | `dev-secret-not-for-production` |
| `VAULT_AUTO_LOCK_SECS` | Idle seconds before an unlocked Credentials vault re-locks itself | `900` |

The SQLite database is stored at `data/personal-keeper.db` (created automatically).

---

## Contributing

Contributions are welcome! Please open an issue first to discuss what you would like to change.

### Development setup

1. Fork the repository.
2. Create a feature branch.
3. Make sure the backend compiles (`cargo build`) and the frontend passes TypeScript checks (`npm run build` or `npx tsc --noEmit`).
4. Submit a pull request.

---

## License

This project is licensed under the MIT License. See the [LICENSE](LICENSE) file for details.

---

Enjoy your personal knowledge base!
