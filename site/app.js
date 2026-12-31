(() => {
  "use strict";

  const REPO_URL = "https://github.com/bartutpc/prizel";
  const LATEST_RELEASE_URL = `${REPO_URL}/releases/latest`;
  const API_LATEST_URL = "https://api.github.com/repos/bartutpc/prizel/releases/latest";
  const FALLBACK_VERSION = "v1.3.1";

  // Exact 56 formats across 9 categories matching README.md
  const FORMATS = [
    // Documents & E-Books (9)
    { ext: "pdf", cat: "docs", builtin: true },
    { ext: "docx", cat: "docs", builtin: false },
    { ext: "doc", cat: "docs", builtin: false },
    { ext: "odt", cat: "docs", builtin: false },
    { ext: "rtf", cat: "docs", builtin: false },
    { ext: "md", cat: "docs", builtin: true },
    { ext: "html", cat: "docs", builtin: true },
    { ext: "txt", cat: "docs", builtin: true },
    { ext: "epub", cat: "docs", builtin: false },
    // Spreadsheets (3)
    { ext: "xlsx", cat: "sheets", builtin: false },
    { ext: "ods", cat: "sheets", builtin: false },
    { ext: "xls", cat: "sheets", builtin: false },
    // Presentations (3)
    { ext: "pptx", cat: "slides", builtin: false },
    { ext: "odp", cat: "slides", builtin: false },
    { ext: "ppt", cat: "slides", builtin: false },
    // Images & Vector (9)
    { ext: "png", cat: "images", builtin: true },
    { ext: "jpg", cat: "images", builtin: true },
    { ext: "webp", cat: "images", builtin: true },
    { ext: "bmp", cat: "images", builtin: true },
    { ext: "tiff", cat: "images", builtin: true },
    { ext: "ico", cat: "images", builtin: true },
    { ext: "svg", cat: "images", builtin: true },
    { ext: "heic", cat: "images", builtin: false },
    { ext: "avif", cat: "images", builtin: false },
    // Video (9)
    { ext: "mp4", cat: "video", builtin: false },
    { ext: "mkv", cat: "video", builtin: false },
    { ext: "webm", cat: "video", builtin: false },
    { ext: "mov", cat: "video", builtin: false },
    { ext: "avi", cat: "video", builtin: false },
    { ext: "flv", cat: "video", builtin: false },
    { ext: "wmv", cat: "video", builtin: false },
    { ext: "ts", cat: "video", builtin: false },
    { ext: "gif", cat: "video", builtin: false },
    // Audio (9)
    { ext: "mp3", cat: "audio", builtin: false },
    { ext: "wav", cat: "audio", builtin: false },
    { ext: "flac", cat: "audio", builtin: false },
    { ext: "ogg", cat: "audio", builtin: false },
    { ext: "m4a", cat: "audio", builtin: false },
    { ext: "opus", cat: "audio", builtin: false },
    { ext: "aac", cat: "audio", builtin: false },
    { ext: "aiff", cat: "audio", builtin: false },
    { ext: "wma", cat: "audio", builtin: false },
    // Data (6)
    { ext: "json", cat: "data", builtin: true },
    { ext: "yaml", cat: "data", builtin: true },
    { ext: "toml", cat: "data", builtin: true },
    { ext: "csv", cat: "data", builtin: true },
    { ext: "tsv", cat: "data", builtin: true },
    { ext: "xml", cat: "data", builtin: true },
    // Subtitles (3)
    { ext: "srt", cat: "subtitles", builtin: true },
    { ext: "vtt", cat: "subtitles", builtin: true },
    { ext: "ass", cat: "subtitles", builtin: false },
    // Archive (5)
    { ext: "zip", cat: "archive", builtin: true },
    { ext: "tar.gz", cat: "archive", builtin: true },
    { ext: "tar", cat: "archive", builtin: true },
    { ext: "7z", cat: "archive", builtin: true },
    { ext: "rar", cat: "archive", builtin: false },
  ];

  const CATEGORY_ORDER = [
    "all",
    "docs",
    "sheets",
    "slides",
    "images",
    "video",
    "audio",
    "data",
    "subtitles",
    "archive",
  ];

  const I18N = {
    en: {
      pageTitle: "Prizel — Offline-First File Converter & Local PDF Toolkit",
      toggleLang: "TR",
      badgeSuffix: "100% Offline • MIT",
      "nav.features": "Features",
      "nav.formats": "Formats",
      "nav.pdf": "PDF Tools",
      "nav.cli": "CLI",
      "nav.download": "Download",
      "hero.title": "Convert files & edit PDFs without uploading anything.",
      "hero.subtitle":
        "Prizel is a free, unlimited, 100% offline desktop and CLI alternative to CloudConvert and iLovePDF — built with Rust, Tauri v2, and React 19.",
      "hero.downloadDefault": "Download Prizel",
      "hero.downloadWindows": "Download for Windows (.exe)",
      "hero.downloadLinux": "Download for Linux (.AppImage / .deb)",
      "hero.downloadMac": "Download for macOS (.dmg)",
      "hero.viewGithub": "View on GitHub",
      "hero.noteWindows": "Detected Windows x64 — currently unsigned; verify via SHA256SUMS.txt.",
      "hero.noteLinux": "Detected Linux x64 — .deb, .AppImage, CLI binary, and Arch PKGBUILD available.",
      "hero.noteMac": "macOS builds are not available yet (Windows & Linux are supported today; macOS is planned).",
      "hero.noteMacReady": "Detected macOS — unsigned universal .dmg; first launch may need xattr -cr \"/Applications/Prizel.app\".",
      "trust.noUpload": "No cloud uploads",
      "trust.noLimits": "No file-size or daily limits",
      "trust.noAds": "No ads or sign-ups",
      "trust.sha256": "SHA256 verified releases",
      "tabs.demo": "Demo Video",
      "tabs.convert": "Convert Queue",
      "tabs.pdf": "Built-in PDF Tools",
      "compare.title": "Why Prizel?",
      "compare.subtitle":
        "Skip cloud upload queues and complex terminal flags while keeping complete control over your files.",
      "compare.colOnline": "Online Converters",
      "compare.colCli": "Raw CLI Tools",
      "compare.r1Label": "Privacy",
      "compare.r1Online": "Uploaded to remote servers",
      "compare.r1Cli": "100% local",
      "compare.r1Prizel": "100% local & offline",
      "compare.r2Label": "File size & daily limits",
      "compare.r2Online": "Capped on free tiers",
      "compare.r2Cli": "Unlimited",
      "compare.r2Prizel": "Unlimited",
      "compare.r3Label": "Ads & sign-ups",
      "compare.r3Online": "Often required / ad-supported",
      "compare.r3Cli": "None",
      "compare.r3Prizel": "None (MIT open source)",
      "compare.r4Label": "Engine setup",
      "compare.r4Online": "N/A",
      "compare.r4Cli": "Manual installs & flags",
      "compare.r4Prizel": "Built-in Rust + one-click installer",
      "compare.r5Label": "Batch queue & folders",
      "compare.r5Online": "Often limited or paid",
      "compare.r5Cli": "Requires shell scripting",
      "compare.r5Prizel": "Up to 8 parallel jobs & recursive folders",
      "compare.r6Label": "PDF tools",
      "compare.r6Online": "Uploaded to the cloud",
      "compare.r6Cli": "Separate tools & commands",
      "compare.r6Prizel": "Local merge, extract, split, rotate, images-to-PDF",
      "compare.r7Label": "Architecture",
      "compare.r7Online": "Browser tab",
      "compare.r7Cli": "Terminal only",
      "compare.r7Prizel": "Native Rust + Tauri v2 (no Electron)",
      "features.title": "Built for real offline workflows",
      "features.subtitle":
        "Native performance, zero telemetry, and practical tools for documents, images, media, data, and archives.",
      "f1.title": "100% Local & Pure-Rust Core",
      "f1.desc":
        "Files never leave your device. Pure-Rust SVG rendering (resvg), data, archive, and PDF operations (lopdf) work out of the box.",
      "f2.title": "One-Click Engine Installer",
      "f2.desc":
        "Install missing tools right inside the app — SHA256-verified portable downloads on Windows and single-prompt pkexec installs on Linux.",
      "f3.title": "Built-in PDF Tools",
      "f3.desc":
        "Merge PDFs, extract page ranges, split pages individually, rotate 90°/180°/270°, and combine images into a single PDF offline.",
      "f4.title": "Bounded Parallel Queue",
      "f4.desc":
        "Run up to 8 concurrent jobs with per-job cancellation, real FFmpeg progress, recursive folder drops, and atomic conflict handling.",
      "f5.title": "Smart Media Controls",
      "f5.desc":
        "Downscale-only image resizing, metadata stripping, same-format JPG/PNG/MP4 processing, 1080p/720p/480p video downscaling, and audio muting.",
      "f6.title": "5 Languages & Right-Click Menus",
      "f6.desc":
        "Turkish, English, Spanish, German, and Simplified Chinese UI with Dark/Light themes, plus Windows Explorer, Dolphin, Nautilus, and Thunar menus.",
      "formats.title": "56 Formats Across 9 Categories",
      "formats.subtitle":
        "Search or filter every format supported by Prizel — powered by built-in Rust engines and optional local tools.",
      "formats.searchPlaceholder": "Search formats (e.g. heic, mkv, pdf, 7z)...",
      "formats.legendBuiltin": "Built-in Rust",
      "formats.legendExternal": "Optional local tool",
      "formats.badgeBuiltin": "Rust",
      "formats.badgeExternal": "Tool",
      "formats.empty": "No matching formats found.",
      "cat.all": "All",
      "cat.docs": "Documents & E-Books",
      "cat.sheets": "Spreadsheets",
      "cat.slides": "Presentations",
      "cat.images": "Images & Vector",
      "cat.video": "Video",
      "cat.audio": "Audio",
      "cat.data": "Data",
      "cat.subtitles": "Subtitles",
      "cat.archive": "Archive",
      "download.title": "Download Prizel",
      "download.subtitle":
        "Prebuilt installers are compiled automatically via GitHub Actions and published with SHA256 checksums.",
      "dl.winSub": "NSIS Setup installer (.exe)",
      "dl.winNote":
        'Currently unsigned (no code-signing certificate yet), so Windows SmartScreen may show an "Unknown publisher" prompt. Verify via SHA256SUMS.txt or build from source.',
      "dl.winBtn": "Download .exe",
      "dl.debSub": "System package (.deb)",
      "dl.debBtn": "Download .deb",
      "dl.appSub": "AppImage bundle + standalone CLI binary",
      "dl.appBtn": "Download .AppImage",
      "dl.cliBtn": "Download CLI",
      "dl.archSub": "Build locally using the included PKGBUILD",
      "dl.archBtn": "View PKGBUILD",
      "dl.macSub": "Apple Silicon & Intel (.dmg + CLI)",
      "dl.macNote":
        'Currently unsigned (no Apple Developer notarization yet). If Gatekeeper blocks first launch, run: xattr -cr "/Applications/Prizel.app"',
      "dl.macBtn": "Download .dmg",
      "dl.recommended": "Detected",
      "dl.releaseNotes": "Release notes",
      "dl.allReleases": "All releases",
      "cli.title": "Fast CLI for Scripts & Power Users",
      "cli.subtitle": "Same Rust conversion core directly from your terminal.",
      "cli.copy": "Copy",
      "cli.copied": "Copied",
      "footer.note": "MIT License · Zero telemetry, zero external trackers.",
      "footer.releases": "Releases",
    },
    tr: {
      pageTitle: "Prizel — Çevrimdışı Dosya Dönüştürücü ve Yerel PDF Araçları",
      toggleLang: "EN",
      badgeSuffix: "%100 Çevrimdışı • MIT",
      "nav.features": "Özellikler",
      "nav.formats": "Formatlar",
      "nav.pdf": "PDF Araçları",
      "nav.cli": "CLI",
      "nav.download": "İndir",
      "hero.title": "Dosyalarını yüklemeden dönüştür ve PDF'lerini düzenle.",
      "hero.subtitle":
        "Prizel; CloudConvert ve iLovePDF'e ücretsiz, sınırsız ve %100 çevrimdışı bir masaüstü ve CLI alternatifidir. Rust, Tauri v2 ve React 19 ile geliştirildi.",
      "hero.downloadDefault": "Prizel'i İndir",
      "hero.downloadWindows": "Windows için İndir (.exe)",
      "hero.downloadLinux": "Linux için İndir (.AppImage / .deb)",
      "hero.downloadMac": "macOS için İndir (.dmg)",
      "hero.viewGithub": "GitHub'da İncele",
      "hero.noteWindows": "Windows x64 algılandı — .exe şu an kod imzasızdır; SHA256SUMS.txt ile doğrulayabilirsin.",
      "hero.noteLinux": "Linux x64 algılandı — .deb, .AppImage, CLI ve Arch PKGBUILD seçenekleri mevcut.",
      "hero.noteMac": "macOS derlemesi henüz mevcut değil (şu an Windows ve Linux destekleniyor; macOS planlanıyor).",
      "hero.noteMacReady": "macOS algılandı — imzasız universal .dmg; ilk açılışta xattr -cr \"/Applications/Prizel.app\" gerekebilir.",
      "trust.noUpload": "Buluta yükleme yok",
      "trust.noLimits": "Boyut veya günlük sınır yok",
      "trust.noAds": "Reklam ve üyelik yok",
      "trust.sha256": "SHA256 doğrulamalı sürümler",
      "tabs.demo": "Demo Videosu",
      "tabs.convert": "Dönüştürme Kuyruğu",
      "tabs.pdf": "Yerleşik PDF Araçları",
      "compare.title": "Neden Prizel?",
      "compare.subtitle":
        "Dosyalarının kontrolünü kaybetmeden bulut yükleme sıralarından ve karmaşık terminal komutlarından kurtul.",
      "compare.colOnline": "Online Dönüştürücüler",
      "compare.colCli": "Ham CLI Araçları",
      "compare.r1Label": "Gizlilik",
      "compare.r1Online": "Uzak sunuculara yüklenir",
      "compare.r1Cli": "%100 yerel",
      "compare.r1Prizel": "%100 yerel ve çevrimdışı",
      "compare.r2Label": "Boyut ve günlük limit",
      "compare.r2Online": "Ücretsiz planda kısıtlı",
      "compare.r2Cli": "Sınırsız",
      "compare.r2Prizel": "Sınırsız",
      "compare.r3Label": "Reklam ve üyelik",
      "compare.r3Online": "Çoğunlukla zorunlu / reklamlı",
      "compare.r3Cli": "Yok",
      "compare.r3Prizel": "Yok (MIT açık kaynak)",
      "compare.r4Label": "Motor kurulumu",
      "compare.r4Online": "Gerekmiyor",
      "compare.r4Cli": "Elle kurulum ve parametre",
      "compare.r4Prizel": "Yerleşik Rust + tek tık kurulum",
      "compare.r5Label": "Toplu kuyruk & klasör",
      "compare.r5Online": "Genelde sınırlı veya ücretli",
      "compare.r5Cli": "Betik yazmak gerekir",
      "compare.r5Prizel": "8 paralel iş ve rekürsif klasör",
      "compare.r6Label": "PDF araçları",
      "compare.r6Online": "Buluta yüklenir",
      "compare.r6Cli": "Ayrı araçlar ve komutlar",
      "compare.r6Prizel": "Yerel birleştir, çıkar, böl, döndür, görselden PDF",
      "compare.r7Label": "Mimari",
      "compare.r7Online": "Tarayıcı sekmesi",
      "compare.r7Cli": "Yalnızca terminal",
      "compare.r7Prizel": "Yerel Rust + Tauri v2 (Electron yok)",
      "features.title": "Gerçek çevrimdışı iş akışları için",
      "features.subtitle":
        "Yüksek performans, sıfır telemetri ve belge, görsel, medya, veri ve arşivler için pratik araçlar.",
      "f1.title": "%100 Yerel & Saf Rust Çekirdek",
      "f1.desc":
        "Dosyaların bilgisayarından çıkmaz. Saf Rust SVG (resvg), veri, arşiv ve PDF (lopdf) işlemleri ek kurulum olmadan çalışır.",
      "f2.title": "Tek Tık Motor Yöneticisi",
      "f2.desc":
        "Eksik motorları uygulama içinden kur — Windows'ta SHA256 doğrulamalı taşınabilir indirme, Linux'ta tek şifreyle pkexec kurulumu.",
      "f3.title": "Yerleşik PDF Araçları",
      "f3.desc":
        "PDF birleştirme, sayfa aralığı çıkarma, tek tek bölme, 90°/180°/270° döndürme ve görsellerden tek PDF üretme.",
      "f4.title": "Sınırlı Paralel Kuyruk",
      "f4.desc":
        "Aynı anda 8 iş, tekil iptal, gerçek FFmpeg ilerleme çubuğu, rekürsif klasör bırakma ve güvenli çakışma yönetimi.",
      "f5.title": "Akıllı Medya Kontrolleri",
      "f5.desc":
        "Sadece küçülten görsel boyutlandırma, metadata temizleme, aynı format JPG/PNG/MP4 işleme, 1080p/720p/480p video düşürme ve ses kapatma.",
      "f6.title": "5 Dil & Sağ Tık Menüleri",
      "f6.desc":
        "Türkçe, İngilizce, İspanyolca, Almanca ve Çince arayüz, Koyu/Açık tema; Windows Explorer, Dolphin, Nautilus ve Thunar sağ tık desteği.",
      "formats.title": "9 Kategoride 56 Format",
      "formats.subtitle":
        "Prizel'in desteklediği tüm formatları ara veya filtrele — yerleşik Rust motorları ve isteğe bağlı yerel araçlarla.",
      "formats.searchPlaceholder": "Format ara (ör. heic, mkv, pdf, 7z)...",
      "formats.legendBuiltin": "Yerleşik Rust",
      "formats.legendExternal": "İsteğe bağlı yerel araç",
      "formats.badgeBuiltin": "Rust",
      "formats.badgeExternal": "Araç",
      "formats.empty": "Eşleşen format bulunamadı.",
      "cat.all": "Tümü",
      "cat.docs": "Belgeler & E-Kitap",
      "cat.sheets": "Tablolar",
      "cat.slides": "Sunumlar",
      "cat.images": "Görseller & Vektör",
      "cat.video": "Video",
      "cat.audio": "Ses",
      "cat.data": "Veri",
      "cat.subtitles": "Altyazı",
      "cat.archive": "Arşiv",
      "download.title": "Prizel'i İndir",
      "download.subtitle":
        "Hazır kurulum dosyaları GitHub Actions ile otomatik derlenir ve SHA256 özetleriyle yayınlanır.",
      "dl.winSub": "NSIS Kurulum dosyası (.exe)",
      "dl.winNote":
        'Şu an kod imzasız olduğu için Windows SmartScreen "Bilinmeyen yayımcı" uyarısı gösterebilir. SHA256SUMS.txt ile doğrulayabilir veya kaynaktan derleyebilirsin.',
      "dl.winBtn": ".exe İndir",
      "dl.debSub": "Sistem paketi (.deb)",
      "dl.debBtn": ".deb İndir",
      "dl.appSub": "AppImage paketi + bağımsız CLI binary",
      "dl.appBtn": ".AppImage İndir",
      "dl.cliBtn": "CLI İndir",
      "dl.archSub": "Dahili PKGBUILD ile yerelde derle",
      "dl.archBtn": "PKGBUILD'i Gör",
      "dl.macSub": "Apple Silicon & Intel (.dmg + CLI)",
      "dl.macNote":
        'Şu an imzasızdır (Apple Developer notarization yok). Gatekeeper ilk açılışı engellerse çalıştır: xattr -cr "/Applications/Prizel.app"',
      "dl.macBtn": ".dmg İndir",
      "dl.recommended": "Algılandı",
      "dl.releaseNotes": "Sürüm notları",
      "dl.allReleases": "Tüm sürümler",
      "cli.title": "Betikler ve Güçlü Kullanıcılar için CLI",
      "cli.subtitle": "Aynı Rust dönüştürme çekirdeği doğrudan terminalinde.",
      "cli.copy": "Kopyala",
      "cli.copied": "Kopyalandı",
      "footer.note": "MIT Lisansı · Sıfır telemetri, sıfır dış takipçi.",
      "footer.releases": "Sürümler",
    },
  };

  let currentLang = detectInitialLang();
  let currentCategory = "all";
  let currentSearch = "";
  let releaseVersion = FALLBACK_VERSION;
  let releaseUrls = {
    exe: LATEST_RELEASE_URL,
    deb: LATEST_RELEASE_URL,
    rpm: null,
    appimage: LATEST_RELEASE_URL,
    cli: LATEST_RELEASE_URL,
    dmg: null,
    macosCli: null,
    sha256: LATEST_RELEASE_URL,
    notes: LATEST_RELEASE_URL,
  };
  let releaseSizes = {};
  const detectedOS = detectOS();

  function detectInitialLang() {
    try {
      const saved = localStorage.getItem("prizel-site-lang");
      if (saved === "tr" || saved === "en") return saved;
    } catch (_) {
      // Ignore storage errors in private contexts
    }
    const navLang = (navigator.language || "en").toLowerCase();
    return navLang.startsWith("tr") ? "tr" : "en";
  }

  function detectInitialTheme() {
    try {
      const saved = localStorage.getItem("prizel-site-theme");
      if (saved === "light" || saved === "dark") return saved;
    } catch (_) {
      // Ignore storage errors
    }
    if (window.matchMedia && window.matchMedia("(prefers-color-scheme: light)").matches) {
      return "light";
    }
    return "dark";
  }

  function detectOS() {
    const platformHint =
      (navigator.userAgentData && navigator.userAgentData.platform) ||
      navigator.platform ||
      "";
    const ua = navigator.userAgent || "";
    const combined = `${platformHint} ${ua}`.toLowerCase();
    if (combined.includes("win")) return "windows";
    if (combined.includes("mac") || combined.includes("iphone") || combined.includes("ipad")) return "macos";
    if (combined.includes("linux") || combined.includes("x11")) return "linux";
    return "other";
  }

  function formatMB(bytes) {
    if (!Number.isFinite(bytes) || bytes <= 0) return "";
    return `${(bytes / (1024 * 1024)).toFixed(1)} MB`;
  }

  function t(key) {
    return (I18N[currentLang] && I18N[currentLang][key]) || I18N.en[key] || key;
  }

  function applyTheme(theme) {
    const isLight = theme === "light";
    document.documentElement.classList.toggle("light", isLight);
    const icon = document.getElementById("theme-icon");
    if (icon) icon.textContent = isLight ? "☾" : "☀";
    try {
      localStorage.setItem("prizel-site-theme", theme);
    } catch (_) {
      // Ignore storage errors
    }
  }

  function applyTranslations() {
    document.documentElement.lang = currentLang;
    document.title = t("pageTitle");

    const langBtn = document.getElementById("lang-toggle");
    if (langBtn) langBtn.textContent = t("toggleLang");

    document.querySelectorAll("[data-i18n]").forEach((el) => {
      const key = el.getAttribute("data-i18n");
      if (key) el.textContent = t(key);
    });

    const searchInput = document.getElementById("format-search");
    if (searchInput) {
      searchInput.setAttribute("placeholder", t("formats.searchPlaceholder"));
      searchInput.setAttribute("aria-label", t("formats.searchPlaceholder"));
    }

    const badgeText = document.getElementById("hero-badge-text");
    if (badgeText) badgeText.textContent = `${releaseVersion} • ${t("badgeSuffix")}`;

    updateHeroAndDownloadUI();
    renderFilters();
    renderFormats();
  }

  function updateHeroAndDownloadUI() {
    const primaryBtn = document.getElementById("hero-primary-download");
    const primaryLabel = document.getElementById("hero-primary-label");
    const osNote = document.getElementById("hero-os-note");

    const winCard = document.getElementById("card-windows");
    const debCard = document.getElementById("card-deb");
    const macCard = document.getElementById("card-macos");
    const winTag = document.getElementById("tag-windows");
    const linuxTag = document.getElementById("tag-linux");
    const macTag = document.getElementById("tag-macos");

    if (winCard) winCard.classList.toggle("recommended", detectedOS === "windows");
    if (debCard) debCard.classList.toggle("recommended", detectedOS === "linux");
    if (macCard) {
      macCard.hidden = !releaseUrls.dmg;
      macCard.classList.toggle("recommended", detectedOS === "macos" && Boolean(releaseUrls.dmg));
    }
    if (winTag) winTag.hidden = detectedOS !== "windows";
    if (linuxTag) linuxTag.hidden = detectedOS !== "linux";
    if (macTag) macTag.hidden = !(detectedOS === "macos" && Boolean(releaseUrls.dmg));

    if (primaryBtn && primaryLabel && osNote) {
      osNote.classList.remove("is-warn");
      if (detectedOS === "windows") {
        primaryBtn.href = releaseUrls.exe;
        primaryLabel.textContent = t("hero.downloadWindows");
        osNote.textContent = t("hero.noteWindows");
      } else if (detectedOS === "linux") {
        primaryBtn.href = "#download";
        primaryLabel.textContent = t("hero.downloadLinux");
        osNote.textContent = t("hero.noteLinux");
      } else if (detectedOS === "macos") {
        if (releaseUrls.dmg) {
          primaryBtn.href = releaseUrls.dmg;
          primaryLabel.textContent = t("hero.downloadMac");
          osNote.textContent = t("hero.noteMacReady");
        } else {
          primaryBtn.href = "#download";
          primaryLabel.textContent = t("hero.downloadDefault");
          osNote.textContent = t("hero.noteMac");
          osNote.classList.add("is-warn");
        }
      } else {
        primaryBtn.href = "#download";
        primaryLabel.textContent = t("hero.downloadDefault");
        osNote.textContent = "";
      }
    }

    const setLink = (id, url) => {
      const el = document.getElementById(id);
      if (el && url) el.href = url;
    };
    const setSize = (id, bytes) => {
      const el = document.getElementById(id);
      if (el) el.textContent = formatMB(bytes);
    };

    setLink("btn-windows-exe", releaseUrls.exe);
    setSize("size-windows-exe", releaseSizes.exe);

    setLink("btn-linux-deb", releaseUrls.deb);
    setSize("size-linux-deb", releaseSizes.deb);

    const rpmBtn = document.getElementById("btn-linux-rpm");
    if (rpmBtn) {
      if (releaseUrls.rpm) {
        rpmBtn.href = releaseUrls.rpm;
        rpmBtn.hidden = false;
      } else {
        rpmBtn.hidden = true;
      }
    }

    setLink("btn-linux-appimage", releaseUrls.appimage);
    setSize("size-linux-appimage", releaseSizes.appimage);

    setLink("btn-linux-cli", releaseUrls.cli);
    setSize("size-linux-cli", releaseSizes.cli);

    setLink("btn-macos-dmg", releaseUrls.dmg);
    setSize("size-macos-dmg", releaseSizes.dmg);

    const macCliBtn = document.getElementById("btn-macos-cli");
    if (macCliBtn) {
      if (releaseUrls.macosCli) {
        macCliBtn.href = releaseUrls.macosCli;
        macCliBtn.hidden = false;
      } else {
        macCliBtn.hidden = true;
      }
    }
    setSize("size-macos-cli", releaseSizes.macosCli);

    setLink("link-sha256", releaseUrls.sha256);
    setLink("link-release-notes", releaseUrls.notes);
  }

  function renderFilters() {
    const container = document.getElementById("format-filters");
    if (!container) return;
    container.innerHTML = "";

    CATEGORY_ORDER.forEach((cat) => {
      const count = cat === "all" ? FORMATS.length : FORMATS.filter((f) => f.cat === cat).length;
      const btn = document.createElement("button");
      btn.type = "button";
      btn.className = "filter-btn" + (currentCategory === cat ? " active" : "");
      btn.textContent = `${t(`cat.${cat}`)} (${count})`;
      btn.setAttribute("aria-pressed", String(currentCategory === cat));
      btn.addEventListener("click", () => {
        currentCategory = cat;
        renderFilters();
        renderFormats();
      });
      container.appendChild(btn);
    });
  }

  function renderFormats() {
    const grid = document.getElementById("formats-grid");
    const empty = document.getElementById("formats-empty");
    const countEl = document.getElementById("format-count");
    if (!grid || !empty || !countEl) return;

    const query = currentSearch.trim().toLowerCase().replace(/^\./, "");
    const filtered = FORMATS.filter((f) => {
      if (currentCategory !== "all" && f.cat !== currentCategory) return false;
      if (!query) return true;
      const catLabel = t(`cat.${f.cat}`).toLowerCase();
      return f.ext.toLowerCase().includes(query) || catLabel.includes(query);
    });

    countEl.textContent = `${filtered.length} / ${FORMATS.length}`;
    grid.innerHTML = "";
    empty.hidden = filtered.length > 0;

    filtered.forEach((f) => {
      const chip = document.createElement("div");
      chip.className = "format-chip";

      const top = document.createElement("div");
      top.className = "format-top";

      const ext = document.createElement("span");
      ext.className = "format-ext";
      ext.textContent = `.${f.ext}`;

      const pill = document.createElement("span");
      pill.className = `format-pill ${f.builtin ? "builtin" : "external"}`;
      pill.textContent = f.builtin ? t("formats.badgeBuiltin") : t("formats.badgeExternal");

      top.appendChild(ext);
      top.appendChild(pill);

      const cat = document.createElement("span");
      cat.className = "format-cat";
      cat.textContent = t(`cat.${f.cat}`);

      chip.appendChild(top);
      chip.appendChild(cat);
      grid.appendChild(chip);
    });
  }

  const reducedMotionQuery = window.matchMedia
    ? window.matchMedia("(prefers-reduced-motion: reduce)")
    : null;

  function prefersReducedMotion() {
    return Boolean(reducedMotionQuery && reducedMotionQuery.matches);
  }

  function syncReducedMotion(prefersReduced) {
    document.querySelectorAll("video[autoplay]").forEach((video) => {
      if (prefersReduced) {
        video.removeAttribute("autoplay");
        video.pause();
      }
    });
  }

  function setupTabs() {
    const tabButtons = document.querySelectorAll(".tab-btn[data-tab]");
    const panelDemo = document.getElementById("panel-demo");
    const panelConvert = document.getElementById("panel-convert");
    const panelPdf = document.getElementById("panel-pdf");
    const showcaseVideo = document.getElementById("showcase-video");

    tabButtons.forEach((btn) => {
      btn.addEventListener("click", () => {
        const target = btn.getAttribute("data-tab");
        tabButtons.forEach((b) => {
          const active = b === btn;
          b.classList.toggle("active", active);
          b.setAttribute("aria-selected", String(active));
        });
        if (panelDemo) panelDemo.hidden = target !== "demo";
        if (panelConvert) panelConvert.hidden = target !== "convert";
        if (panelPdf) panelPdf.hidden = target !== "pdf";
        if (showcaseVideo) {
          if (target === "demo" && !prefersReducedMotion()) {
            showcaseVideo.play().catch(() => {});
          } else if (target !== "demo") {
            showcaseVideo.pause();
          }
        }
      });
    });
  }

  function setupCopyButton() {
    const copyBtn = document.getElementById("copy-cli-btn");
    const cliCode = document.getElementById("cli-code");
    if (!copyBtn || !cliCode) return;

    const commands = [
      "cargo install prizel-cli",
      "prizel engines",
      "prizel formats",
      "prizel convert photo.png --to webp --out ./output --quality 90",
      "prizel convert report.docx notes.md --to pdf",
      "prizel convert video.mkv --to mp4 --video-quality high",
    ].join("\n");

    copyBtn.addEventListener("click", async () => {
      try {
        await navigator.clipboard.writeText(commands);
        copyBtn.textContent = t("cli.copied");
        setTimeout(() => {
          copyBtn.textContent = t("cli.copy");
        }, 1600);
      } catch (_) {
        // Silent fallback if clipboard is blocked
      }
    });
  }

  async function fetchLatestRelease() {
    try {
      const response = await fetch(API_LATEST_URL, {
        headers: { Accept: "application/vnd.github+json" },
      });
      if (!response.ok) return;
      const data = await response.json();
      if (typeof data.tag_name === "string" && data.tag_name.trim()) {
        releaseVersion = data.tag_name.trim();
      }
      if (typeof data.html_url === "string" && data.html_url.startsWith("https://github.com/")) {
        releaseUrls.notes = data.html_url;
      }
      const assets = Array.isArray(data.assets) ? data.assets : [];
      assets.forEach((asset) => {
        if (!asset || typeof asset.name !== "string" || typeof asset.browser_download_url !== "string") return;
        const name = asset.name.toLowerCase();
        const url = asset.browser_download_url;
        const size = Number(asset.size) || 0;
        if (name.endsWith(".exe") && name.includes("setup")) {
          releaseUrls.exe = url;
          releaseSizes.exe = size;
        } else if (name.endsWith(".deb")) {
          releaseUrls.deb = url;
          releaseSizes.deb = size;
        } else if (name.endsWith(".rpm")) {
          releaseUrls.rpm = url;
          releaseSizes.rpm = size;
        } else if (name.endsWith(".appimage")) {
          releaseUrls.appimage = url;
          releaseSizes.appimage = size;
        } else if (name === "prizel-linux-x86_64") {
          releaseUrls.cli = url;
          releaseSizes.cli = size;
        } else if (name.endsWith(".dmg")) {
          releaseUrls.dmg = url;
          releaseSizes.dmg = size;
        } else if (name === "prizel-macos-universal") {
          releaseUrls.macosCli = url;
          releaseSizes.macosCli = size;
        } else if (name === "sha256sums.txt") {
          releaseUrls.sha256 = url;
        }
      });

      const badgeText = document.getElementById("hero-badge-text");
      if (badgeText) badgeText.textContent = `${releaseVersion} • ${t("badgeSuffix")}`;
      updateHeroAndDownloadUI();
    } catch (_) {
      // Offline / rate-limited fallback keeps FALLBACK_VERSION and LATEST_RELEASE_URL
    }
  }

  function init() {
    applyTheme(detectInitialTheme());
    applyTranslations();
    syncReducedMotion(prefersReducedMotion());
    if (reducedMotionQuery && typeof reducedMotionQuery.addEventListener === "function") {
      reducedMotionQuery.addEventListener("change", (event) => {
        syncReducedMotion(event.matches);
      });
    }
    setupTabs();
    setupCopyButton();

    const langToggle = document.getElementById("lang-toggle");
    if (langToggle) {
      langToggle.addEventListener("click", () => {
        currentLang = currentLang === "tr" ? "en" : "tr";
        try {
          localStorage.setItem("prizel-site-lang", currentLang);
        } catch (_) {
          // Ignore storage errors
        }
        applyTranslations();
      });
    }

    const themeToggle = document.getElementById("theme-toggle");
    if (themeToggle) {
      themeToggle.addEventListener("click", () => {
        const next = document.documentElement.classList.contains("light") ? "dark" : "light";
        applyTheme(next);
      });
    }

    const searchInput = document.getElementById("format-search");
    if (searchInput) {
      searchInput.addEventListener("input", (event) => {
        currentSearch = event.target.value || "";
        renderFormats();
      });
    }

    fetchLatestRelease();
  }

  if (document.readyState === "loading") {
    document.addEventListener("DOMContentLoaded", init);
  } else {
    init();
  }
})();
