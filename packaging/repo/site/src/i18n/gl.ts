import type { Dictionary } from "./es";

export const gl: Dictionary = {
  "meta.title": "rFirma: sinatura electrónica sen Java, alternativa a AutoFirma",
  "meta.description":
    "Alternativa a AutoFirma sen Java. Asina PDF co teu certificado dixital ou DNIe en Linux, macOS e Windows, tamén nas sedes que piden AutoFirma. Versión alfa.",
  "meta.image.alt":
    "Logotipo de rFirma sobre fondo verde co lema «Alternativa a AutoFirma» e o dominio rfirma.com",

  "notice.aria": "Aviso sobre titularidade oficial",
  "notice.badge": "Aviso",
  "notice.official":
    "<strong>rFirma non é un produto oficial da Administración Pública.</strong> É un proxecto independente de código aberto baixo licenza EUPL 1.2.",

  "nav.aria": "Navegación principal",
  "nav.home.aria": "rFirma — inicio",
  "nav.badge.alpha": "Alfa",
  "nav.how": "Así se asina",
  "nav.comparison": "Comparativa",
  "nav.install": "Instalación",
  "nav.manual": "Manual",
  "nav.transparency": "Transparencia",
  "nav.github": "GitHub",

  "lang.aria": "Idioma",
  "lang.current": "Galego",
  "lang.es": "Español",
  "lang.ca": "Català",
  "lang.eu": "Euskara",
  "lang.gl": "Galego",
  "lang.en": "English",

  "hero.kicker": "Unha alternativa a AutoFirma",
  "hero.title.line1": "rFirma: sinatura electrónica nativa,",
  "hero.title.line2": "sen Java.",
  "hero.body":
    "Sen esperas. Aplicación de escritorio en Rust e React que substitúe a interface Swing e os servidores locais de AutoFirma, coa criptografía oficial da Administración.",
  "hero.cta.primary": "Instalar rFirma",
  "hero.cta.secondary": "Ver como se asina",
  "hero.trust.oss": "Código aberto, EUPL 1.2",
  "hero.trust.keys": "A clave privada non sae do teu equipo",
  "hero.trust.formats": "CAdES, PAdES, XAdES e FacturaE",
  "hero.trust.langs": "En cinco idiomas",
  "hero.trust.mass": "Sinatura en lote",
  "hero.window.title": "rFirma — Solicitud-subvencion.pdf",
  "hero.screenshot.alt":
    "Xanela principal de rFirma: visor do documento, colocación da sinatura visible e panel lateral de sinatura",
  "hero.card.cert.label": "Certificado",
  "hero.card.cert.value": "ADA LOVELACE BYRON",
  "hero.card.cert.issuer": "AC FNMT Usuarios",
  "hero.card.phase.label": "Fase",
  "hero.card.phase.value": "Ensamblando",
  "hero.card.stamp.label": "Sinatura visible",
  "hero.card.stamp.value": "Colocada na páxina 3",
  "hero.card.format.value": "PAdES · 2 sinaturas",

  "formats.aria": "Formatos e almacéns compatibles",

  "how.kicker": "O proceso",
  "how.title": "Así se asina un documento",
  "how.tablist.aria": "Pasos da sinatura",
  "how.step1.title": "Documento cargado",
  "how.step1.body":
    "rFirma abre o PDF e mostra o que contén: páxinas, tamaño e as sinaturas que xa leva. Se hai unha previa, a túa será unha cosinatura.",
  "how.step2.title": "Escoller certificado",
  "how.step2.body":
    "A lista compóñese cos almacéns do sistema, os perfís do navegador e os módulos PKCS#11. Cada un indica se é persoal, de representante ou un selo de entidade; os caducados e revogados amósanse, pero non se poden usar.",
  "how.step3.title": "Introducir o PIN",
  "how.step3.body":
    "Se o certificado o pide, o PIN pídese nun diálogo nativo, non nunha xanela web, e bórrase da memoria en canto remata a sinatura.",
  "how.step4.title": "Sinatura completada",
  "how.step4.body": "O PDF asinado gárdase xunto ao orixinal, e o resumo indica o seu formato.",
  "how.step1.alt": "rFirma cun PDF aberto que xa leva unha sinatura válida",
  "how.step2.alt": "Selector de certificado aberto, co buscador e os certificados dispoñibles",
  "how.step3.alt": "Diálogo nativo para introducir o PIN do certificado",
  "how.step4.alt": "PDF asinado en PAdES, co resumo da sinatura",

  "pillars.kicker": "Por que rFirma",
  "pillars.title": "Catro decisións de deseño",
  "pillars.body":
    "Substitúe a interface Swing e os servidores locais de AutoFirma; o motor criptográfico é o mesmo, o de clienteafirma.",
  "pillars.native.title": "Rendemento nativo",
  "pillars.native.body":
    "Escritorio en Tauri v2, Rust e React. Sen JVM e sen servidores locais á escoita.",
  "pillars.keys.title": "A clave privada non sae do sistema",
  "pillars.keys.body":
    "A sinatura faise no teu equipo, a través dos almacéns do sistema e dos módulos PKCS#11. Java nunca a ve.",
  "pillars.crypto.title": "Criptografía oficial",
  "pillars.crypto.body":
    "CAdES, PAdES, XAdES e FacturaE saen do código de <code>clienteafirma</code>, compilado a binario nativo con GraalVM.",
  "pillars.stamp.title": "Sinatura visible arrastrable",
  "pillars.stamp.body":
    "Coloca e dimensiona a rúbrica sobre a páxina, con previsualización fiel. Sen coordenadas ás cegas.",

  "comparison.kicker": "Comparativa",
  "comparison.title": "AutoFirma fronte a rFirma",
  "comparison.head.autofirma": "AutoFirma",
  "comparison.head.rfirma": "rFirma",
  "comparison.java.label": "Java",
  "comparison.java.autofirma": "Fai falta",
  "comparison.java.rfirma": "Non o usa",
  "comparison.pin.label": "Lectura do PIN en Linux",
  "comparison.pin.autofirma": "Xanela de Java",
  "comparison.pin.rfirma": "Diálogo nativo e memoria protexida",
  "comparison.dnie.label": "Detección do DNIe",
  "comparison.dnie.autofirma": "Ao arrancar",
  "comparison.dnie.rfirma": "En quente",
  "comparison.store.label": "Certificados en ficheiro <code>.p12</code>",
  "comparison.store.autofirma": "Eliges o ficheiro nun diálogo",
  "comparison.store.rfirma": "Almacén propio e cifrado",
  "comparison.stores.label": "Busca de certificados",
  "comparison.stores.autofirma": "Por almacéns, só un activo de cada vez",
  "comparison.stores.rfirma": "Todos á vez, con buscador",
  "comparison.browsers.label": "Navegadores no Linux",
  "comparison.browsers.autofirma": "Un almacén: o primeiro que exista. Sen Flatpak nin LibreWolf",
  "comparison.browsers.rfirma":
    "Os das familias Firefox e Chromium, nativos, Snap e Flatpak, á vez",
  "comparison.stamp.label": "Sinatura visible",
  "comparison.stamp.autofirma": "Con coordenadas",
  "comparison.stamp.rfirma": "Arrastrándoa sobre a páxina",
  "comparison.lang.label": "Linguas",
  "comparison.lang.autofirma": "Castelán",
  "comparison.lang.rfirma": "Castelán, catalán, éuscaro, galego e inglés",
  "comparison.os.label": "Sistemas operativos",
  "comparison.os.autofirma": "Windows, macOS, Linux, Android e iOS",
  "comparison.os.rfirma": "Linux, macOS e Windows",
  "comparison.cli.label": "Liña de ordes",
  "comparison.cli.autofirma":
    "<code>sign</code>, <code>cosign</code>, <code>listaliases</code> e <code>verify</code>",
  "comparison.cli.rfirma": "As mesmas, e <code>masssign</code> para asinar en lote",
  "comparison.updates.label": "Actualizacións",
  "comparison.updates.autofirma": "Descarga a man",
  "comparison.updates.rfirma": "Automáticas",
  "comparison.desktop.label": "Aparencia",
  "comparison.desktop.autofirma": "Xanelas de Java",
  "comparison.desktop.rfirma": "As do teu escritorio, con tema claro e escuro",

  "install.kicker": "Instalación",
  "install.title": "Un repositorio para o teu sistema operativo",
  "install.body":
    "As canles de rFirma son repositorios nativos. Unha vez engadido o do teu sistema, os parches de seguridade instálanse co xestor de paquetes.",
  "install.tablist.aria": "Canles de distribución",
  "install.copy": "Copiar",
  "install.copied": "Copiado",
  "install.copy.flatpak.aria": "Copiar orde de Flatpak",
  "install.copy.apt.aria": "Copiar ordes para APT",
  "install.copy.dnf.aria": "Copiar ordes para DNF",
  "install.copy.macos.aria": "Copiar orde de Homebrew",
  "install.flatpak.body":
    "Recomendada para as distribucións de Linux que non usan APT nin DNF. Das de alta Flathub, de onde sae o runtime <code>org.gnome.Platform</code>, e o remoto de rFirma, coma un repositorio máis: así rFirma tamén aparece ao buscar en GNOME Software. Só precisas ter instalados <code>flatpak</code> e <code>xdg-desktop-portal</code>.",
  "install.apt.body":
    "Para Debian, Ubuntu e distribucións derivadas. Configura o repositorio mediante o formato moderno <code>deb822</code> coa clave GPG verificada en <code>/usr/share/keyrings/</code>.",
  "install.dnf.body":
    "Para Fedora e derivadas baseadas en paquetes RPM. Configura o repositorio con comprobación criptográfica estrita de metadatos e paquetes (<code>gpgcheck=1</code> e <code>repo_gpgcheck=1</code>).",
  "install.manual":
    "Instrucións detalladas, pegada da clave e verificación, no manual (en castelán)",
  "install.uninstall":
    "Para non deixar o certificado de rFirma no navegador, preme <em>Retirar certificado</em> no panel de estado antes de desinstalar.",
  "install.windows.title": "rFirma para Windows",
  "install.windows.body":
    "Instálase só para o teu usuario, sen permisos de administrador. Usa os certificados que xa tes en Windows e actualízase soa.",
  "install.windows.download": "Descargar o instalador de Windows",
  "install.windows.note":
    'Windows avisará de que o instalador non está asinado: preme «Máis información» e «Executar de todos os xeitos». Se queres comprobar a descarga, compara o seu hash co de <code>SHA256SUMS</code>, na <a href="https://github.com/sgomez/rfirma/releases/latest" target="_blank" rel="noopener noreferrer">Release</a>:',
  "install.macos.title": "rFirma para macOS",
  "install.macos.body":
    "Para Mac con Apple Silicon e macOS 15.4 ou posterior. Instálaa con Homebrew ou co .dmg. Despois actualízase soa.",
  "install.macos.download": "Descargar o .dmg de macOS",
  "install.macos.note":
    "A primeira vez, macOS non a deixa abrir porque non está asinada por Apple. Para permitilo, executa isto no Terminal:",

  "transparency.kicker": "Transparencia",
  "transparency.title": "Todo o código, á vista",
  "transparency.body":
    "rFirma é software libre e auditable baixo licenza <strong>EUPL 1.2</strong>. O código e o motor criptográfico viven en dous repositorios públicos.",
  "transparency.repo1.title": "Aplicación e ponte FFI",
  "transparency.repo1.body":
    'En <a href="https://github.com/sgomez/rfirma" target="_blank" rel="noopener noreferrer">sgomez/rfirma</a> están a interface en Tauri (Rust + React), a ponte FFI (<code>rfirma-native-bridge</code>) e o empaquetado.',
  "transparency.repo2.title": "Motor criptográfico orixinal",
  "transparency.repo2.body":
    'A lóxica de sinatura consume os artefactos de <a href="https://github.com/ctt-gob-es/clienteafirma" target="_blank" rel="noopener noreferrer">ctt-gob-es/clienteafirma</a>, compilados nunha biblioteca nativa con GraalVM Native Image.',
  "transparency.key.title": "Clave de sinatura de paquetes",
  "transparency.key.body":
    'Clave pública en <a href="https://rfirma.com/rfirma.asc">rfirma.asc</a>. Comproba a súa pegada tras descargala con <code>gpg --show-keys rfirma.asc</code>:',

  "footer.tagline":
    "Sinatura electrónica nativa para o escritorio, co motor criptográfico oficial e sen Java no teu equipo.",
  "footer.license": "Licenza EUPL 1.2",
  "footer.col.project": "Proxecto",
  "footer.repo": "Repositorio en GitHub",
  "footer.releases": "Releases",
  "footer.gpg": "Clave GPG pública",
  "footer.col.origin": "Orixe",
  "footer.clienteafirma": "clienteafirma",
  "footer.comparison": "Diferenzas con AutoFirma",

  "notFound.title": "Páxina non atopada — rFirma",
  "notFound.description": "O enderezo que abriches non existe en rfirma.com.",
  "notFound.heading": "Esta páxina non existe",
  "notFound.body": "Pode que a ligazón estea mal escrita ou que a páxina cambiase de sitio.",
  "notFound.home": "Volver á portada",
};
