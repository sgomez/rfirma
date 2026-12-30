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
    "Unha aplicación de escritorio feita en Rust e React que substitúe as xanelas de Java e os servidores locais de AutoFirma e conserva a criptografía oficial da Administración. Sen esperas.",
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
  "how.step1.title": "Abre o documento",
  "how.step1.body":
    "rFirma abre o PDF e amósache cantas páxinas ten, canto ocupa e que sinaturas leva xa. Se alguén o asinou antes, a túa engádese como cosinatura.",
  "how.step2.title": "Escolle o certificado",
  "how.step2.body":
    "Nunha mesma lista tes os certificados do sistema, os dos teus navegadores e os dos teus módulos PKCS#11. De cada un verás se é persoal, de representante ou un selo de entidade. Os caducados tamén saen, pero non se poden escoller.",
  "how.step3.title": "Escribe o PIN",
  "how.step3.body":
    "Se o certificado leva PIN, pídecho unha xanela do sistema, non unha páxina web, e bórrase da memoria en canto remata a sinatura.",
  "how.step4.title": "Listo, xa está asinado",
  "how.step4.body":
    "O PDF asinado gárdase xunto ao orixinal e o resumo diche en que formato está a sinatura.",
  "how.step1.alt": "rFirma cun PDF aberto que xa leva unha sinatura válida",
  "how.step2.alt": "Selector de certificado aberto, co buscador e os certificados dispoñibles",
  "how.step3.alt": "Diálogo nativo para introducir o PIN do certificado",
  "how.step4.alt": "PDF asinado en PAdES, co resumo da sinatura",

  "pillars.kicker": "Por que rFirma",
  "pillars.title": "En que se diferencia",
  "pillars.body":
    "rFirma cambia as xanelas de Java e os servidores locais de AutoFirma, pero non o motor criptográfico: segue sendo o de clienteafirma.",
  "pillars.native.title": "Rendemento nativo",
  "pillars.native.body":
    "Unha aplicación de escritorio feita con Tauri v2, Rust e React, sen máquina virtual de Java.",
  "pillars.keys.title": "A túa clave privada non sae do sistema",
  "pillars.keys.body":
    "Asínase no teu equipo, cos almacéns do sistema e os módulos PKCS#11. A parte que vén de Java nunca ve a clave.",
  "pillars.crypto.title": "Criptografía oficial",
  "pillars.crypto.body":
    "As sinaturas CAdES, PAdES, XAdES e FacturaE xéranse co código de <code>clienteafirma</code>, compilado a binario nativo con GraalVM.",
  "pillars.stamp.title": "Coloca a sinatura co rato",
  "pillars.stamp.body":
    "Arrastra a rúbrica pola páxina e axusta o seu tamaño vendo como vai quedar, sen andar probando coordenadas ás cegas.",

  "joint.kicker": "Proximamente",
  "joint.title": "Sinatura conxunta: un PDF, varias sinaturas",
  "joint.body":
    "Varias persoas poderán asinar o mesmo PDF, cada unha desde o seu rFirma e co seu certificado.",
  "joint.how.title": "Repartes unha ligazón",
  "joint.how.body":
    "Quen organiza asina primeiro e envíalles unha ligazón aos demais. Eles péganna en rFirma e asinan, sen conta de Google.",
  "joint.drive.title": "Gárdase no teu Google Drive",
  "joint.drive.body":
    "Só quen organiza inicia sesión en Google. rFirma garda alí o PDF, cifrado no teu equipo, e só accede aos ficheiros que ela mesma crea.",
  "joint.optional.title": "Google é opcional",
  "joint.optional.body":
    "Para asinar os teus documentos ou nunha sede non fai falta. E se organizas unha sinatura conxunta, podes usar o teu propio cliente de Google cargando o seu JSON de credenciais.",
  "joint.purpose":
    "rFirma é unha aplicación para asinar documentos con certificado dixital. Só usa as API de Google para gardar no teu Drive os ficheiros dunha sinatura conxunta. Non usa intelixencia artificial nin xera imaxes.",
  "joint.privacy": "Que fai rFirma cos teus datos",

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
  "comparison.dnie.rfirma": "En calquera momento",
  "comparison.store.label": "Certificados en ficheiro <code>.p12</code>",
  "comparison.store.autofirma": "Eliges o ficheiro nun diálogo",
  "comparison.store.rfirma": "Almacén propio e cifrado",
  "comparison.stores.label": "Busca de certificados",
  "comparison.stores.autofirma": "Nun só almacén de cada vez",
  "comparison.stores.rfirma": "En todos á vez, con buscador",
  "comparison.browsers.label": "Navegadores no Linux",
  "comparison.browsers.autofirma": "Só o primeiro almacén que atopa. Sen Flatpak nin LibreWolf",
  "comparison.browsers.rfirma":
    "Todos á vez: familias Firefox e Chromium, xa sexan nativos, Snap ou Flatpak",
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
  "comparison.cli.rfirma": "As mesmas e, ademais, <code>masssign</code> para asinar en lote",
  "comparison.updates.label": "Actualizacións",
  "comparison.updates.autofirma": "Descarga a man",
  "comparison.updates.rfirma": "Automáticas",
  "comparison.desktop.label": "Aparencia",
  "comparison.desktop.autofirma": "Xanelas de Java",
  "comparison.desktop.rfirma": "As do teu escritorio, con tema claro e escuro",

  "install.kicker": "Instalación",
  "install.title": "Escolle o teu sistema operativo",
  "install.body":
    "En Linux, engades o repositorio de rFirma unha vez e as actualizacións chéganche coas do resto do sistema. En Windows e macOS, rFirma actualízase soa.",
  "install.tablist.aria": "Canles de distribución",
  "install.copy": "Copiar",
  "install.copied": "Copiado",
  "install.copy.flatpak.aria": "Copiar orde de Flatpak",
  "install.copy.apt.aria": "Copiar ordes para APT",
  "install.copy.dnf.aria": "Copiar ordes para DNF",
  "install.copy.macos.aria": "Copiar orde de Homebrew",
  "install.flatpak.body":
    "A opción recomendada se a túa distribución de Linux non usa APT nin DNF. Engádense dous repositorios: Flathub, de onde sae o runtime <code>org.gnome.Platform</code>, e o de rFirma, que así aparece tamén ao buscar en GNOME Software. Só precisas ter instalados <code>flatpak</code> e <code>xdg-desktop-portal</code>.",
  "install.apt.body":
    "Para Debian, Ubuntu e derivadas. Estas ordes gardan a clave GPG en <code>/usr/share/keyrings/</code> e engaden o repositorio no formato actual de APT, <code>deb822</code>.",
  "install.dnf.body":
    "Para Fedora e outras distribucións con paquetes RPM. DNF comprobará sempre a sinatura dos paquetes e a dos metadatos do repositorio (<code>gpgcheck=1</code> e <code>repo_gpgcheck=1</code>).",
  "install.manual":
    "No manual (en castelán) tes as instrucións detalladas, a pegada da clave e como verificar as descargas",
  "install.uninstall":
    "Antes de desinstalar rFirma, preme <em>Retirar certificado</em> no panel de estado para que o seu certificado non quede no navegador.",
  "install.windows.title": "rFirma para Windows",
  "install.windows.body":
    "Instálase só para o teu usuario, sen permisos de administrador. Usa os certificados que xa tes en Windows e actualízase soa.",
  "install.windows.download": "Descargar o instalador de Windows",
  "install.windows.note":
    'Windows avisarate de que o instalador non está asinado: preme «Máis información» e logo «Executar de todos os xeitos». Se queres comprobar a descarga, compara o seu hash co que aparece en <code>SHA256SUMS</code>, na <a href="https://github.com/sgomez/rfirma/releases/latest" target="_blank" rel="noopener noreferrer">Release</a>:',
  "install.macos.title": "rFirma para macOS",
  "install.macos.body":
    "Para Mac con Apple Silicon e macOS 15.4 ou posterior. Podes instalala con Homebrew ou co .dmg; despois actualízase soa.",
  "install.macos.download": "Descargar o .dmg de macOS",
  "install.macos.note":
    "A primeira vez, macOS non che deixará abrila porque non está asinada por Apple. Para permitilo, executa isto no Terminal:",

  "transparency.kicker": "Transparencia",
  "transparency.title": "Todo o código, á vista",
  "transparency.body":
    "rFirma é software libre con licenza <strong>EUPL 1.2</strong> e calquera pode auditala. Tanto a aplicación como o motor criptográfico están en repositorios públicos.",
  "transparency.repo1.title": "Aplicación e ponte FFI",
  "transparency.repo1.body":
    'En <a href="https://github.com/sgomez/rfirma" target="_blank" rel="noopener noreferrer">sgomez/rfirma</a> están a interface en Tauri (Rust + React), a ponte FFI (<code>rfirma-native-bridge</code>) e o empaquetado.',
  "transparency.repo2.title": "Motor criptográfico orixinal",
  "transparency.repo2.body":
    'O código que constrúe as sinaturas é o de <a href="https://github.com/ctt-gob-es/clienteafirma" target="_blank" rel="noopener noreferrer">ctt-gob-es/clienteafirma</a>, compilado como biblioteca nativa con GraalVM Native Image.',
  "transparency.key.title": "Clave de sinatura de paquetes",
  "transparency.key.body":
    'Descarga a clave pública, <a href="https://rfirma.com/rfirma.asc">rfirma.asc</a>, e comproba a súa pegada con <code>gpg --show-keys rfirma.asc</code>:',

  "footer.tagline":
    "Sinatura electrónica nativa para o teu escritorio, co motor criptográfico oficial e sen instalar Java.",
  "footer.license": "Licenza EUPL 1.2",
  "footer.col.project": "Proxecto",
  "footer.repo": "Repositorio en GitHub",
  "footer.releases": "Releases",
  "footer.gpg": "Clave GPG pública",
  "footer.privacy": "Política de privacidade",
  "footer.col.origin": "Orixe",
  "footer.clienteafirma": "clienteafirma",
  "footer.comparison": "Diferenzas con AutoFirma",

  "notFound.title": "Páxina non atopada — rFirma",
  "notFound.description": "O enderezo que abriches non existe en rfirma.com.",
  "notFound.heading": "Esta páxina non existe",
  "notFound.body": "Pode que a ligazón estea mal escrita ou que a páxina cambiase de sitio.",
  "notFound.home": "Volver á portada",
};
