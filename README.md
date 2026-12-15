# Neko Island 🐱

**Pure Rust Dynamic Island** (dengan opsi **Cat-Ear Pill** & **Slim Pill**) untuk **Windows & macOS**, khusus untuk reminder meeting dari **Google Calendar** dan **Microsoft Teams** — termasuk dukungan penuh jika **email Teams dan email Google berbeda**.

## Fitur Utama
- **100% Pure Rust (`egui` / `eframe`)** — ringan, tanpa Electron/WebView.
- **Cat-Ear Pill & Slim Pill:** Mode idle berupa pill tipis atau siluet kuping kucing minimalis dengan kedipan mata & animasi kuping.
- **H-5 Menit Compact Alert:** Pill melebar otomatis menampilkan ikon Teams/Meet, judul meeting, dan countdown live + bunyi chime lembut.
- **H-1 Menit Auto-Popup + Chime Sound:** Otomatis melebar penuh dengan highlight + bunyi notif agar tidak ke-miss.
- **Hover / Klik untuk Expanded View:** Menampilkan detail meeting terdekat, daftar meeting sisa hari ini, tombol **1-Click Join** (buka Teams / Google Meet / Zoom), dan **Snooze (+1m / +3m / +5m)**.
- **Multi-Account Merge & Deduplication:** Sinkronisasi bersamaan dari email **Microsoft Teams** (Graph API), email **Google Calendar** (Google Calendar API), dan **ICS Feed URL** (fallback anti-blokir IT kantor). Meeting yang sama di kedua email otomatis digabung tanpa dobel.
- **Native OS Integration:**
  - **macOS:** Melayang di atas Menu Bar / area Notch (`NSStatusWindowLevel`), tampil di semua Spaces & Fullscreen, plus Menu Bar tray icon.
  - **Windows:** Always-on-top (`WS_EX_TOPMOST`), tersembunyi dari Taskbar & `Alt+Tab` (`WS_EX_TOOLWINDOW`), plus System Tray icon.

---

## Cara Build & Menjalankan Lokal

### Prasyarat
- Rust toolchain (`rustup`): https://rustup.rs/
- **Linux (dev/test saja):** `sudo apt-get install libasound2-dev libdbus-1-dev`
- **macOS & Windows:** Tidak butuh library eksternal tambahan.

### Jalankan
```bash
cargo run --release
```

Secara default **Demo Mode** aktif saat belum ada kalender yang terhubung, sehingga kamu bisa langsung mengetes animasi Cat Pill, H-5m alert, H-1m auto-popup (atau klik tombol **Test H-1m** di dalam island), suara chime, **Join**, dan **Snooze**.

---

## Setup Akun Kalender (Email Teams & Google Berbeda)

Buka **Settings (⚙)** dari dalam island atau dari System Tray:

### 1. Microsoft Teams (Opsi A — OAuth Microsoft Graph API)
1. Buka [Microsoft Entra admin center](https://entra.microsoft.com/) → **App registrations** → **New registration**.
2. Nama: `Neko Island`, Redirect URI: **Public client/native (mobile & desktop)** → `http://127.0.0.1` (loopback).
3. Di **API permissions**, tambahkan Delegated permissions: `Calendars.Read`, `User.Read`, `offline_access`.
4. Copy **Application (client) ID** (dan **Tenant ID**, atau biarkan `common`) ke Settings → klik **Sign in Microsoft Teams**.

### 2. Microsoft Teams (Opsi B — ICS URL Fallback, tanpa IT Admin Consent)
Kalau IT kantor memblokir login OAuth aplikasi pihak ketiga:
1. Buka Outlook Web → **Settings → Calendar → Shared calendars → Publish a calendar**.
2. Copy link **ICS** → paste di bagian **ICS Calendar Feeds** di Settings Neko Island.

### 3. Google Calendar (Email Google Terpisah)
1. Buka [Google Cloud Console](https://console.cloud.google.com/) → buat project → aktifkan **Google Calendar API**.
2. Di **OAuth consent screen**, pilih **External (Testing)** lalu tambahkan email anggota tim ke **Test users** (atau **Internal** jika pakai Google Workspace).
3. Di **Credentials**, buat **OAuth client ID** tipe **Desktop app**.
4. Copy **Client ID** (dan **Client Secret**) ke Settings Neko Island → klik **Sign in Google Calendar**.
   *(Atau bisa juga pakai Secret address in iCal format dari Google Calendar Settings → paste di ICS Calendar Feeds).*

Token OAuth disimpan aman di **macOS Keychain** / **Windows Credential Manager**.
