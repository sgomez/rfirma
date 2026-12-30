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
    "A desktop application built in Rust and React that replaces AutoFirma's Java windows and local servers and keeps the Spanish Administration's official cryptography. No waiting.",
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
  "how.step1.title": "Open the document",
  "how.step1.body":
    "rFirma opens the PDF and shows you how many pages it has, how big it is and which signatures it already carries. If someone has signed it before, yours is added as a co-signature.",
  "how.step2.title": "Choose your certificate",
  "how.step2.body":
    "A single list holds the certificates from your system, your browsers and your PKCS#11 modules. For each one you can see whether it is personal, a representative's or an organisation seal. Expired ones are listed too, but you can't choose them.",
  "how.step3.title": "Enter your PIN",
  "how.step3.body":
    "If the certificate has a PIN, a system window asks you for it, not a web page, and it is wiped from memory as soon as the signature is done.",
  "how.step4.title": "Done, it's signed",
  "how.step4.body":
    "The signed PDF is saved next to the original, and the summary tells you which format the signature uses.",
  "how.step1.alt": "rFirma with a PDF open that already carries a valid signature",
  "how.step2.alt": "Certificate picker open, with the search box and the available certificates",
  "how.step3.alt": "Native dialog to enter the certificate PIN",
  "how.step4.alt": "PDF signed in PAdES, with the signature summary",

  "pillars.kicker": "Why rFirma",
  "pillars.title": "What makes it different",
  "pillars.body":
    "rFirma replaces AutoFirma's Java windows and local servers, but not the cryptographic engine: that is still the one from clienteafirma.",
  "pillars.native.title": "Native performance",
  "pillars.native.body":
    "A desktop application built with Tauri v2, Rust and React, with no Java virtual machine.",
  "pillars.keys.title": "Your private key never leaves the system",
  "pillars.keys.body":
    "Signing happens on your computer, using the system stores and the PKCS#11 modules. The part that comes from Java never sees the key.",
  "pillars.crypto.title": "Official cryptography",
  "pillars.crypto.body":
    "CAdES, PAdES, XAdES and FacturaE signatures are generated with the <code>clienteafirma</code> code, compiled to a native binary with GraalVM.",
  "pillars.stamp.title": "Place your signature with the mouse",
  "pillars.stamp.body":
    "Drag your signature image around the page and resize it while seeing exactly how it will look, with no guessing at coordinates.",

  "joint.kicker": "Coming soon",
  "joint.title": "Joint signing: one PDF, several signatures",
  "joint.body":
    "Several people will be able to sign the same PDF, each from their own rFirma and with their own certificate.",
  "joint.how.title": "You share a link",
  "joint.how.body":
    "The organiser signs first and sends the others a link. They paste it into rFirma and sign, with no Google account.",
  "joint.drive.title": "Stored in your Google Drive",
  "joint.drive.body":
    "Only the organiser signs in to Google. rFirma stores the PDF there, encrypted on your computer, and can only access the files it creates itself.",
  "joint.optional.title": "Google is optional",
  "joint.optional.body":
    "You do not need it to sign your own documents or on a government site. And if you organise a joint signing, you can use your own Google client by loading its credentials JSON.",
  "joint.purpose":
    "rFirma is an application for signing documents with a digital certificate. It only uses Google APIs to store the files of a joint signing in your Drive. It does not use artificial intelligence or generate images.",
  "joint.privacy": "What rFirma does with your data",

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
  "comparison.dnie.rfirma": "At any time",
  "comparison.store.label": "<code>.p12</code> certificates",
  "comparison.store.autofirma": "You pick the file in a dialogue",
  "comparison.store.rfirma": "Its own encrypted store",
  "comparison.stores.label": "Finding certificates",
  "comparison.stores.autofirma": "In one store at a time",
  "comparison.stores.rfirma": "In all of them at once, with a search box",
  "comparison.browsers.label": "Browsers on Linux",
  "comparison.browsers.autofirma": "Only the first store it finds. No Flatpak or LibreWolf",
  "comparison.browsers.rfirma":
    "All at once: the Firefox and Chromium families, whether native, Snap or Flatpak",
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
  "comparison.cli.rfirma": "The same, plus <code>masssign</code> for batch signing",
  "comparison.updates.label": "Updates",
  "comparison.updates.autofirma": "Manual download",
  "comparison.updates.rfirma": "Automatic",
  "comparison.desktop.label": "Look and feel",
  "comparison.desktop.autofirma": "Java windows",
  "comparison.desktop.rfirma": "Matches your desktop, with light and dark themes",

  "install.kicker": "Installation",
  "install.title": "Choose your operating system",
  "install.body":
    "On Linux, you add the rFirma repository once and updates arrive with the rest of your system's. On Windows and macOS, rFirma updates itself.",
  "install.tablist.aria": "Distribution channels",
  "install.copy": "Copy",
  "install.copied": "Copied",
  "install.copy.flatpak.aria": "Copy the Flatpak command",
  "install.copy.apt.aria": "Copy the APT commands",
  "install.copy.dnf.aria": "Copy the DNF commands",
  "install.copy.macos.aria": "Copy the Homebrew command",
  "install.flatpak.body":
    "The recommended option if your Linux distribution uses neither APT nor DNF. It adds two repositories: Flathub, where the <code>org.gnome.Platform</code> runtime comes from, and rFirma's own, so that it also shows up when you search in GNOME Software. You only need <code>flatpak</code> and <code>xdg-desktop-portal</code> installed.",
  "install.apt.body":
    "For Debian, Ubuntu and derivatives. These commands save the GPG key in <code>/usr/share/keyrings/</code> and add the repository in APT's current format, <code>deb822</code>.",
  "install.dnf.body":
    "For Fedora and other distributions that use RPM packages. DNF will always check the signatures of both the packages and the repository metadata (<code>gpgcheck=1</code> and <code>repo_gpgcheck=1</code>).",
  "install.manual":
    "The manual (in Spanish) has detailed instructions, the key fingerprint and how to verify your downloads",
  "install.uninstall":
    "Before uninstalling rFirma, click <em>Withdraw certificate</em> in the status panel so that its certificate doesn't stay in your browser.",
  "install.windows.title": "rFirma for Windows",
  "install.windows.body":
    "Installs for your user only, without administrator rights. It uses the certificates you already have in Windows and updates itself.",
  "install.windows.download": "Download the Windows installer",
  "install.windows.note":
    'Windows will warn you that the installer isn\'t signed: click “More info” and then “Run anyway”. To check the download, compare its hash with the one listed in <code>SHA256SUMS</code>, in the <a href="https://github.com/sgomez/rfirma/releases/latest" target="_blank" rel="noopener noreferrer">Release</a>:',
  "install.macos.title": "rFirma for macOS",
  "install.macos.body":
    "For Apple Silicon Macs with macOS 15.4 or later. You can install it with Homebrew or the .dmg; after that, it updates itself.",
  "install.macos.download": "Download the macOS .dmg",
  "install.macos.note":
    "The first time, macOS won't let you open it because it isn't signed by Apple. To allow it, run this in Terminal:",

  "transparency.kicker": "Transparency",
  "transparency.title": "All the code, in the open",
  "transparency.body":
    "rFirma is free software under the <strong>EUPL 1.2</strong> licence, and anyone can audit it. Both the application and the cryptographic engine are in public repositories.",
  "transparency.repo1.title": "Application and FFI bridge",
  "transparency.repo1.body":
    '<a href="https://github.com/sgomez/rfirma" target="_blank" rel="noopener noreferrer">sgomez/rfirma</a> holds the Tauri interface (Rust + React), the FFI bridge (<code>rfirma-native-bridge</code>) and the packaging.',
  "transparency.repo2.title": "Original cryptographic engine",
  "transparency.repo2.body":
    'The code that builds the signatures is the one from <a href="https://github.com/ctt-gob-es/clienteafirma" target="_blank" rel="noopener noreferrer">ctt-gob-es/clienteafirma</a>, compiled as a native library with GraalVM Native Image.',
  "transparency.key.title": "Package signing key",
  "transparency.key.body":
    'Download the public key, <a href="https://rfirma.com/rfirma.asc">rfirma.asc</a>, and check its fingerprint with <code>gpg --show-keys rfirma.asc</code>:',

  "footer.tagline":
    "Native electronic signatures for your desktop, with the official cryptographic engine and no Java to install.",
  "footer.license": "EUPL 1.2 licence",
  "footer.col.project": "Project",
  "footer.repo": "Repository on GitHub",
  "footer.releases": "Releases",
  "footer.gpg": "Public GPG key",
  "footer.privacy": "Privacy policy",
  "footer.col.origin": "Origin",
  "footer.clienteafirma": "clienteafirma",
  "footer.comparison": "Differences from AutoFirma",

  "notFound.title": "Page not found — rFirma",
  "notFound.description": "The address you opened does not exist on rfirma.com.",
  "notFound.heading": "This page does not exist",
  "notFound.body": "The link may be mistyped, or the page may have moved.",
  "notFound.home": "Back to the home page",
};
