import type { Dictionary } from "./es";

export const en: Dictionary = {
  "meta.title": "rFirma: e-signature without Java, an AutoFirma alternative",
  "meta.description":
    "An AutoFirma alternative with no Java. Sign PDFs with your digital certificate or DNIe on Linux, macOS and Windows, including on the government sites that require AutoFirma. Alpha version.",
  "meta.image.alt":
    "The rFirma logo on a green background with the tagline “Alternativa a AutoFirma” and the domain rfirma.com",

  "notice.aria": "Notice about official ownership",
  "notice.badge": "Notice",
  "notice.official":
    "<strong>rFirma is not an official product of the Public Administration.</strong> It's an independent open-source project under the EUPL 1.2 licence.",

  "nav.aria": "Main navigation",
  "nav.home.aria": "rFirma — home",
  "nav.badge.alpha": "Alpha",
  "nav.how": "How signing works",
  "nav.comparison": "Comparison",
  "nav.install": "Installation",
  "nav.manual": "Manual",
  "nav.transparency": "Transparency",
  "nav.github": "GitHub",

  "lang.aria": "Language",
  "lang.current": "English",
  "lang.es": "Español",
  "lang.ca": "Català",
  "lang.eu": "Euskara",
  "lang.gl": "Galego",
  "lang.en": "English",

  "hero.kicker": "Alternative to AutoFirma",
  "hero.title.line1": "rFirma: native electronic signature,",
  "hero.title.line2": "no Java.",
  "hero.body":
    "No waiting. Desktop application in Rust and React that replaces AutoFirma's Swing interface and local servers, with the Administration's official cryptography.",
  "hero.cta.primary": "Install rFirma",
  "hero.cta.secondary": "See how signing works",
  "hero.trust.oss": "Open source, EUPL 1.2",
  "hero.trust.keys": "The private key never leaves your computer",
  "hero.trust.formats": "CAdES, PAdES, XAdES and FacturaE",
  "hero.trust.langs": "In five languages",
  "hero.trust.mass": "Batch signing of documents",
  "hero.window.title": "rFirma — Solicitud-subvencion.pdf",
  "hero.screenshot.alt":
    "rFirma main window: document viewer, visible signature placement and side signature panel",
  "hero.card.cert.label": "Certificate",
  "hero.card.cert.value": "ADA LOVELACE BYRON",
  "hero.card.cert.issuer": "AC FNMT Usuarios",
  "hero.card.phase.label": "Stage",
  "hero.card.phase.value": "Assembling",
  "hero.card.stamp.label": "Visible signature",
  "hero.card.stamp.value": "Placed on page 3",
  "hero.card.format.value": "PAdES · 2 signatures",

  "formats.aria": "Supported formats and stores",

  "how.kicker": "Step by step",
  "how.title": "How a document gets signed",
  "how.tablist.aria": "Signing steps",
  "how.step1.title": "Document loaded",
  "how.step1.body":
    "rFirma opens the PDF and shows what it contains: pages, size and the signatures it already carries. If there's an earlier one, yours will be a co-signature.",
  "how.step2.title": "Choose certificate",
  "how.step2.body":
    "The list is built from the system stores, the browser profiles and the PKCS#11 modules. Each one says whether it is personal, a representative's or an organisation seal; expired and revoked ones are shown, but can't be used.",
  "how.step3.title": "Enter the PIN",
  "how.step3.body":
    "If the certificate needs one, the PIN is requested in a native dialogue, not a web window, and is wiped from memory as soon as the signature is done.",
  "how.step4.title": "Signature complete",
  "how.step4.body":
    "The signed PDF is saved next to the original, and the summary shows its format.",
  "how.step1.alt": "rFirma with a PDF open that already carries a valid signature",
  "how.step2.alt": "Certificate picker open, with the search box and the available certificates",
  "how.step3.alt": "Native dialog to enter the certificate PIN",
  "how.step4.alt": "PDF signed in PAdES, with the signature summary",

  "pillars.kicker": "Why rFirma",
  "pillars.title": "Four design decisions",
  "pillars.body":
    "It replaces AutoFirma's Swing interface and local servers; the cryptographic engine is the same one, from clienteafirma.",
  "pillars.native.title": "Native performance",
  "pillars.native.body":
    "Desktop app in Tauri v2, Rust and React. No JVM and no local servers listening.",
  "pillars.keys.title": "The private key never leaves the system",
  "pillars.keys.body":
    "Signing happens on your computer, through the system stores and the PKCS#11 modules. Java never sees it.",
  "pillars.crypto.title": "Official cryptography",
  "pillars.crypto.body":
    "CAdES, PAdES, XAdES and FacturaE come from the <code>clienteafirma</code> code, compiled to a native binary with GraalVM.",
  "pillars.stamp.title": "Draggable visible signature",
  "pillars.stamp.body":
    "Place and size the rubric on the page, with a faithful preview. No blind coordinates.",

  "comparison.kicker": "Comparison",
  "comparison.title": "AutoFirma versus rFirma",
  "comparison.head.autofirma": "AutoFirma",
  "comparison.head.rfirma": "rFirma",
  "comparison.java.label": "Java",
  "comparison.java.autofirma": "Required",
  "comparison.java.rfirma": "Not used",
  "comparison.pin.label": "Entering your PIN on Linux",
  "comparison.pin.autofirma": "Java window",
  "comparison.pin.rfirma": "Native dialogue and protected memory",
  "comparison.dnie.label": "DNIe detection",
  "comparison.dnie.autofirma": "At startup",
  "comparison.dnie.rfirma": "Hot-plug",
  "comparison.store.label": "<code>.p12</code> certificates",
  "comparison.store.autofirma": "You pick the file in a dialogue",
  "comparison.store.rfirma": "Its own encrypted store",
  "comparison.stores.label": "Finding certificates",
  "comparison.stores.autofirma": "One store at a time",
  "comparison.stores.rfirma": "All at once, with a search box",
  "comparison.browsers.label": "Browsers on Linux",
  "comparison.browsers.autofirma": "One store: the first one found. No Flatpak or LibreWolf",
  "comparison.browsers.rfirma":
    "Those of the Firefox and Chromium families, native, Snap and Flatpak, at once",
  "comparison.stamp.label": "Visible signature",
  "comparison.stamp.autofirma": "By coordinates",
  "comparison.stamp.rfirma": "Drag it onto the page",
  "comparison.lang.label": "Languages",
  "comparison.lang.autofirma": "Spanish",
  "comparison.lang.rfirma": "Spanish, Catalan, Basque, Galician and English",
  "comparison.os.label": "Operating systems",
  "comparison.os.autofirma": "Windows, macOS, Linux, Android and iOS",
  "comparison.os.rfirma": "Linux, macOS and Windows",
  "comparison.cli.label": "Command line",
  "comparison.cli.autofirma":
    "<code>sign</code>, <code>cosign</code>, <code>listaliases</code> and <code>verify</code>",
  "comparison.cli.rfirma": "The same, plus <code>masssign</code> to sign many documents at once",
  "comparison.updates.label": "Updates",
  "comparison.updates.autofirma": "Manual download",
  "comparison.updates.rfirma": "Automatic",
  "comparison.desktop.label": "Look and feel",
  "comparison.desktop.autofirma": "Java windows",
  "comparison.desktop.rfirma": "Matches your desktop, with light and dark themes",

  "install.kicker": "Installation",
  "install.title": "One repository for your operating system",
  "install.body":
    "rFirma's channels are native repositories. Once your system's is added, security patches install through the package manager.",
  "install.tablist.aria": "Distribution channels",
  "install.copy": "Copy",
  "install.copied": "Copied",
  "install.copy.flatpak.aria": "Copy the Flatpak command",
  "install.copy.apt.aria": "Copy the APT commands",
  "install.copy.dnf.aria": "Copy the DNF commands",
  "install.copy.macos.aria": "Copy the Homebrew command",
  "install.flatpak.body":
    "Recommended for Linux distributions that use neither APT nor DNF. You add Flathub, where the <code>org.gnome.Platform</code> runtime comes from, and rFirma's remote, like any other repository: rFirma then also shows up when you search in GNOME Software. You only need <code>flatpak</code> and <code>xdg-desktop-portal</code> installed.",
  "install.apt.body":
    "For Debian, Ubuntu and derived distributions. Sets up the repository using the modern <code>deb822</code> format with the GPG key verified in <code>/usr/share/keyrings/</code>.",
  "install.dnf.body":
    "For Fedora and RPM-based derivatives. Sets up the repository with strict cryptographic checking of metadata and packages (<code>gpgcheck=1</code> and <code>repo_gpgcheck=1</code>).",
  "install.manual":
    "Detailed steps, key fingerprint and verification are in the manual (in Spanish)",
  "install.uninstall":
    "To leave no rFirma certificate behind in your browser, click <em>Withdraw certificate</em> in the status panel before uninstalling.",
  "install.windows.title": "rFirma for Windows",
  "install.windows.body":
    "Installs for your user only, without administrator rights. It uses the certificates you already have in Windows and updates itself.",
  "install.windows.download": "Download the Windows installer",
  "install.windows.note":
    'Windows will warn you that the installer isn\'t signed: click “More info” and “Run anyway”. To check the download, compare its hash with the one in <code>SHA256SUMS</code>, in the <a href="https://github.com/sgomez/rfirma/releases/latest" target="_blank" rel="noopener noreferrer">Release</a>:',
  "install.macos.title": "rFirma for macOS",
  "install.macos.body":
    "For Apple Silicon Macs with macOS 15.4 or later. Install it with Homebrew or the .dmg. It then updates itself.",
  "install.macos.download": "Download the macOS .dmg",
  "install.macos.note":
    "The first time, macOS won't open it because it isn't signed by Apple. To allow it, run this in Terminal:",

  "transparency.kicker": "Transparency",
  "transparency.title": "All the code, in the open",
  "transparency.body":
    "rFirma is free, auditable software under the <strong>EUPL 1.2</strong> licence. The code and the cryptographic engine live in two public repositories.",
  "transparency.repo1.title": "Application and FFI bridge",
  "transparency.repo1.body":
    '<a href="https://github.com/sgomez/rfirma" target="_blank" rel="noopener noreferrer">sgomez/rfirma</a> holds the Tauri interface (Rust + React), the FFI bridge (<code>rfirma-native-bridge</code>) and the packaging.',
  "transparency.repo2.title": "Original cryptographic engine",
  "transparency.repo2.body":
    'The signing logic consumes the artefacts from <a href="https://github.com/ctt-gob-es/clienteafirma" target="_blank" rel="noopener noreferrer">ctt-gob-es/clienteafirma</a>, compiled into a native library with GraalVM Native Image.',
  "transparency.key.title": "Package signing key",
  "transparency.key.body":
    'Public key at <a href="https://rfirma.com/rfirma.asc">rfirma.asc</a>. Check its fingerprint after downloading it with <code>gpg --show-keys rfirma.asc</code>:',

  "footer.tagline":
    "Native electronic signature for the desktop, with the official cryptographic engine and no Java on your computer.",
  "footer.license": "EUPL 1.2 licence",
  "footer.col.project": "Project",
  "footer.repo": "Repository on GitHub",
  "footer.releases": "Releases",
  "footer.gpg": "Public GPG key",
  "footer.col.origin": "Origin",
  "footer.clienteafirma": "clienteafirma",
  "footer.comparison": "Differences from AutoFirma",

  "notFound.title": "Page not found — rFirma",
  "notFound.description": "The address you opened does not exist on rfirma.com.",
  "notFound.heading": "This page does not exist",
  "notFound.body": "The link may be mistyped, or the page may have moved.",
  "notFound.home": "Back to the home page",
};
