<div align="center">

# SafeKeyBinder

### Compact native Windows universal keybinder, shortcut remapper, and auto-sequence macro runner written in Rust.

**100% offline · single `539 KB` standalone executable · zero UI frameworks, single crate (`windows-sys`), zero network APIs.**

[![Platform](https://img.shields.io/badge/Platform-Windows%2010%2F11%20x64-0078D6?style=flat-square)](Cargo.toml)
[![Rust](https://img.shields.io/badge/Rust-2024%20Edition-DEA584?style=flat-square)](Cargo.toml)
[![Dependencies](https://img.shields.io/badge/Crates-1%20(windows--sys)-16A34A?style=flat-square)](Cargo.toml)
[![Binary](https://img.shields.io/badge/Binary-539%20KB%20Standalone-0EA5E9?style=flat-square)](Cargo.toml)
[![Tests](https://img.shields.io/badge/Tests-4%20Passed-22C55E?style=flat-square)](src/main.rs)
[![License](https://img.shields.io/badge/License-MIT-64748B?style=flat-square)](LICENSE)

**[English](#english) · [Bahasa Indonesia](#bahasa-indonesia)**

<code>.\SafeKeyBinder.exe</code>

</div>

---

<a id="english"></a>
## English

**[Features](#en-features) · [Tutorial](#en-tutorial) · [Shortcuts](#en-shortcuts) · [Architecture](#en-architecture) · [FAQ](#en-faq)**

<a id="en-features"></a>
### Features

**SafeKeyBinder** (`Key-Binder`) is built for Windows users and gamers who want deterministic text macros, single-key shortcut remapping, and sequential command automation without third-party runtime overhead or closed-source binaries.

| Category | Technical Details |
| :--- | :--- |
| **Manual Text Macros** | Maps single keys (`F1`–`F24`, letters, digits, Numpad, punctuation) or modifier combinations (`Ctrl`, `Alt`, `Shift`) to single-line or multi-line Unicode text macros via Win32 `SendInput` (`KEYEVENTF_UNICODE`) without modifying the Windows clipboard. |
| **Hotkey Function (Shortcut Remapper)** | Remaps a single trigger key (for example `\`) into any system or application shortcut including `Ctrl`, `Alt`, `Shift`, and `Win`. Includes 9 built-in presets (`Alt + Tab`, `Ctrl + Tab`, `Ctrl + Shift + Tab`, `Ctrl + W`, `Ctrl + T`, `Ctrl + C`, `Ctrl + V`, `Win + D`, `Alt + F4`) plus custom target capture. |
| **Hardware Scan-Code Injection** | Sends `Prefix` keys (such as `/`) and `Suffix` keys (`Enter`, `Tab`, `Space`) via `MapVirtualKeyW(..., MAPVK_VK_TO_VSC)` with `KEYEVENTF_SCANCODE` and a `35 ms` key-down hold so DirectInput and 3D game engines reliably detect chat open/submit events. |
| **Auto-Sequence Runner** | Generates up to `5,000` sequential items from **Letter Range** (`77a`–`77z`, `aa`–`zz`, up to 3 letters), **Number Range** with optional zero-padding (`001`–`050`, up to 8 digits), or **Custom List** (1 item per line), formatted through a `{item}` command template with configurable interval, startup countdown, loop mode, and foreground window guard. |
| **Window Scope & Typing Pause** | Supports **Global** mode or **Window Filter** (`[process] title` or substring match via `EnumWindows` + `GetForegroundWindow`), plus optional **Typing Pause** (default `T`) that suspends manual hotkeys while chatting until `Enter` or `Esc` is pressed. |
| **Zero-Bloat Native Win32 UI** | Built directly on Win32 Common Controls (`CreateWindowExW`, `SysTabControl32`, `SysListView32`) with DPI scaling and an embedded `assets/app.ico` + Common Controls v6 manifest. Compiles to `539 KB` using only `windows-sys` — zero network crates and zero external runtime dependencies. |

<a id="en-tutorial"></a>
### Tutorial & Usage

#### 1. Installation

**Option A — Prebuilt Binary (Recommended)**
1. Download `SafeKeyBinder.exe` (and `SHA256SUMS.txt` if you want to verify the checksum) from [Releases](../../releases).
2. Run `SafeKeyBinder.exe` directly — no installer or runtime needed. On first launch, it creates `SafeKeyBinder.config.xml` next to the executable with two starter examples.

**Option B — Build from Source**
Requires a Rust toolchain (`cargo`) on Windows:

```powershell
git clone https://github.com/Asharuu/Key-Binder.git
cd Key-Binder
cargo test
cargo build --release
```

> Note: [rust-toolchain.toml](rust-toolchain.toml) targets `stable-x86_64-pc-windows-gnullvm` for local LLVM-MinGW builds. If you are building with the standard Windows MSVC toolchain, override it for your shell before running Cargo:
> ```powershell
> $env:RUSTUP_TOOLCHAIN = "stable-x86_64-pc-windows-msvc"
> cargo test
> cargo build --release
> ```
> Or run [build.bat](build.bat) to execute tests, build the release binary, and copy `target\release\SafeKeyBinder.exe` to the project root.

#### 2. Basic Scenario: Text Macro or Shortcut Remap

1. Launch `SafeKeyBinder.exe` and open the **KeyBinder (Hotkey Manual & Function)** tab.
2. Click **`+ Tambah`** to start a new entry.
3. Enter an optional **Label** (for example `Quick Warp` or `Switch App`).
4. Click **`Rekam...`** next to **Tombol Hotkey**, press the trigger key (for example `F8` or `\`), and confirm.
5. Choose **Tipe Aksi**:
   - **Kirim Teks (Macro)**: enter your text, optionally click **`Prefix...`** (e.g. `/` to open in-game chat), and pick a **Suffix** (`Tidak ada`, `Enter`, `Tab`, or `Space`).
   - **Hotkey Function (Shortcut)**: choose a **Preset Cepat** (such as `Alt + Tab — Pindah Aplikasi`) or click **`Rekam Target...`** to record any `Ctrl`/`Alt`/`Shift`/`Win` combination.
6. Click **`Tambah Keybind`**, ensure the row checkbox is checked, then click **`Aktifkan KeyBinder`** in the top-right corner so the status badge switches to **`AKTIF`**.
7. Test your macro safely inside the built-in **Kotak Uji Coba** at the bottom-right before switching to your target app.

#### 3. Advanced Scenario: Auto-Sequence Automation

1. Open the **Auto Sequence (Urutan Otomatis)** tab.
2. Select **Mode Pola**:
   - **Rentang Huruf (`a..z` / `aa..zz`)**: set Prefix (e.g. `77`), Start (`a`), End (`z`), and optional Suffix.
   - **Rentang Angka (`1..50`)**: set Prefix, Start, End, and optional zero-pad width (`0`–`8`).
   - **Daftar Manual**: paste one item per line.
3. Click **`Generate Preview`** to inspect the generated queue (first 300 entries displayed; up to `5,000` items supported).
4. Configure execution parameters:
   - **Template (`{item}`)**: e.g. `warp {item}` (the placeholder `{item}` is replaced case-insensitively).
   - **Prefix Key / Suffix**: e.g. `/` + `Enter` (default prefix wait is `120 ms`).
   - **Interval (ms) / Countdown (s)**: e.g. `3500` ms between items and `3` seconds startup countdown.
   - *(Optional)* Enable **Wajib Fokus Window** and enter a process/title keyword (e.g. `Roblox`) so typing pauses automatically if you switch windows.
5. Click **`Mulai Urutan`**, then focus your target window before the countdown finishes.
6. Press **`F6`** anytime to pause/resume, or **`F7`** to stop immediately.

#### 4. Failsafe, Window Filter & Administrator Elevation

- **Window Filter (Manual Keybinds):** Switch **Target Aplikasi** to **Hanya Aplikasi Tertentu**, click **`Refresh`**, and pick the target `[process] title` from the dropdown.
- **UIPI / Elevated Target Apps:** Windows blocks `SendInput` from standard processes into elevated (*Run as Administrator*) games or apps. Click **`Buka sbg Admin`** in the top bar to relaunch SafeKeyBinder with Administrator privileges.
- **Master Toggle:** Press **`Pause`** (customizable) at any time to suspend or resume all manual keybinds globally.

<a id="en-shortcuts"></a>
### Shortcuts & Configuration

| Default Hotkey | Scope | Configurable? | Action |
| :--- | :--- | :---: | :--- |
| `Pause` (Break) | Global | Yes | **Master Toggle** — pauses or resumes all manual keybinds regardless of window filter. |
| `F6` | Global (Auto Sequence) | Yes | **Pause / Resume** the active Auto Sequence queue. |
| `F7` | Global (Auto Sequence) | Yes | **Stop** the active Auto Sequence immediately. |
| `T` *(Optional)* | Target Window | Yes | **Typing Pause** — pauses manual keybinds while typing until `Enter` or `Esc` is pressed. |
| `Esc` | Key Capture Dialog | Fixed | Cancels key recording without saving changes. |

All settings and keybinds are saved atomically (`SafeKeyBinder.config.xml.tmp` → `SafeKeyBinder.config.xml`) beside `SafeKeyBinder.exe` via [src/config.rs](src/config.rs).

<a id="en-architecture"></a>
### Architecture & Performance

```text
SafeKeyBinder/
├── assets/
│   ├── app.ico                  # Embedded multi-resolution app icon
│   └── app.rc                   # Win32 resource script (icon + Common Controls v6 manifest)
├── src/
│   ├── main.rs                  # Win32 entry point, DPI awareness, & 4 unit tests
│   ├── models.rs                # AppConfig, KeybindItem, AutoSequenceConfig, VK formatters
│   ├── config.rs                # Zero-dependency atomic XML serializer & parser
│   ├── hook.rs                  # WH_KEYBOARD_LL hook, physical modifier tracking, worker queue
│   ├── matcher.rs               # Pure keybind, scope, master toggle, & typing-pause matching
│   ├── input_sender.rs          # Thread-safe SendInput (Unicode text, scan-code keys, shortcuts)
│   ├── sequence.rs              # Base-26 letter, zero-padded number, & custom list generator
│   ├── auto_seq.rs              # Interruptible Auto Sequence runner + window focus guard
│   ├── win32.rs                 # Foreground window query, EnumWindows, & UAC elevation helper
│   └── ui/
│       ├── mod.rs               # DPI scaling & Win32 control helpers
│       ├── main_window.rs       # Native two-tab Win32 GUI (KeyBinder & Auto Sequence)
│       └── key_capture.rs       # Modal key & modifier capture dialog
├── build.rs                     # Optional windres resource embedding (graceful fallback)
├── build.bat                    # Local test + release build helper
├── Cargo.toml                   # Rust 2024 manifest (windows-sys 0.59 only, opt-level = "z")
└── SafeKeyBinder.exe.manifest   # Microsoft.Windows.Common-Controls v6 manifest
```

1. **Non-Blocking `WH_KEYBOARD_LL` Hook ([src/hook.rs](src/hook.rs)):** The hook callback ignores injected events (`LLKHF_INJECTED` and `LLKHF_LOWER_IL_INJECTED`) to prevent feedback loops, runs in-memory matching only, and dispatches actual input injection to a dedicated `SafeKeyBinder_InputWorker` thread via `Mutex<VecDeque>` + `Condvar` so Windows never times out the hook.
2. **Modifier Hygiene & Scan-Code Injection ([src/input_sender.rs](src/input_sender.rs)):** Before sending a macro or shortcut, `InputSender` releases currently held physical modifier keys (`Ctrl`/`Alt`/`Shift`/`Win`) with a `25 ms` settle delay so a trigger like `Ctrl + F9` does not misfire target shortcuts. Prefix/suffix virtual keys use `KEYEVENTF_SCANCODE` held for `35 ms`.
3. **50 ms Interruptible Sleep Slicing ([src/auto_seq.rs](src/auto_seq.rs)):** Long Auto Sequence intervals (up to 600 s) sleep in `50 ms` chunks checking `stop_requested` and `pause_requested` atomics so `F6` and `F7` react immediately.
4. **Compact Release Profile ([Cargo.toml](Cargo.toml)):** Configured with `opt-level = "z"`, `lto = true`, `codegen-units = 1`, `panic = "abort"`, `strip = true`, and `#![windows_subsystem = "windows"]`, producing a `539 KB` native binary with no console window and `0%` idle CPU usage.

<a id="en-faq"></a>
### FAQ

**Does SafeKeyBinder connect to the internet or bundle hidden dependencies?**
No. Check [Cargo.toml](Cargo.toml) — the sole dependency is `windows-sys` (`Win32_Foundation`, `Win32_Graphics_Gdi`, `Win32_Security`, `Win32_System_LibraryLoader`, `Win32_System_ProcessStatus`, `Win32_System_Threading`, `Win32_UI_Controls`, `Win32_UI_Input_KeyboardAndMouse`, `Win32_UI_Shell`, `Win32_UI_WindowsAndMessaging`). There are no networking crates or telemetry calls anywhere in [src/](src/).

**Why does using Prefix `/` in some games output `//warp`?**
Some games automatically insert `/` into the chat box when you press `/` to open chat. Change your macro text or Auto Sequence **Template** from `/warp {item}` to `warp {item}` while keeping **Prefix** set to `/`.

**Why do my hotkeys stop working inside an elevated game or Task Manager?**
Windows User Interface Privilege Isolation (UIPI) prevents non-elevated applications from injecting input into elevated windows. Click **`Buka sbg Admin`** in the header to relaunch SafeKeyBinder as Administrator.

**Where is my configuration stored?**
In `SafeKeyBinder.config.xml` inside the same folder as `SafeKeyBinder.exe`, making the app portable.

---

<a id="bahasa-indonesia"></a>
## Bahasa Indonesia

**[Fitur Utama](#id-fitur) · [Tutorial](#id-tutorial) · [Shortcut](#id-shortcut) · [Arsitektur](#id-arsitektur) · [FAQ](#id-faq)**

<a id="id-fitur"></a>
### Fitur Utama

**SafeKeyBinder** (`Key-Binder`) dirancang untuk pengguna Windows dan pemain game yang membutuhkan macro teks, pemetaan tombol shortcut (*hotkey remap*), dan eksekusi perintah berurutan secara deterministik tanpa runtime berat atau binary tertutup.

| Kategori | Detail Teknis |
| :--- | :--- |
| **Manual Text Macro** | Memetakan tombol tunggal (`F1`–`F24`, huruf, angka, Numpad, tanda baca) atau kombinasi modifier (`Ctrl`, `Alt`, `Shift`) ke teks Unicode satu baris maupun multi-baris via Win32 `SendInput` (`KEYEVENTF_UNICODE`) tanpa menyentuh isi Clipboard Windows. |
| **Hotkey Function (Remap Shortcut)** | Memetakan satu tombol pemicu (misalnya `\`) menjadi kombinasi shortcut sistem/aplikasi termasuk `Ctrl`, `Alt`, `Shift`, dan `Win`. Dilengkapi 9 preset siap pakai (`Alt + Tab`, `Ctrl + Tab`, `Ctrl + Shift + Tab`, `Ctrl + W`, `Ctrl + T`, `Ctrl + C`, `Ctrl + V`, `Win + D`, `Alt + F4`) serta perekam target kustom. |
| **Injeksi Hardware Scan-Code** | Mengirim tombol `Prefix` (seperti `/`) dan `Suffix` (`Enter`, `Tab`, `Space`) melalui `MapVirtualKeyW(..., MAPVK_VK_TO_VSC)` dengan flag `KEYEVENTF_SCANCODE` dan durasi tahan `35 ms` agar engine DirectInput dan game 3D mendeteksi pembukaan/pengiriman chat secara konsisten. |
| **Auto-Sequence Runner** | Menghasilkan hingga `5.000` item berurutan dari **Rentang Huruf** (`77a`–`77z`, `aa`–`zz`, maks. 3 huruf), **Rentang Angka** dengan opsi *zero-padding* (`001`–`050`, hingga 8 digit), atau **Daftar Manual** (1 item per baris), menggunakan template `{item}`, jeda antar-item, hitung mundur, loop, dan pengaman fokus jendela. |
| **Filter Jendela & Typing Pause** | Mendukung mode **Semua Aplikasi (Global)** atau **Hanya Aplikasi Tertentu (`WindowFilter`)** berdasarkan `[proses] judul` via `EnumWindows` + `GetForegroundWindow`, plus fitur **Pause saat ketik** (default `T`) yang menjeda hotkey manual saat sedang mengetik chat hingga `Enter` atau `Esc` ditekan. |
| **UI Win32 Native Ultra-Ringan** | Dibangun langsung di atas Win32 Common Controls (`CreateWindowExW`, `SysTabControl32`, `SysListView32`) dengan DPI scaling, ikon `assets/app.ico`, dan manifest Common Controls v6. Ukuran binary hanya `539 KB` dengan satu crate saja (`windows-sys`) — nol library jaringan dan nol runtime eksternal. |

<a id="id-tutorial"></a>
### Tutorial & Penggunaan

#### 1. Instalasi

**Opsi A — Unduh Binary Siap Pakai (Disarankan)**
1. Unduh `SafeKeyBinder.exe` (dan `SHA256SUMS.txt` untuk verifikasi checksum) dari halaman [Releases](../../releases).
2. Jalankan `SafeKeyBinder.exe` langsung tanpa instalasi. Saat pertama kali dibuka, aplikasi otomatis membuat `SafeKeyBinder.config.xml` di folder yang sama berisi dua contoh keybind awal.

**Opsi B — Build dari Source**
Pastikan toolchain Rust (`cargo`) sudah terpasang di Windows:

```powershell
git clone https://github.com/Asharuu/Key-Binder.git
cd Key-Binder
cargo test
cargo build --release
```

> Catatan: [rust-toolchain.toml](rust-toolchain.toml) mengarahkan build lokal ke `stable-x86_64-pc-windows-gnullvm` (LLVM-MinGW). Jika kamu menggunakan toolchain MSVC standar Windows, override variabel environment berikut sebelum menjalankan Cargo:
> ```powershell
> $env:RUSTUP_TOOLCHAIN = "stable-x86_64-pc-windows-msvc"
> cargo test
> cargo build --release
> ```
> Kamu juga bisa menjalankan [build.bat](build.bat) untuk menjalankan unit test, mengompilasi release binary, dan menyalin `target\release\SafeKeyBinder.exe` ke folder utama.

#### 2. Skenario Dasar: Membuat Keybind Teks atau Shortcut Function

1. Jalankan `SafeKeyBinder.exe` dan buka tab **KeyBinder (Hotkey Manual & Function)**.
2. Klik **`+ Tambah`** untuk menyiapkan entri baru.
3. Isi **Label (Opsional)** (contoh: `Warp Cepat` atau `Pindah Aplikasi`).
4. Klik **`Rekam...`** di sebelah **Tombol Hotkey**, tekan tombol pemicu (misal `F8` atau `\`), lalu konfirmasi.
5. Pilih **Tipe Aksi**:
   - **Kirim Teks (Macro)**: tulis teks macro, atur **`Prefix...`** bila perlu (misal `/` untuk membuka chat game), dan pilih **Suffix** (`Tidak ada`, `Enter`, `Tab`, atau `Space`).
   - **Hotkey Function (Shortcut)**: pilih dari **Preset Cepat** (misal `Alt + Tab — Pindah Aplikasi`) atau klik **`Rekam Target...`** untuk merekam kombinasi `Ctrl`/`Alt`/`Shift`/`Win` apa pun.
6. Klik **`Tambah Keybind`**, pastikan kotak centang pada baris tersebut aktif, lalu klik **`Aktifkan KeyBinder`** di pojok kanan atas hingga status berubah menjadi **`AKTIF`**.
7. Uji coba hasilnya secara aman di **Kotak Uji Coba** di kanan bawah sebelum berpindah ke aplikasi atau game target.

#### 3. Skenario Lanjutan: Otomasi Urutan (Auto Sequence)

1. Buka tab **Auto Sequence (Urutan Otomatis)**.
2. Pilih **Mode Pola**:
   - **Rentang Huruf (`a..z` / `aa..zz`)**: isi Prefix (misal `77`), Awal (`a`), Akhir (`z`), dan Suffix opsional.
   - **Rentang Angka (`1..50`)**: isi Prefix, Awal, Akhir, dan digit *zero-pad* (`0`–`8`).
   - **Daftar Manual**: ketik atau tempel satu item per baris.
3. Klik **`Generate Preview`** untuk memeriksa hasil urutan (300 item pertama ditampilkan di preview; mendukung hingga `5.000` item).
4. Sesuaikan parameter eksekusi:
   - **Template (`{item}`)**: contoh `warp {item}` (placeholder `{item}` diganti tanpa membedakan huruf besar/kecil).
   - **Prefix Key / Suffix**: contoh `/` + `Enter` (jeda prefix default `120 ms`).
   - **Interval (ms) / Countdown (dtk)**: contoh `3500` ms antar-item dan `3` detik hitung mundur awal.
   - *(Opsional)* Centang **Wajib Fokus Window** lalu isi kata kunci proses/judul (misal `Roblox`) agar pengetikan otomatis tertahan saat kamu berpindah jendela.
5. Klik **`Mulai Urutan`**, lalu arahkan fokus ke jendela target sebelum hitung mundur habis.
6. Tekan **`F6`** kapan saja untuk jeda/lanjut, atau **`F7`** untuk menghentikan urutan seketika.

#### 4. Failsafe, Filter Jendela & Hak Akses Administrator

- **Filter Jendela (Keybind Manual):** Pilih **Hanya Aplikasi Tertentu** pada bagian **Target Aplikasi**, klik **`Refresh`**, lalu pilih `[proses] judul` dari dropdown.
- **UIPI / Aplikasi Administrator:** Windows memblokir `SendInput` dari proses biasa menuju game atau aplikasi yang berjalan sebagai Administrator. Klik **`Buka sbg Admin`** di bagian atas untuk menjalankan ulang SafeKeyBinder dengan izin Administrator.
- **Master Toggle:** Tekan **`Pause`** (dapat diubah) kapan saja untuk menjeda atau mengaktifkan kembali seluruh keybind manual secara global.

<a id="id-shortcut"></a>
### Shortcut & Konfigurasi

| Hotkey Default | Cakupan | Bisa Diubah? | Aksi |
| :--- | :--- | :---: | :--- |
| `Pause` (Break) | Global | Ya | **Master Toggle** — menjeda atau mengaktifkan ulang semua keybind manual di luar filter jendela. |
| `F6` | Global (Auto Sequence) | Ya | **Jeda / Lanjut** antrean Auto Sequence yang sedang berjalan. |
| `F7` | Global (Auto Sequence) | Ya | **Stop** eksekusi Auto Sequence seketika. |
| `T` *(Opsional)* | Jendela Target | Ya | **Typing Pause** — menonaktifkan hotkey manual sementara saat mengetik sampai `Enter` atau `Esc` ditekan. |
| `Esc` | Dialog Rekam Tombol | Tetap | Membatalkan perekaman tombol tanpa menyimpan perubahan. |

Seluruh konfigurasi dan daftar keybind disimpan secara atomik (`SafeKeyBinder.config.xml.tmp` → `SafeKeyBinder.config.xml`) di sebelah `SafeKeyBinder.exe` melalui [src/config.rs](src/config.rs).

<a id="id-arsitektur"></a>
### Arsitektur & Performa

```text
SafeKeyBinder/
├── assets/
│   ├── app.ico                  # Ikon aplikasi multi-resolusi yang disematkan ke .exe
│   └── app.rc                   # Skrip resource Win32 (ikon + manifest Common Controls v6)
├── src/
│   ├── main.rs                  # Entry point Win32, DPI awareness, & 4 unit test
│   ├── models.rs                # AppConfig, KeybindItem, AutoSequenceConfig, formatter VK
│   ├── config.rs                # Serializer & parser XML atomik tanpa dependensi eksternal
│   ├── hook.rs                  # Hook WH_KEYBOARD_LL, pelacakan modifier fisik, antrean worker
│   ├── matcher.rs               # Pencocokan murni keybind, scope, master toggle, & typing pause
│   ├── input_sender.rs          # SendInput thread-safe (teks Unicode, scan-code, & shortcut)
│   ├── sequence.rs              # Generator huruf base-26, angka zero-pad, & daftar manual
│   ├── auto_seq.rs              # Runner Auto Sequence interruptible + penjaga fokus jendela
│   ├── win32.rs                 # Query jendela aktif, EnumWindows, & elevasi UAC Admin
│   └── ui/
│       ├── mod.rs               # Helper skala DPI & kontrol Win32
│       ├── main_window.rs       # Antarmuka Win32 native 2 tab (KeyBinder & Auto Sequence)
│       └── key_capture.rs       # Dialog modal perekam tombol & modifier
├── build.rs                     # Penyematan resource via windres (fallback aman bila absen)
├── build.bat                    # Skrip bantu lokal untuk test + release build
├── Cargo.toml                   # Manifest Rust 2024 (hanya windows-sys 0.59, opt-level = "z")
└── SafeKeyBinder.exe.manifest   # Manifest Microsoft.Windows.Common-Controls v6
```

1. **Hook `WH_KEYBOARD_LL` Non-Blocking ([src/hook.rs](src/hook.rs)):** Callback hook mengabaikan event injeksi (`LLKHF_INJECTED` dan `LLKHF_LOWER_IL_INJECTED`) untuk mencegah loop, hanya menjalankan pencocokan di memori, lalu mengirim tugas pengetikan ke thread terpisah `SafeKeyBinder_InputWorker` via `Mutex<VecDeque>` + `Condvar` sehingga Windows tidak pernah memutus hook karena *timeout*.
2. **Kebersihan Modifier & Injeksi Scan-Code ([src/input_sender.rs](src/input_sender.rs)):** Sebelum mengirim macro atau shortcut, `InputSender` melepaskan modifier fisik yang masih ditekan (`Ctrl`/`Alt`/`Shift`/`Win`) dengan jeda `25 ms` agar pemicu seperti `Ctrl + F9` tidak memicu pintasan yang salah. Tombol virtual Prefix/Suffix memakai `KEYEVENTF_SCANCODE` yang ditahan `35 ms`.
3. **Sleep Slicing Interruptible `50 ms` ([src/auto_seq.rs](src/auto_seq.rs)):** Jeda panjang Auto Sequence (hingga 600 detik) dipecah menjadi potongan tidur `50 ms` yang terus memeriksa atomic `stop_requested` dan `pause_requested` sehingga tombol `F6` dan `F7` merespons seketika.
4. **Profil Rilis Kompak ([Cargo.toml](Cargo.toml)):** Dikonfigurasi dengan `opt-level = "z"`, `lto = true`, `codegen-units = 1`, `panic = "abort"`, `strip = true`, dan `#![windows_subsystem = "windows"]`, menghasilkan binary native `539 KB` tanpa jendela konsol dan penggunaan CPU `0%` saat *standby*.

<a id="id-faq"></a>
### FAQ

**Apakah SafeKeyBinder terhubung ke internet atau memuat library tersembunyi?**
Tidak. Periksa [Cargo.toml](Cargo.toml) — satu-satunya crate adalah `windows-sys` (Win32 GUI, input, proses, dan token elevasi). Tidak ada crate jaringan maupun panggilan telemetri di seluruh [src/](src/).

**Mengapa saat memakai Prefix `/` di beberapa game hasilnya menjadi `//warp`?**
Beberapa game otomatis mengetikkan karakter `/` ke kotak chat ketika tombol `/` ditekan untuk membuka chat. Ubah teks macro atau **Template** Auto Sequence dari `/warp {item}` menjadi `warp {item}` sambil tetap mempertahankan **Prefix** = `/`.

**Mengapa hotkey tidak bekerja di dalam game atau aplikasi yang berjalan sebagai Administrator?**
Mekanisme keamanan Windows UIPI (*User Interface Privilege Isolation*) mencegah proses standar mengirim input ke jendela berizin Administrator. Klik tombol **`Buka sbg Admin`** di bagian atas untuk menjalankan ulang SafeKeyBinder sebagai Administrator.

**Di mana konfigurasi saya disimpan?**
Pada file `SafeKeyBinder.config.xml` di folder yang sama dengan `SafeKeyBinder.exe`, sehingga aplikasi bersifat portabel.

---

<p align="center"><em>“Auditable code does not ask for blind trust — read it, test it, and build it yourself.”</em></p>

## License

MIT — see [LICENSE](LICENSE).
