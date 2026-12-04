# DockPanda — Rencana implementasi browser desktop Rust

## Progres implementasi

Pembaruan terakhir **5 Desember 2026, 04.30 WIB**. Waktu pada baris selesai adalah waktu saat hasilnya dikonfirmasi. PR kerja [DockPanda #1](https://github.com/yogasw/DockPanda/pull/1).

| Pekerjaan | Status | Terakhir diperiksa dan bukti |
|---|---|---|
| Bootstrap repo dan branch `develop`, `master`, `release` | Selesai | 4 Des 2026, 21.21 WIB |
| Push implementasi awal dan buka draft PR ke `develop` | Selesai | 4 Des 2026, 21.37 WIB · [PR #1](https://github.com/yogasw/DockPanda/pull/1) |
| Pin Rust 1.100.1 serta cek core, API, dan SDK | Selesai untuk `5810c00` | 4 Des 2026, 22.25 WIB · [verifikasi CI lulus](https://github.com/yogasw/DockPanda/actions/runs/47363459116), 14 tes Rust, 3 tes SDK, dan 2 tes dashboard |
| Shell desktop, API lokal, dan penyimpanan profil Windows | Lulus uji dasar di Windows | 4 Des 2026, 22.25 WIB · [dua profil, layout dua panel, fullscreen, dan restart lulus](https://github.com/yogasw/DockPanda/actions/runs/47363459116/job/145146863655) |
| Installer Windows 0.1.0 x64, instalasi, versi, startup, dua profil, restart, uninstall | Selesai untuk `5810c00` | 4 Des 2026, 22.25 WIB · [MSI dan EXE Windows x64](https://github.com/yogasw/DockPanda/actions/runs/47363459116/artifacts/15854069364). Smoke test MSI lulus |
| Dashboard Add Server, shortcut, fullscreen, dan layout panel | Lulus tes proxy dan kontrol desktop | 4 Des 2026, 22.25 WIB · [CI untuk layout dua panel dan fullscreen](https://github.com/yogasw/DockPanda/actions/runs/47363459116) lulus. Dashboard sudah diuji dengan API tiruan. Uji GUI dashboard dengan aplikasi terpasang masih terbuka |
| Notifikasi OS, audio per panel, runtime recipe dan Slack nyata | Terbuka | 4 Des 2026, 22.20 WIB · fixture offline tersedia, hasil uji Slack nyata dan izin OS belum ada |
| Panel aplikasi native | Terbuka | 4 Des 2026, 22.20 WIB · backend melaporkan kemampuan belum tersedia |
| Paket desktop Linux dan macOS | Selesai untuk `5810c00` | 4 Des 2026, 22.25 WIB · [Linux DEB/AppImage dan macOS DMG](https://github.com/yogasw/DockPanda/actions/runs/47363459116). Tes startup DEB dan DMG lulus |
| Ekstensi Windows dari folder lokal | Lulus uji Manifest V3 | 4 Des 2026, 22.25 WIB · [content script hanya aktif di profil yang dipilih](https://github.com/yogasw/DockPanda/actions/runs/47363459116/job/145146863655) |
| Batch squash ke master, changelog Gemini, dan publikasi GitHub Releases | Sedang diverifikasi | 4 Des 2026, 22.25 WIB · pengujian lokal menahan publikasi ketika aset remote berubah. Perbaikan dipush pada `ac1944e`. Uji pemasangan SDK dari tarball lulus di [CI terbaru](https://github.com/yogasw/DockPanda/actions/runs/47364726108), bersama Windows dan Linux. Job macOS terbaru masih dalam antrean dan commit aplikasi sebelumnya sudah lulus. Publikasi GitHub dan Gemini belum diuji end-to-end |
| Pairing website (CORS allowlist) untuk API lokal: `GET/PUT /v1/origins`, preflight Private Network Access, origin lain ditolak `origin_not_allowed` | Selesai untuk `50f9edc` | 5 Des 2026, 04.05 WIB · 17 tes Rust lokal, clippy bersih, 4 tes SDK · [CI semua platform lulus](https://github.com/yogasw/DockPanda/actions/runs/47425040888) |
| Shell bawaan baru: halaman awal shortcut, dialog Add server dengan preset wick, Paired websites, error dengan Coba lagi, mobile 360–390 px | Selesai untuk `1408ae7` | 5 Des 2026, 04.15 WIB · uji Chromium 1440×900, 800×600, 390×844, 360×640 terang/gelap, 18 langkah interaksi lulus · [build Windows/Linux/macOS lulus](https://github.com/yogasw/DockPanda/actions/runs/47426950854) |
| Tautan `dockpanda://open?url=…&profile=…` (bagian 3) | Lulus build desktop, uji klik di OS terbuka | 5 Des 2026, 04.25 WIB · validasi di core dengan 3 tes, terdaftar lewat installer dan intent Android · [build Windows/Linux/macOS lulus](https://github.com/yogasw/DockPanda/actions/runs/47426950854). Klik tautan dari browser pada mesin terpasang belum diuji |
| Target mobile Android dan iOS (mode satu halaman) | Sedang diverifikasi | 5 Des 2026, 04.30 WIB · library iOS ter-compile untuk device dan simulator di [CI](https://github.com/yogasw/DockPanda/actions/runs/47426950854). Perbaikan build APK Android dipush pada `d090c32`. Penandatanganan iOS belum ada |
| Dokumentasi VitePress, landing page, halaman tasks, workflow GitHub Pages | Selesai, terbit setelah merge ke `develop` | 5 Des 2026, 04.20 WIB · build docs tanpa dead link, uji Chromium desktop dan 390 px |
| Contoh `examples/wick-launcher` dan integrasi wick (dock Apps, buka di DockPanda, tautan tanpa token) | Selesai | 5 Des 2026, 04.30 WIB · tes konfigurasi xtask lulus, alur Add and open diuji di Chromium terhadap API tiruan |
| Browser dalam aplikasi untuk dashboard: aksi panel `navigate/back/forward/reload/stop`, buka panel pada posisi tertentu, tumpang tindih panel dengan `z` berbeda, event `panel.navigated/title/newWindow`, jendela baru tetap di DockPanda, bridge `window.__DOCKPANDA__` untuk shortcut `dashboard`, SDK `fromWindow/panels.open/navigate`, panduan Build an in-app browser | API, core, dan SDK selesai di branch `feat/in-app-browser`; sisi host desktop ditulis tetapi belum dikompilasi di lingkungan ini (tanpa webkitgtk), jadi belum teruji sampai CI | 5 Des 2026 · tes Rust lokal lulus (core 10, API 20), clippy bersih, 11 tes SDK. Urutan tumpukan antar panel bergantung pada platform dan perlu diverifikasi di tiap OS |
| Situs sebagai aplikasi terpasang (gaya PWA): dialog Add server membaca manifest, judul, ikon, dan warna tema lewat `POST /v1/apps/inspect` (diambil sisi server, batas 5 detik, 2 MB HTML, 512 KB manifest, 256 KB ikon, 5 redirect), shortcut menyimpan `icon` (data URL png/svg/webp/ico, maks 256 KB), `themeColor`, `standalone`, dan opsi `isolated` (profil `app-<nama>`), tile memakai ikon asli dengan warna tema, mode tanpa address bar di shell bawaan, SDK `apps.inspect`, panduan Install a site as an app | Core, API, SDK, dan shell selesai di branch `feat/web-apps` (di atas `feat/in-app-browser`); perintah host `inspect_app` dan `create_shortcut` baru ditulis tetapi belum dikompilasi di lingkungan ini (tanpa webkitgtk), jadi belum teruji sampai CI. Chrome tanpa address bar dijalankan oleh shell bawaan (toolbar tetap 58 px, isinya diganti nama dan ikon aplikasi); jendela OS tersendiri untuk aplikasi belum ada | 5 Des 2026 · tes Rust lokal lulus (core 15, API 31 termasuk server uji lokal untuk fetch nyata), clippy bersih, 14 tes SDK, shell diperiksa di Chromium 1440×900 dan 390×844, terang dan gelap. Klik ikon dari OS dan perilaku pada situs nyata belum diuji |
| Pembaruan di dalam aplikasi di semua platform tanpa secret GitHub baru: modul core `update` (parse dan bandingkan semver, pilih aset per platform: Windows `*_x64-setup.exe` lalu `.msi`, macOS `*_aarch64.dmg`, Linux `.deb` atau AppImage, Android `.apk`, baca `SHA256SUMS-<platform>`, verifikasi SHA-256), unduhan terverifikasi di crate API (hanya HTTPS ke host GitHub, batas 600 MB, file dihapus bila hash tidak cocok atau checksum tidak ada), perintah host `check_update`, `pending_update`, `install_update` dengan event `update-progress` dan `update-available`, pengecekan harian saat start, `[update] repo` di launcher.toml untuk fork, item menu Update dengan titik penanda dan dialog progres di shell, panduan Updates | Core, API, xtask, dan shell selesai di branch `feat/updater` (di atas `feat/web-apps`). Kode host (`updater.rs`, perintah desktop dan mobile) belum dikompilasi di lingkungan ini (tanpa webkitgtk), jadi belum teruji sampai CI. Android hanya membuka halaman rilis karena pemasang paket sistem butuh plugin yang belum ada; iOS tidak didukung. Integritas = HTTPS + SHA256SUMS dari rilis yang sama, jadi tidak melindungi dari pihak yang bisa menerbitkan rilis | 5 Des 2026 · tes Rust lokal lulus (core 27 termasuk 12 tes update, API 37 termasuk 6 tes unduhan dengan sumber palsu, xtask 4), clippy bersih, shell diperiksa di Chromium 1440×900 dan 390×844, terang dan gelap, dengan mock preview (badge, menu, dialog, progres, gagal checksum, sudah terbaru). Pemasangan nyata per OS belum diuji |
| Shell bawaan berpusat pada aplikasi: rail aplikasi di kiri (bar bawah di jendela sempit) dengan ikon asli, penanda aktif, Home dan Tambah; header menampilkan aplikasi aktif, chip profil (popover kustom, bukan `<select>`), back/reload, dan menu ⋮; menu ⋮ kini popover yang tidak meninggalkan aplikasi (Home, Add server, Profiles, Show address bar, Create desktop shortcut, Local API, Updates, Fullscreen, About) dan panel disembunyikan selama popover/dialog terbuka; aplikasi tanpa address bar secara bawaan, opsi per aplikasi `showAddressBar` (core, API create/update, SDK, OpenAPI); profil aplikasi dapat diganti dari header (`update_shortcut`) atau dibuat sendiri lewat `isolated`; tautan `dockpanda://open?shortcut=<uuid>` dan perintah host tepercaya `create_desktop_shortcut` (Windows `.url`, Linux `.desktop` di menu aplikasi dan `~/Desktop`, macOS `.webloc`; mobile menjawab tidak tersedia); panel halaman di Windows tidak lagi memakai pinch dan hotkey zoom bawaan WebView2 (`SetIsPinchZoomEnabled(false)`, zoom control mati; dependensi `webview2-com` dan `windows-core` hanya Windows, versi yang sudah terkunci), sehingga pinch touchpad sampai ke halaman; panel About berisi versi, platform, Check for updates → Update now dengan progres, Reinstall this version (`install_update{reinstall}` memakai unduhan terverifikasi yang sama, rilis dicari lewat tag versi berjalan) dan tautan catatan rilis/dokumen/sumber, titik pembaruan di tombol ⋮ dari event `update-available`; host menggeser panel ke kanan selama rail tampil (`--rail-w` 64 px, `--bar-h` 56 px di ≤640 px, sinkron dengan `chrome_insets` di desktop.rs) | Core, API, SDK, shell, dan dokumen selesai di branch `feat/app-shell` (di atas develop). Kode host (offset panel, pinch WebView2, `update_shortcut`, `create_desktop_shortcut`, `app_info`, reinstall, penanganan tautan shortcut) ditulis tetapi belum dikompilasi di lingkungan ini (tanpa webkitgtk), jadi belum teruji sampai CI. Titik belum-dibaca di rail sudah dirender tetapi host belum mengirim event `shortcut-unread`; aplikasi Linux AppImage memakai path `$APPIMAGE` | 5 Des 2026 · tes Rust lokal lulus (core 38 termasuk parser tautan shortcut dan pembangun file shortcut OS, API 36 termasuk jalur reinstall, xtask 4), clippy bersih, tes SDK, shell diperiksa di Chromium 1440×900, 800×600, 390×844 terang dan gelap (Home, aplikasi tanpa address bar, address bar aktif, menu ⋮ di atas aplikasi, popover profil, dialog Add server, panel About dengan progres pembaruan). Klik shortcut OS dan penempatan panel di tiap OS belum diuji |
| Startup time and memory measurement on CI runners | In progress | 5 Dec 2026 · `scripts/measure-startup.py` runs in the Windows MSI, Linux DEB and macOS DMG smoke steps: first launch after install, then 10 warm launches (median and maximum to `/health` 204 and to a visible main window), total RAM of the app plus WebView processes when idle and with two profiles showing one local page each. Writes `perf-<os>.json` and a step summary with the runner image and specs; the 2 s warm-median target is reported, not enforced. Verified locally against a fake app only; real runner numbers pending the first CI run on `feat/measure-and-devices` · see `docs/project/ci-measurements.md` |
| Cold vs warm Actions cache measurement | In progress | 5 Dec 2026 · `.github/workflows/measure-cache.yml` (manual) runs the `pr-check` jobs twice on one ref, first with a unique Rust cache key suffix, then with the normal key, and writes a duration table to the step summary. Pending a first dispatch on GitHub · see `docs/project/ci-cache.md` |
| Android install and launch on a device | In progress | 5 Dec 2026 · job `android-emulator` builds an x86_64 debug APK, installs it on an API 34 x86_64 emulator (`reactivecircus/android-emulator-runner` pinned by full SHA), launches it, waits for the displayed activity or `/health`, and uploads a screenshot and logcat. Pending the first CI run; a physical device is still untested |


Status spesifikasi implementasi untuk Luna. Prioritas pengiriman adalah core Rust, kontrak API, SDK, alat build, dan shell browser minimal. Bagian 11–17 menetapkan urutan kerja dan cara evaluator menerima hasil. Skenario produk di bagian 4–9 menjadi pengujian kemampuan spesifik. Target rilis mencakup Windows, macOS, dan Linux. Windows menjadi platform prototipe pertama. Dukungan per OS dan kompatibilitas ekstensi akan ditandai setelah pengujian pada perangkat target.

## 1. Pengalaman pengguna

Saat aplikasi dibuka untuk pertama kali, kursor berada di kolom alamat. Pengguna mengetik URL, menekan Enter, lalu halaman terbuka di profil lokal `default`. Toolbar menyediakan kembali, maju, muat ulang, alamat halaman aktif, dan pemilih profil. Alur ini berjalan tanpa akun layanan, konfigurasi integrasi, atau koneksi ke backend aplikasi.

Pengguna bisa membuat profil seperti `kantor` dan `pribadi`, lalu membuka situs yang sama di dua jendela sekaligus. Jendela menampilkan nama profil yang aktif. Cookie, penyimpanan situs, dan login mengikuti profil saat aplikasi dibuka kembali, sepanjang sesi masih berlaku di sisi situs.

## 2. Arsitektur dan target platform

Inti Rust mengelola profil, jendela, validasi URL, dan operasi membuka halaman. Toolbar lokal serta API memanggil operasi Rust yang sama. Konten situs dibuka sebagai halaman utama webview. Inti Rust memeriksa setiap perintah native. Halaman utama yang dipasangkan menerima bridge terbatas sesuai izin pengguna. Profil memakai ID internal stabil agar perubahan nama tampilan tidak memutus sesi.

Tauri + Wry menjadi kandidat awal. Pemilihan mesin final mengikuti uji profil, ekstensi, dan Slack interaktif beserta notifikasi dan suara pada fase prototipe.

| Target | Mesin untuk prototipe | Hal yang harus dibuktikan |
|---|---|---|
| Windows | WebView2 | Dua profil persisten dan ekstensi Chrome dari folder lokal |
| macOS 14+ | WKWebView | Penyimpanan terpisah per profil dan pemulihan sesi. Versi 14 adalah usulan minimum untuk penyimpanan persisten bernama |
| Linux | WebKitGTK | Direktori data per profil, navigasi, dan startup pada Wayland serta X11 |

## 3. Kontrak integrasi v1

Aplikasi lokal dapat memanggil `open({ url, profile? })` melalui HTTP di alamat loopback perangkat pengguna. Pengaturan browser menampilkan alamat API dan menyediakan token lokal yang dapat dicabut. Wick dan aplikasi lain memakai kontrak yang sama. Alamat loopback pada server jarak jauh menunjuk ke server itu sendiri.

| Operasi | Perilaku |
|---|---|
| `POST /v1/windows` | Menerima JSON dengan URL absolut HTTP(S) dan ID profil opsional. Setiap permintaan yang berhasil membuat satu panel web di dalam jendela utama launcher |
| Profil dihilangkan | Gunakan profil lokal `default` |
| Berhasil | HTTP 201 setelah panel dibuat dan navigasi dimulai. Respons memuat `windowId` dan `profile`. Halaman dapat menampilkan kesalahan jaringan setelah itu |
| Gagal | 400 untuk input tidak valid, 401 untuk token salah atau kosong, 404 untuk profil yang tidak dikenal, 500 jika pembuatan jendela gagal. Respons memuat kode kesalahan yang stabil |

Contoh permintaan untuk klien yang sudah memiliki token lokal:

```http
POST /v1/windows HTTP/1.1
Authorization: Bearer <token-lokal>
Content-Type: application/json

{"url":"https://example.com","profile":"kantor"}
```

Contoh respons:

```json
{"windowId":"win-42","profile":"kantor"}
```

API menerima koneksi hanya melalui loopback dan memeriksa token sebelum menjalankan operasi. Situs yang sedang dibuka tidak memperoleh token, akses shell, atau akses ke data profil lain. Usulan untuk tombol di situs eksternal adalah tautan `launcher://open?url=...`. OS membuka aplikasi yang terdaftar, lalu aplikasi memvalidasi URL tujuan dan memakai profil default. Jalur ini dapat digunakan saat layanan HTTP lokal belum berjalan. Verifikasi registrasi dan perilaku klik pada tiap OS sebelum dirilis.

## 4. Ekstensi Chrome

Target percobaan pertama adalah memuat satu ekstensi Manifest V3 dari folder yang berisi `manifest.json`. Pemasangan melalui Chrome Web Store, pembaruan otomatis, dan cakupan API ekstensi adalah kemampuan terpisah yang harus diverifikasi.

| Platform | Kemampuan kandidat awal | Rencana pengujian |
|---|---|---|
| Windows | Tauri menyediakan opsi WebView2 untuk memuat ekstensi Chrome yang sudah diekstrak | Uji pemuatan dari folder, content script, penyimpanan, service worker, serta tombol dan popup jika dipakai ekstensi |
| macOS | Tauri tidak menyediakan pemuatan folder ekstensi Chrome melalui WKWebView | Jika paket Chrome yang sama dibutuhkan di sini, uji kandidat mesin berbasis Chromium |
| Linux | Jalur ekstensi Tauri/WebKitGTK memuat modul native Linux berformat `.so` | Uji kandidat Chromium untuk menjalankan paket Manifest V3 yang sama |

Pemasangan dilakukan dari pengaturan lokal oleh pengguna. Tampilkan izin yang diminta dan profil tujuan. Uji aktif/nonaktif, hapus, restart, dan pastikan ekstensi yang dipasang untuk profil kantor hanya berjalan di profil itu. Catat hasil per ekstensi, versi mesin, fitur, dan OS.

**Keputusan sebelum memilih mesin.** Jika persyaratannya mencakup paket ekstensi Chrome yang sama pada ketiga OS, bandingkan prototipe webview sistem dengan kandidat berbasis Chromium memakai paket uji yang sama. Pilih setelah menguji API yang benar-benar dipakai, antarmuka ekstensi, ukuran distribusi, RAM, dan jalur pembaruan mesin. Dukungan Chrome Web Store perlu pembuktian tersendiri.

Referensi implementasi: [Wry dan platform desktop](https://docs.rs/wry/latest/wry/) · [Tauri WebviewBuilder, profil dan ekstensi](https://docs.rs/tauri/latest/tauri/webview/struct.WebviewBuilder.html).

## 5. Tahapan dan kriteria selesai

1. **Prototipe mesin.** Jalankan satu URL di tiap OS. Buka dua akun uji pada situs yang sama dalam dua profil, tutup seluruh proses, lalu cek akun setelah restart. Jalankan pengujian ekstensi di atas sebelum menetapkan mesin final. Catat waktu dari peluncuran hingga kolom alamat siap diketik dan RAM total proses dengan satu serta dua profil.
2. **Browser mandiri.** Sediakan kontrol navigasi minimal untuk penggunaan mandiri, pembuatan dan pemilihan profil, jendela baru, serta pesan kesalahan navigasi. Uji redirect, tombol kembali/maju, login dan popup pada situs sasaran. Catat alur SSO yang dibatasi penyedia.
3. **API dan integrasi.** Uji contoh permintaan dari aplikasi lokal generik, termasuk dua permintaan bersamaan, profil yang salah, dan token yang dicabut. Uji klik tautan dari halaman web ketika browser tertutup dan ketika sudah berjalan.
4. **Distribusi.** Pasang paket pada mesin bersih untuk tiap OS. Ulangi pengujian navigasi, profil, dan API pada paket terpasang. Terbitkan daftar versi OS, runtime, dan ekstensi yang benar-benar lulus.

Rilis dasar siap ketika pengguna di ketiga OS bisa membuka URL langsung, mempertahankan dua sesi terpisah, dan membuka jendela melalui klien API independen. Kemampuan ekstensi dicantumkan sesuai matriks pengujian.

## 6. Jendela aplikasi di dalam dashboard

Saat pengguna membuka dashboard yang sudah dipasangkan dan mengeklik ikon, launcher menampilkan panel interaktif di dalam jendela utamanya. Dashboard mengatur posisi, ukuran, urutan tumpuk, minimize dan restore panel. Klik kedua pada ikon mengaktifkan panel yang sudah terbuka. Ikon untuk aplikasi dengan beberapa jendela menampilkan pemilih judul. Pengguna tetap berada di workspace saat beralih panel.

| Target | Isi panel dan interaksi yang harus berfungsi |
|---|---|
| WhatsApp Web atau Slack Web | Webview milik launcher mengikuti batas panel dan profil lokal. Pengguna bisa mengetik, menggulir dan berpindah panel. |
| VS Code desktop | Tampilkan jendela aplikasi asli yang dipilih. Pengguna bisa mengedit dan menyimpan dokumen langsung dari panel. |
| File Explorer | Tampilkan jendela folder yang dipilih. Pengguna bisa membuka folder dan menggulir daftar dari panel. |
| Slack atau WhatsApp desktop | Jalankan pengujian per aplikasi dan OS sebelum mengaktifkan opsi desktop pada dock. |

### Integrasi dan kelayakan

Dashboard membaca katalog aplikasi yang diizinkan dan meminta launcher memasang target pada slot melalui operasi usulan `openPanel(target, slotId)`. Dashboard mengirim perubahan geometri dan visibilitas. Launcher mengembalikan ID panel dan status. Origin dashboard memerlukan pairing untuk mengakses katalog dan jendela desktop pilihan pengguna. Hak akses berakhir saat pairing dicabut atau halaman berpindah origin.

Uji child webview untuk konten web. Untuk aplikasi desktop, lakukan prototipe Windows yang menempatkan jendela aplikasi di dalam host. Jika embedding langsung gagal, evaluasi tangkapan jendela lokal dengan penerusan input yang dibatasi ke jendela pilihan. Ukur latensi dan periksa fokus keyboard, menu, dialog, DPI serta pemulihan jendela ketika launcher ditutup. Pada macOS dan Linux, lakukan penilaian tersendiri per backend dan izin OS. Jika target belum didukung, tampilkan status di panel. Membuka jendela eksternal hanya tersedia sebagai tindakan terpisah yang dipilih pengguna.

### Kriteria penerimaan workspace

- [ ] Klik WA Web, ketik pesan draf, resize panel, lalu pindah ke panel lain dan kembali. Profil dan isi panel tetap sesuai.
- [ ] Klik VS Code desktop, edit serta simpan file uji. Buka panel Explorer dan masuk ke subfolder tanpa berpindah keluar dari launcher.
- [ ] Saat dua jendela aplikasi sudah terbuka, pilih salah satu. Input hanya sampai ke target yang dipilih. Menu dashboard tetap bisa digunakan di atas panel.
- [ ] Uji minimize, restore, close, dialog simpan, dan pencabutan izin. Catat hasil per aplikasi serta OS. Tandai fitur panel native tersedia hanya setelah interaksi di dalam launcher lulus pada kombinasi tersebut.

## 7. API dashboard, shortcut server, dan fullscreen

Launcher menyediakan fungsi dan event. Dashboard bebas menentukan UI untuk Add Server, dock, menu dan pengaturan. Dalam mode dashboard tampilkan URL tujuan dengan kontrol launcher seminimal mungkin. Sediakan cara lokal untuk keluar dari fullscreen dan mencabut pairing.

Alur Add Server: pengguna mengisi URL serta nama, dashboard menyimpan shortcut lokal, lalu membukanya dengan opsi fullscreen. Shortcut menyimpan ID, URL, nama, profil dan preferensi tampilan. Shortcut yang disematkan dapat dibuka kembali setelah restart. URL baru dibuka dengan hak halaman biasa. Pairing dilakukan terpisah untuk setiap origin yang ingin memakai bridge. Shortcut desktop OS opsional dapat merujuk ke ID tersimpan.

| Fungsi usulan pada bridge | Hasil |
|---|---|
| `shortcuts.create({name, url, profile?, fullscreen?})`, `list()`, `update(id, changes)`, `remove(id)` | Kelola daftar server dan aplikasi lokal. Profil bawaan adalah default. |
| `shortcuts.open(id, options?)` | Membuka target atau mengaktifkan panel yang sudah ada. Opsi per panggilan dapat mengganti preferensi fullscreen untuk pembukaan itu. Mengembalikan ID panel. |
| `panels.focus(id)`, `panels.hide(id)`, `panels.show(id)`, `panels.close(id)` | Atur siklus hidup panel. Hide mempertahankan sesi aktif. Close melepaskan panel. |
| `window.setFullscreen(enabled)`, `panels.maximize(id)` | Fullscreen mengatur jendela launcher di layar OS. Maximize mengisi area dashboard dengan satu panel. |
| `notifications.getPermission(panelId)`, `requestPermission(panelId)`, `setPolicy(panelId, policy)` | Periksa izin, ajukan dialog izin lokal, dan pilih penanganan oleh OS atau dashboard. Keputusan pengguna serta mode senyap tetap berlaku. |
| `audio.setMuted(panelId, value)`, `audio.playCue(soundId)` | Kontrol audio panel atau mainkan bunyi notifikasi terdaftar sesuai izin. Pilih satu sumber bunyi per notifikasi. |
| `capabilities.get()`, `events.subscribe(types, handler)` | Laporkan dukungan backend dan izin aktual. Kirim perubahan status panel, fullscreen, notifikasi yang tersedia, klik notifikasi, dan badge jika sumber menyediakannya. Sediakan fungsi unsubscribe. |

Web memakai bridge versi v1. Klien lokal memakai HTTP v1 berautentikasi untuk operasi yang sama dan stream event terautentikasi. Gunakan ID panel yang sama dengan field wire `windowId` pada API pembukaan URL. Event disaring per klien, origin, panel, dan profil yang diizinkan. Payload default berisi ID dan tipe event. Preview pesan mengikuti izin serta preferensi privasi. Kembalikan alasan jika izin ditolak atau backend belum mendukung fitur.

Contoh pemakaian dari tombol Add Server pada dashboard yang sudah dipasangkan:

```js
const shortcut = await launcher.shortcuts.create({
  name: "Kantor",
  url: "https://kantor.example",
  fullscreen: true
})
await launcher.shortcuts.open(shortcut.id)
```

### Dock dan ikon notifikasi kustom

Dashboard dapat menyematkan banyak shortcut, termasuk dua shortcut Slack dengan profil berbeda. Setiap shortcut menyimpan nama dan ikon pilihan pengguna melalui field opsional `iconId` pada `shortcuts.create` dan `shortcuts.update`. Dashboard merender dock di luar area konten web sehingga ikon tetap tersedia ketika panel web lain aktif. Launcher mempertahankan kaitan shortcut, panel, dan profil.

Ketika DM Slack masuk, dashboard menerima event untuk profil yang diizinkan, memberi titik pada ikon Slack terkait, dan menampilkan banner dalam aplikasi dengan ikon kustom yang sama. Jika sumber menyediakan jumlah pesan belum dibaca, dashboard boleh menampilkan angka tersebut. Pesan masuk mempertahankan fokus pada panel aktif. Klik banner mengaktifkan panel Slack dan percakapan tujuan. Untuk banner OS, gunakan identitas atau ikon yang diizinkan platform.

Uji penerimaan: pasang ikon kustom pada shortcut Slack kantor, buka panel web lain, lalu kirim DM dari akun uji kedua. Pastikan fokus tetap di web aktif, ikon Slack kantor bertanda, ikon profil lain tetap seperti semula, dan satu klik banner membuka DM yang tepat. Ulangi setelah restart untuk mengecek persistensi ikon.

## 8. Slack di dalam launcher sebagai syarat rilis workspace

Uji Slack Web dalam panel interaktif dengan profil persisten sebagai jalur pertama. Pengguna harus dapat login, membuka channel, membaca dan mengirim pesan dari panel. Evaluasi Slack desktop tertanam jika mesin web gagal memenuhi kebutuhan. Tetapkan dukungan berdasarkan hasil aktual pada tiap backend.

- [ ] Pasangkan dashboard uji dan jalankan alur Add Server melalui API. Restart, buka shortcut yang sama, cek profil dan fullscreen, lalu keluar dari fullscreen lewat API dan kontrol lokal.
- [ ] Gunakan akun uji kedua untuk mengirim DM dan mention. Dengan panel Slack tersembunyi dan launcher tetap berjalan, cek satu banner dan satu bunyi sesuai pengaturan. Ulangi saat launcher diminimalkan. Klik notifikasi dan pastikan launcher membuka kembali panel serta percakapan yang tepat.
- [ ] Uji sumber bunyi Slack dan bunyi yang dikelola launcher secara terpisah, termasuk mute, izin ditolak, mode senyap, serta dua profil. Pastikan pesan satu profil tidak tampil di dashboard profil lain.
- [ ] Uji pengiriman saat koneksi kembali dan saat panel ditutup. Catat dukungan push saat seluruh proses launcher berhenti sebagai kemampuan terpisah per OS. Ukur hasil dengan pesan Slack nyata sebelum menandai fitur tersedia.
- [ ] Pada mesin yang gagal memberikan event, laporkan kemampuan yang terbatas dan evaluasi mesin alternatif sebelum menyatakan integrasi Slack siap.

Referensi pengujian: [Pengaturan notifikasi Slack](https://slack.com/help/articles/201355156-Configure-your-Slack-notifications).

## 9. Integrasi buatan pengembang web

Alur awal tetap singkat. Masukkan URL atau alamat server, buka, lalu pilih Simpan sebagai shortcut. Shortcut biasa langsung berfungsi. Jika server menawarkan integrasi tambahan, pengguna dapat memasangnya untuk profil pilihan. Ikon, nama dan URL tetap bisa digunakan saat recipe dinonaktifkan.

| Pembuat | Antarmuka dan tanggung jawab |
|---|---|
| Pengembang dashboard | SDK JavaScript/TypeScript untuk panel, dock, shortcut, badge, notifikasi dan layout. UI, filter serta tema dashboard ditentukan pembuatnya. |
| Pemilik layanan web | Impor SDK melalui npm atau modul ES browser. Kirim status dari data aplikasi sendiri, misalnya jumlah chat belum dibaca setiap kali berubah. |
| Penulis recipe untuk situs pihak ketiga | Pasang paket integrasi berisi manifest, skrip JS, CSS dan aset opsional. Kode membaca keadaan halaman yang tersedia dan mengirim hasil melalui SDK panel. Penulis memelihara aturan saat situs berubah. |
| Launcher Rust | Menyediakan runtime, dokumentasi versi API, tipe data, contoh, izin, profil, pengiriman event serta kemampuan OS. Laporkan dukungan lewat capability discovery. |

### Distribusi dan batas akses

Pemilik server dapat mengiklankan URL manifest lewat elemen link pada halaman awal. Dashboard juga dapat menawarkan URL manifest secara eksplisit. Saat pemasangan, launcher menampilkan penerbit, versi, daftar origin sasaran dan kemampuan yang diminta. Simpan paket berversi dengan integritas aset yang diverifikasi. Hak baru memerlukan persetujuan. Setelah pengguna menonaktifkan recipe, lepaskan handler dan style terkait. Jalankan JS adapter hanya pada origin panel yang sesuai, dalam konteks terisolasi dengan akses DOM dan API panel yang diizinkan. API desktop serta token dashboard tetap di luar konteks ini.

SDK dapat diterbitkan sebagai paket npm tanpa mengharuskan Node.js berjalan di dalam panel. Manifest mendeklarasikan versi API, domain sasaran, entry JS dan CSS, ikon, serta aset tema atau emoji. Tema mengatur warna dan tampilan. Adapter dapat menampilkan emoji khusus secara lokal. Dukungan mengirim emoji tersebut sebagai pesan mengikuti kemampuan layanan.

### Kontrak usulan untuk recipe

- `ctx.badge.set({count})` mengganti angka absolut untuk instance shortcut dan profil saat ini. Gunakan 0 untuk menghapus badge. Jika hitungan tidak tersedia, kirim status tidak diketahui dan gunakan indikator aktivitas hanya ketika ada event relevan.
- `ctx.notifications.publish({id, title, action})` mengirim notifikasi terpilih dengan ID stabil ke launcher. Kebijakan pengguna menentukan banner dan bunyi. Untuk satu sumber pesan pilih satu jalur notifikasi agar bridge dan notifikasi bawaan tidak menggandakan banner.
- CSS paket diterapkan hanya pada panel target. Event klik notifikasi diteruskan ke adapter untuk membuka percakapan sesuai action lokal pada profil asal. Unload membersihkan listener sebelum memasang ulang adapter.

**Contoh WhatsApp.** Aturan pilihan pengguna menghitung chat pribadi belum dibaca dan melewati grup serta chat yang dibisukan. Untuk dua chat pribadi, satu grup, dan satu chat pribadi yang dibisukan, badge yang diharapkan adalah 2. Setelah salah satu chat dibaca di perangkat lain, badge harus kembali ke 1 setelah sinkronisasi. Uji perubahan tampilan, daftar chat yang hanya dimuat sebagian, reload, dan dua profil. Jika sumber belum cukup untuk menghitung total, laporkan status tersebut. Logika per layanan berada pada recipe.

**Uji SDK.** Buat contoh dashboard dan contoh recipe terpisah menggunakan dokumentasi publik saja. Uji Add Server dari URL biasa, pasang melalui manifest, tema/emoji, filter dan reset badge, klik notifikasi, pencabutan izin serta pembaruan versi. Integrasi dianggap portabel setelah contoh berfungsi tanpa perubahan khusus pada inti Rust. Format dan nama fungsi di atas adalah usulan untuk launcher ini.

Referensi desain: [Dokumentasi recipe Franz](https://github.com/meetfranz/plugins/blob/master/docs/integration.md).

## 10. Pengembangan lanjutan

Pemulihan setelah crash, tray, autostart, dan pengemasan shortcut desktop OS dapat menyusul setelah alur API dan Slack lolos.

## 11. Produk inti dan implementasi referensi

Pengguna installer resmi bisa langsung mengetik URL. Pengembang lain dapat memasang dashboard dari URL atau mengganti seluruh shell bawaan lalu mengompilasi aplikasi dengan identitasnya sendiri. Kedua jalur menggunakan kontrak yang sama. Seluruh logika khusus Slack, WA dan Wick berada pada adapter, recipe atau contoh. Backend desktop penuh tetap menjadi target pengujian tersendiri.

| Komponen yang diserahkan Luna | Batas dan keluaran |
|---|---|
| Cargo workspace dan core Rust | Model profil, shortcut, panel, izin, event dan perintah. Tes core berjalan tanpa GUI atau SDK OS. ID UUID stabil untuk profil/shortcut, ID panel hanya hidup dalam satu sesi. |
| Host desktop Rust | Menghubungkan operasi core ke mesin browser dan OS pada thread UI, serta menangani aktivasi satu instance. Backend mengumumkan fitur yang tersedia beserta alasan jika terbatas. |
| Kontrak, transport, SDK | Simpan OpenAPI v1 dan skema event/manifest berversi di repo. HTTP, bridge dan SDK memakai dispatcher Rust yang sama. SDK TypeScript menyediakan tipe dari kontrak, ESM, dokumentasi dan contoh dalam tarball npm yang bisa dipasang lokal. |
| Shell minimal bawaan | Kolom URL, kembali/maju/reload, profil, akses pengaturan lokal, pintasan keluar fullscreen. Pengguna dapat membuka URL baru pada instalasi bersih tanpa konfigurasi server. |
| Kit shell custom | Sediakan template kecil, konfigurasi build, CLI proyek dan panduan langkah demi langkah untuk mengganti aset web, ikon, nama produk, ID aplikasi, dan halaman awal. Contoh shell berupa dock kecil dengan Add Server. |
| Contoh recipe | Fixture web deterministik untuk badge, toast, suara dan klik. Satu integrasi nyata dipakai untuk evaluasi kompatibilitas. Core tetap dapat diuji ketika layanan pihak ketiga sedang offline. |

### Dua build dari source yang sama

Kontrak CLI yang harus disediakan: `cargo xtask doctor` memeriksa toolchain, dependensi OS dan versi runtime. `cargo xtask dev --config launcher.toml` membuka shell default. `cargo xtask build --config examples/custom-shell/launcher.toml --release` menghasilkan paket lokal varian custom untuk OS host. Sediakan alias xtask di repo, contoh konfigurasi valid, dan daftar path hasil build di output CLI. Toolchain Rust dipin di rust-toolchain.toml, Cargo.lock dicommit. Build SDK memakai satu lockfile JS.

Konfigurasi minimum mencakup `app.id`, `app.name`, `app.icon`, `shell.assets_dir` serta `shell.start_url` opsional. Tolak ID tidak valid atau direktori aset tanpa entry HTML dengan pesan yang menyebut field. Simpan data profil, izin dan kredensial per ID aplikasi. Ganti shell lewat config lalu build dari checkout bersih tanpa mengedit crate core. Uji hasil dengan memutus koneksi ke server Wick. Shell bawaan tetap membuka halaman lokal dan shell custom tetap menampilkan UI bawaannya.

## 12. Kontrak v1 yang harus bisa diuji lintas klien

Pertahankan endpoint sederhana pada bagian 3. Tetapkan tabel ini sebagai kontrak awal untuk operasi yang sebelumnya baru disebut perilakunya. Simpan contoh JSON request, response dan error di samping skema. Perubahan yang memutus kompatibilitas memerlukan versi mayor baru.

| Fungsi SDK | HTTP di bawah /v1 | Hasil yang diharapkan |
|---|---|---|
| capabilities.get, profiles.list/create | GET /capabilities, GET/POST /profiles | Fitur dengan available dan reason. Profil memiliki id dan name. |
| shortcuts.list/create/update/remove/open | GET/POST /shortcuts, PATCH/DELETE /shortcuts/{id}, POST /shortcuts/{id}/open | ID shortcut persisten. Dua pemanggilan open bersamaan untuk shortcut sama mengaktifkan satu panel dalam satu workspace. |
| apps.list, windows.listNative | GET /apps, GET /apps/{appId}/windows | Katalog yang diizinkan, iconId, judul jendela dan aksi yang didukung. Referensi target sesi yang sudah hilang menghasilkan 404. |
| openPanel, panels.list | POST /panels, GET /panels | Target bertipe web dengan url, atau native dengan appId dan nativeWindowId opsional. slotId merujuk slot milik dashboard. Respons panelId merujuk nilai yang sama dengan windowId pada operasi kompatibilitas bagian 3. |
| panels.setLayout | PATCH /panels/layout | Terapkan satu batch per workspace berisi revision dan items dengan id, x, y, width, height, z dan visible. Koordinat CSS pixel relatif area konten. Host menangani DPI. Tolak seluruh batch jika tidak valid. Revisi usang menghasilkan 409. |
| panels.focus/hide/show/maximize/close | POST /panels/{id}/actions | Body action sesuai nama operasi. Close normal menghormati dialog simpan. Hide menjaga sesi. |
| window.setFullscreen | PUT /window/fullscreen | Body enabled boolean. Kembalikan keadaan aktual setelah transisi OS. |
| notifications.getPermission/requestPermission/setPolicy | GET /panels/{id}/notification-permission, POST pada path yang sama, PUT /panels/{id}/notification-policy | Status granted/denied/prompt serta pilihan delivery os/dashboard/silent. |
| audio.setMuted/playCue | PUT /panels/{id}/audio, POST /audio/cues/{id}/play | Mute berlaku per panel. Cue harus terdaftar dan menghormati kebijakan suara pengguna. |
| events.subscribe | GET /events, SSE | Event berisi id, type, timestamp, profileId, panelId opsional dan payload bertipe. Klien bisa unsubscribe. |

Perintah mengembalikan error berbentuk `{"error":{"code":"permission_denied","message":"…"}}`. Gunakan 403 untuk izin kurang, 409 untuk konflik, 422 untuk fitur yang tersedia pada kontrak tetapi tidak didukung backend. Token invalid mengikuti 401 pada bagian 3. Untuk event, definisikan set awal panel.changed, panel.closed, window.fullscreenChanged, badge.changed, notification.received, notification.clicked dan capabilities.changed. Setelah reconnect, muat ulang snapshot panel dan badge melalui GET /panels sebelum merender ulang. Gunakan ID notifikasi stabil agar retry tidak menghasilkan bunyi ganda. Uji izin pada dispatcher sebelum menjalankan perintah. Browser konten umum tetap dapat digunakan tanpa bridge.

## 13. GitHub Actions dan anggaran build

Pasang tiga workflow di repo implementasi. Jalankan perintah build/test yang sama lewat CLI lokal dan CI agar Luna atau evaluator bisa mereproduksi kegagalan di luar Actions. Build development sehari-hari dilakukan lokal. Default berikut adalah anggaran awal, bukan pengukuran atau jaminan tagihan.

| Workflow | Pemicu dan runner | Pekerjaan dan batas awal |
|---|---|---|
| pr-check | pull_request pada branch integrasi. Satu job Ubuntu mengklasifikasikan diff terhadap merge base, kemudian menjalankan pemeriksaan relevan. | Docs saja: validasi contoh/skema yang berubah, lewati kompilasi. Core/API: fmt, clippy dan test --locked untuk crate terkait. SDK: install terkunci, typecheck, tes dan contoh ESM. Perubahan lockfile, dispatcher, atau toolchain memperluas pemeriksaan. Timeout 15 menit. Tidak membuat installer. |
| platform-check | workflow_dispatch dengan satu pilihan OS dan SHA. Gunakan untuk perubahan adapter native, dependensi mesin atau perbaikan platform sebelum merge. | Jalankan build desktop dan smoke test pada OS terpilih. Simpan hasil dan durasi. Timeout awal 30 menit. Sertakan bukti lokal jika GUI interaktif tidak tersedia di runner. |
| release | PR otomatis master → release setelah batch versi masuk ke master. | Validasi dan build otomatis pada opened, synchronize atau reopened. Setelah merge, verifikasi dan publikasikan artefak yang sama secara otomatis sesuai bagian 17. Timeout build awal 45 menit per target. |

1. **Cegah build ganda.** PR menggunakan grup concurrency berdasarkan workflow dan nomor PR dengan cancel-in-progress. Hindari push build kedua pada SHA PR yang sama. Build kandidat memakai grup per PR. Publikasi diserialkan per versi dan tidak dibatalkan di tengah proses. Gunakan satu status PR yang tetap selesai untuk perubahan dokumentasi. Jika classifier gagal, jalankan pemeriksaan penuh Ubuntu. Hindari matriks tiga OS atau cron pada setiap push.
2. **Cache Rust.** Cache unduhan Cargo registry dan git dependencies. Cache artefak kompilasi dependensi secara selektif dengan pemisah OS, arsitektur/target, identitas compiler, profil build, fitur/backend dan digest Cargo.lock. Sertakan konfigurasi build yang memengaruhi ABI. Gunakan cache dependency yang belum berubah ketika source aplikasi berubah. Build dan jalankan tes terhadap checkout saat ini pada hit maupun miss. Cache miss selalu dapat membangun dari awal. Simpan cache kompilasi bersama dari build tepercaya saja, dan jangan izinkan PR menulis namespace release.
3. **Cache JS dan artefak.** Cache unduhan package manager berdasarkan OS serta lockfile. Lakukan instalasi terkunci setiap run. Jangan cache token, profil browser, vault, direktori pengguna, installer akhir atau seluruh target tanpa seleksi ukuran. Simpan artefak diagnosis hanya saat gagal, retensi awal 3 hari. Paket kandidat 7 hari di Actions atau langsung sebagai aset draft release. Promosikan aset kandidat yang sudah diverifikasi terhadap tree hasil merge.
4. **Akses dan pemulihan.** Tetapkan permissions contents:read pada verifikasi. Beri contents:write hanya pada job publikasi release. Build PR tidak menerima kunci tanda tangan. Pin actions pihak ketiga ke commit yang ditinjau. Jika tanda tangan distribusi diperlukan dan kredensial belum tersedia, laporkan artefak unsigned sebagai kandidat internal. Retry hanya job gagal. Rilis ulang harus memverifikasi SHA dan checksum sebelum menggunakan ulang aset.
5. **Ukur penggunaan.** Catat di job summary: kelas perubahan, target, hit/miss, waktu restore, kompilasi, test dan total runner-menit per OS. Pada awal proyek gunakan run yang memang dibutuhkan untuk baseline cold dan warm dengan perubahan source kecil. Target awal PR biasa warm ≤5 menit pada Ubuntu dan docs-only ≤1 menit. Bandingkan median lima run sejenis setelah tersedia. Periksa billing aktual di akun repo untuk menit tertagih dan storage. Batas timeout per job tidak membatasi total bulanan. Tanpa angka budget dari pemilik, pertahankan build native manual dan catat estimasi sebelum memperluas matriks.

Dokumentasi: [Sintaks workflow GitHub Actions](https://docs.github.com/en/actions/reference/workflows-and-actions/workflow-syntax) · [Cache dependensi](https://docs.github.com/en/actions/reference/workflows-and-actions/dependency-caching).

## 14. Urutan kerja Luna dan evaluasi independen

| Tahap | Hasil yang Luna serahkan | Cara evaluator menentukan lulus |
|---|---|---|
| M0 — Risiko mesin | Prototipe Windows dan matriks alternatif dengan versi mesin, OS dan keputusan. Uji awal Slack, ekstensi MV3, LastPass, dan satu panel native. | LastPass dari sumber resmi dengan vault uji: buka UI ekstensi, login/MFA bila diperlukan, unlock, autofill akun dummy pada panel, lock, restart, ulangi pada dua profil. Catat terpisah pemasangan folder, pemasangan lewat store dan update. Jika gagal, catat API yang kurang dan bandingkan kandidat Chromium sebelum mengunci mesin. |
| M1 — Core dan build | Workspace Rust minimal, CLI, penyimpanan berversi, profil, shortcut serta cache CI. | Jalankan tes tanpa GUI. Ulangi setelah restart, dua permintaan bersamaan dan gagal tulis simulasi. State tersimpan atomik, migrasi mempertahankan ID, data profil terpisah. Buktikan PR docs-only melewati kompilasi dan run warm memakai cache. |
| M2 — Kontrak dan SDK | Skema, SDK, dispatcher, transport dan contoh klien independen. | Kirim fixture identik melalui SDK dan HTTP. Bandingkan hasil, error, hak akses serta event. Uji revoke, navigate ke origin lain dan subscription terputus. Jalankan contoh terhadap paket SDK hasil pack. |
| M3 — Shell dan kustomisasi | Dua paket lokal dari checkout sama, konfigurasi serta aset berbeda. | Reviewer mengikuti README pada checkout bersih. Shell standar langsung membuka URL. Shell custom dapat menambah server, menyimpan shortcut, memberi ikon dan fullscreen lewat SDK. Bandingkan commit core kedua build dan jalankan uji UI/UX bagian 15. |
| M4 — Kemampuan tambahan | Adapter panel native, recipe, badge, notifikasi, suara, ekstensi. | Ulangi kasus Slack, WA, VS Code, Explorer dan LastPass pada bagian terkait. Bedakan lulus fixture dari lulus produk nyata. Hasil parsial ditampilkan di capabilities per backend. |
| M5 — Paket dan penerimaan | Installer kandidat tiap platform, checksum, bukti smoke dan laporan penggunaan Actions. | Pasang pada sistem bersih. Uji URL, dua profil, shortcut, fullscreen dan klien API. Uji ulang dukungan platform yang diklaim. Cocokkan checksum unduhan dari GitHub Release yang telah terbit. |

**Format bukti untuk setiap hasil:** ID kasus, commit SHA, target triple, OS dan versi runtime, versi aplikasi/ekstensi, perintah atau langkah, hasil yang diharapkan, hasil nyata, status PASS/FAIL/BLOCKED/UNTESTED dan lokasi bukti. Bukti visual memakai akun serta data uji. Untuk notifikasi, catat event dan audio agar satu pesan dapat diperiksa terhadap satu banner/satu bunyi. Beri status BLOCKED bila akun atau desktop uji belum tersedia. Evaluator mengulang minimal satu happy path dan satu kasus gagal per tahap pada commit yang diserahkan.

**Kinerja runtime:** pada mesin referensi yang dicatat spesifikasinya, ukur 10 peluncuran proses hingga kolom URL menerima input, pisahkan startup pertama setelah instalasi. Laporkan median dan maksimum, RAM total saat idle serta saat dua profil aktif. Ulangi pengukuran dengan halaman lokal yang sama agar jaringan tidak memengaruhi perbandingan. Target awal median startup warm ≤2 detik. Jika hasil melewati target, cantumkan pengukuran per tahap dan perbaikan yang dicoba.

**Keputusan evaluasi:** core dan kit custom dapat diterima setelah M1–M3 lulus. Klaim kompatibilitas produk tertentu memerlukan M4 pada OS yang disebut. Distribusi publik memerlukan bukti paket M5. Simpan keterbatasan beserta langkah reproduksi dan periksa kembali pada rilis berikutnya.

## 15. Desain dan penerimaan UI/UX launcher bawaan

**Arah visual.** Beri ruang terbesar untuk web yang sedang dipakai. Gunakan satu toolbar ringkas dengan navigasi di kiri, kolom alamat fleksibel di tengah, lalu profil dan menu di kanan. Pakai font sistem, ikon dengan bobot garis konsisten, satu warna aksen untuk aksi utama, dan skala jarak 4/8/12/16/24 px. Simpan warna, jarak, radius, dan tipografi sebagai token pada shell agar pembuat varian bisa menggantinya. Ikuti tema terang/gelap OS. Pertahankan ikon asli dan ikon kustom agar aplikasi mudah dikenali pada kedua tema.

| Keadaan | Perilaku yang dilihat dan dirasakan pengguna |
|---|---|
| Baru membuka launcher | Fokus langsung di kolom alamat. Tempel URL dan tekan Enter untuk membuka. Pengaturan lanjutan berada di menu. Saat shortcut sudah ada, tampilkan ikon dan nama yang disimpan pada halaman awal. |
| Menyimpan server | Aksi Simpan shortcut memakai URL dan profil aktif. Nama sudah terisi dan bisa diedit. Ikon serta preferensi fullscreen bersifat opsional. Sesudah disimpan, shortcut langsung bisa diklik dan ditemukan kembali setelah restart. |
| Memakai banyak aplikasi | Shell contoh menaruh dock di satu sisi. Beri penanda bentuk pada aplikasi aktif dan badge terpisah untuk pesan. Saat ruang habis, sediakan overflow yang dapat diakses dengan keyboard. Nama lengkap dan profil muncul saat ikon mendapat hover atau fokus. Dashboard custom boleh menggambar dock sendiri dan memakai mode ringkas agar area web tidak memuat dua dock. |
| Ada DM ketika sedang mengetik | Banner mengikuti preferensi, tidak mengambil fokus dan tidak menggeser panel. Klik banner mengarah ke percakapan pada profil yang tepat. Banner yang ditutup mengembalikan pengguna ke pekerjaan semula. |
| URL gagal dimuat | Pertahankan alamat yang diketik, jelaskan kegagalan secara singkat, dan tampilkan aksi Coba lagi. Loading memberi umpan balik segera. Jendela sempit tetap menyediakan kolom URL dan menu. |
| Fullscreen dan dialog | Sediakan aksi keluar yang dapat ditemukan lewat mouse dan keyboard. Fokus dialog mulai pada kontrol yang relevan dan kembali ke pemicunya saat dialog ditutup. |

**Uji M3.** Dari instalasi bersih, evaluator harus bisa membuka web dengan keyboard, menyimpan shortcut, dan membukanya lagi setelah restart tanpa membaca README. Uji navigasi Tab/Shift+Tab, Enter, fokus terlihat, nama aksesibel tombol ikon, perbedaan status selain warna, teks yang terbaca dalam kedua tema, serta preferensi pengurangan animasi OS. Uji fixture lokal dengan 20 shortcut, nama panjang, dan dua profil yang memakai ikon Slack serupa. Pada ukuran 800×600 dan 1440×900 serta skala desktop 150%, cek toolbar, menu, overflow dan banner agar tidak saling menutupi kontrol penting. Jalankan pengujian banner dengan fixture saat M3 dan ulangi dengan Slack nyata pada M4.

**Bukti evaluasi.** Sertakan cuplikan shell dari build aktual untuk halaman awal, shortcut tersimpan, dock padat dengan badge, dan kondisi gagal muat. Rekam satu alur pendek dari mengetik di panel sampai notifikasi masuk untuk membuktikan fokus tetap di tempat. Cantumkan SHA, OS, tema, ukuran dan skala. Ambil bukti lokal atau dari platform-check yang sudah dijadwalkan. Desain serta uji shell tidak menambah workflow CI rutin.

## 16. Standar codebase DockPanda

**Versi toolchain dan dependensi.** Saat bootstrap dan sebelum membuat kandidat rilis, periksa versi stabil terbaru Rust, Node.js LTS, Tauri/Wry, dependensi langsung Rust dan npm, GitHub Actions, serta runtime WebView yang tersedia pada OS target. Pakai versi stabil terbaru yang kompatibel dan jalankan tes pada versi yang dipilih. Pin Rust secara eksplisit di rust-toolchain.toml dan gunakan pin yang sama di CI. Commit Cargo.lock dan lockfile npm. Pakai instalasi terkunci di CI agar versi yang dibangun sama dengan yang diuji. Jika versi terbaru gagal pada target wajib, dokumentasikan versi yang tertahan, target terdampak, hasil tes dan alasan kompatibilitas. Gunakan PR dependensi yang teruji ke develop dan sertakan perubahannya dalam batch rilis berikutnya.


Gunakan **DockPanda** sebagai nama produk resmi dan **dockpanda** untuk nama executable serta prefiks crate. Nama paket publik SDK dikonfigurasi sesuai namespace yang dimiliki saat publikasi. Proyek turunan bisa mengganti identitas produknya lewat konfigurasi.

| Lokasi | Pemilik tanggung jawab |
|---|---|
| crates/dockpanda-core | Model domain, perintah, event dan aturan izin. Dependensi pada toolkit desktop, HTTP, serta API sistem operasi hanya berada pada adapter masing-masing. |
| crates/dockpanda-host | Entry point desktop, siklus hidup, penyimpanan dan perakitan adapter. Pisahkan backend per OS dalam modul ketika perilakunya berbeda. |
| crates/dockpanda-api | Adapter HTTP dan bridge menuju dispatcher yang sama. Terjemahkan error domain menjadi respons publik di batas transport. |
| contracts/, sdk/, shells/default/, examples/ | Skema lintas bahasa, SDK bertipe, UI bawaan, contoh shell dan recipe. Tes kontrak menjalankan fixture yang sama terhadap HTTP dan SDK. |
| xtask/, docs/, .github/workflows/ | CLI dev/build, panduan pengguna/pengembang serta orkestrasi CI. Perintah lokal dan CI memakai logika build yang sama. |

**Aturan perubahan.** Mulai dengan modul kohesif. Ekstrak crate baru ketika ada batas dependensi atau kebutuhan pengujian tersendiri. Hindari modul utils yang menampung logika domain. Pisahkan model tersimpan, handle native sementara, serta data yang dikirim lewat API. Tipe error memuat konteks operasi dan ID yang aman untuk log. Sediakan tes regresi untuk perubahan kontrak, izin, data persisten atau urutan event. Jalankan rustfmt, clippy dan tes terkait sebelum PR.

**Komentar sebagai bagian dari implementasi.** Gunakan Rustdoc pada API publik untuk menjelaskan perilaku, kondisi error, efek samping dan contoh ketika perlu. Beri komentar lokal untuk keputusan yang sulit disimpulkan dari kode, seperti urutan event sesudah commit, afinitas thread UI, konversi DPI, atau deduplikasi bunyi. Untuk setiap unsafe block, tulis SAFETY yang menyebut invariant konkret dan pihak yang menjaganya. Gunakan TSDoc untuk perilaku SDK yang terlihat oleh konsumen. Saat perilaku berubah, revisi komentar dan tes dalam PR yang sama. Reviewer meminta penyederhanaan jika komentar hanya mengulang nama fungsi.

**Dokumen wajib sejak bootstrap.** README.md menyediakan quick start untuk pengguna dan pengembang. AGENTS.md pada root mencatat peta modul, arah dependensi, perintah build/test per area, definisi selesai, batas perubahan serta tata cara rilis. CONTRIBUTING.md memuat contoh PR, standar komentar dan cara menambah adapter. docs/architecture.md menjelaskan perjalanan satu perintah dari SDK ke core sampai event balik. CHANGELOG.md mempunyai bagian Unreleased dan riwayat versi bertanggal. CI memperbarui Unreleased setelah merge ke develop sesuai bagian 17.1. Dokumen turunan hanya diperlukan jika direktori memiliki aturan berbeda.

## 17. Rilis per batch melalui master

PR fitur dan perbaikan masuk ke `develop`. Selama VERSION tetap, CI menguji perubahan dan memperbarui Unreleased. Ketika batch siap, maintainer menaikkan VERSION di develop. Workflow mengunci SHA develop pada bump itu sebagai Develop-Head. Perubahan yang masuk setelahnya menunggu batch berikutnya.

Bot membuat branch promosi dari master terakhir, menerapkan gabungan perubahan sejak Develop-Head rilis sebelumnya, lalu membuka satu PR `release: v<VERSION>` ke master. PR mencantumkan SHA awal dan akhir serta daftar PR sumber. Gunakan squash merge sehingga master bertambah tepat satu commit per versi. Simpan Develop-Head pada pesan commit tersebut. Periksa perubahan khusus master saat menerapkan batch dan hentikan promosi jika ada konflik. Retry memakai PR yang sama dan memastikan batch sebelumnya sudah selesai.

Setelah squash masuk ke master, workflow otomatis membuka satu PR master → release untuk commit versi tersebut. Build kandidat berjalan di PR ini. Setelah pemeriksaan lulus dan PR digabung sesuai aturan repo, workflow memverifikasi artefak, memberi tag dan menerbitkan GitHub Release. Serialkan promosi versi sampai publikasi selesai agar PR master → release tetap menunjuk batch yang benar.

1. **Satu sumber versi.** File VERSION memuat versi tanpa awalan v. xtask memvalidasi SemVer dan menyuntikkan versi yang sama ke staging build Cargo workspace, lockfile terkait, metadata installer, SDK dan output --version. Manifest sumber yang memerlukan angka statis memakai proses sinkronisasi otomatis yang dapat diuji. Workflow membekukan catatan untuk SHA yang dirilis sesuai bagian 17.1. Operator cukup menaikkan VERSION saat batch siap.
2. **Preflight murah.** PR menuju release memiliki satu jalur pemeriksaan. Pastikan sumber master dari repo yang sama dan Develop-Head cocok dengan batch, VERSION valid dan lebih tinggi dari versi release, dan tag tujuan belum dipakai oleh rilis berbeda. Perubahan tanpa kenaikan VERSION melewati matriks installer. PR biasa tetap melalui pr-check. Release PR menggunakan kembali pemeriksaan yang relevan tanpa memicu matriks yang sama dua kali.
3. **Build kandidat.** Checkout tree integrasi calon merge, rekam tree SHA dan PR head SHA. Jalankan build dan smoke tiap target wajib dengan cache bagian 13. Simpan manifest berisi versi, SHA, platform, nama file, ukuran dan SHA-256 bersama artefak. Unggah sebagai artefak kandidat per run. Build kandidat tidak mendapat hak publikasi.
4. **Promosi otomatis.** Pada push ke release, cocokkan versi, tree hasil merge, dan workflow kandidat sukses dari repo tepercaya. Promosikan hanya artefak yang cocok serta lulus pemeriksaan checksum dan kelengkapan target. Jika kandidat kedaluwarsa atau tree berbeda, otomatis build kandidat pengganti dari SHA merge, lalu lanjutkan. Buat tag v<VERSION> pada SHA merge dan terbitkan GitHub Release beserta paket, checksum serta catatan. Gunakan satu workflow dengan job saling bergantung atau pemanggilan reusable workflow langsung agar kelanjutan tidak mengandalkan event tag buatan bot.
5. **Retry dan selesai.** Kegagalan satu target menahan publikasi final. Rerun memakai hasil sukses yang masih cocok. Tag existing pada SHA lain menghentikan promosi dengan diagnosis. Tag pada SHA yang benar atau draft parsial memungkinkan resume setelah verifikasi aset. Release identik yang sudah terbit menghasilkan no-op sukses. Job akhir mengunduh dan mencocokkan aset publik serta checksum, lalu mencantumkan URL rilis dan hasil per platform.
6. **Uji penerimaan Luna.** Di repo uji, buktikan bump valid, PR tanpa bump, PR diperbarui, satu target gagal lalu retry, kandidat usang, dan promosi diulang. Evaluator memeriksa timeline Actions: PR memulai build, merge yang cocok memakai artefak lama, unduhan --version sama dengan VERSION, dan rilis lengkap tanpa tag atau publish manual.

Uji batch dengan tiga PR fitur pada develop. Sebelum bump, pastikan jumlah PR promosi dan tag baru nol. Setelah bump dan retry, pastikan ada satu PR batch ke master, riwayat master bertambah satu commit, dan satu PR master → release menghasilkan satu versi. Tambahkan fitur keempat setelah bump dan pastikan fitur itu baru tercatat pada versi berikutnya.

Contoh alur Wick untuk v1.20.1 tercatat pada [PR ke master](https://github.com/yogasw/wick/pull/1457) dan [PR lanjutan ke release](https://github.com/yogasw/wick/pull/1458).

Acuan pola pemicu: [workflow release Wick](https://github.com/yogasw/wick/blob/release/.github/workflows/release.yml). Ketentuan paket dan pengujian DockPanda mengikuti bagian 13 dan 17.

### 17.1 Changelog otomatis setelah merge dan halaman GitHub Releases

- Setiap push ke develop memicu rekonsiliasi Unreleased sejak Develop-Head yang tercatat untuk versi terakhir yang terbit (eksklusif) sampai SHA develop tujuan (inklusif). Untuk rilis pertama, mulai dari awal riwayat. Hubungkan commit dengan PR yang sudah digabung, termasuk merge commit, squash dan rebase. Gunakan nomor PR sebagai identitas entri. Sertakan commit langsung dengan SHA jika tidak terkait PR. Abaikan merge promosi dan perubahan pemeliharaan changelog oleh bot.
- Gemini merangkum dampak perubahan dalam bahasa Indonesia berdasarkan judul PR, deskripsi, label dan subjek commit yang relevan. Generator memasang tautan PR atau commit dari Git dan memeriksa bahwa setiap entri memiliki sumber. Jika Gemini gagal, kuota habis, atau keluaran tidak lolos validasi, gunakan judul PR atau subjek commit sebagai catatan. Kunci Gemini disimpan di GitHub Actions Secrets dan hanya dipakai job pada branch tepercaya.
- Bot memperbarui satu PR pemeliharaan untuk CHANGELOG.md dan mengaktifkan auto-merge sesuai aturan repo. Hitung ulang dari riwayat terbaru saat beberapa merge berdekatan. Simpan ringkasan per identitas dan revisi sumber agar retry menghasilkan catatan yang konsisten.
- Saat promosi, hitung daftar final dari Develop-Head versi sebelumnya sampai Develop-Head batch yang dikunci sehingga semua PR sumber tercakup meskipun PR pemeliharaan masih terbuka. Bekukan Markdown per tag dan gunakan teks yang sama untuk bagian versi bertanggal di CHANGELOG.md dan halaman GitHub Releases. Halaman menampilkan versi, tanggal, perubahan beserta tautan sumber, tautan perbandingan bila ada tag sebelumnya, installer tiap platform dan checksum. Merge selanjutnya masuk ke Unreleased berikutnya.
- Uji penerimaan dengan merge biasa, squash, rebase, commit langsung, dua merge berdekatan dan Gemini gagal. Ulangi job, lalu cocokkan daftar PR dan SHA pada rentang rilis dengan entri di kedua tempat. Setiap perubahan tercakup sekali, tautan mengarah ke sumbernya, dan retry menghasilkan isi yang sama.
