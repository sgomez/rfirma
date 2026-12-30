export const es = {
  "meta.title": "rFirma: firma electrónica sin Java, alternativa a AutoFirma",
  "meta.description":
    "Alternativa a AutoFirma sin Java. Firma PDF con tu certificado digital o DNIe en Linux, macOS y Windows, también en las sedes que piden AutoFirma. Versión alfa.",
  "meta.image.alt":
    "Logotipo de rFirma sobre fondo verde con el lema «Alternativa a AutoFirma» y el dominio rfirma.com",

  "notice.aria": "Aviso sobre titularidad oficial",
  "notice.badge": "Aviso",
  "notice.official":
    "<strong>rFirma no es un producto oficial de la Administración Pública.</strong> Es un proyecto independiente de código abierto bajo licencia EUPL 1.2.",

  "nav.aria": "Navegación principal",
  "nav.home.aria": "rFirma — inicio",
  "nav.badge.alpha": "Alfa",
  "nav.how": "Así se firma",
  "nav.comparison": "Comparativa",
  "nav.install": "Instalación",
  "nav.manual": "Manual",
  "nav.transparency": "Transparencia",
  "nav.github": "GitHub",

  "lang.aria": "Idioma",
  "lang.current": "Español",
  "lang.es": "Español",
  "lang.ca": "Català",
  "lang.eu": "Euskara",
  "lang.gl": "Galego",
  "lang.en": "English",

  "hero.kicker": "Alternativa a AutoFirma",
  "hero.title.line1": "rFirma: firma electrónica nativa,",
  "hero.title.line2": "sin Java.",
  "hero.body":
    "Una aplicación de escritorio hecha en Rust y React que sustituye las ventanas de Java y los servidores locales de AutoFirma y conserva la criptografía oficial de la Administración. Sin esperas.",
  "hero.cta.primary": "Instalar rFirma",
  "hero.cta.secondary": "Ver cómo se firma",
  "hero.trust.oss": "Código abierto, EUPL 1.2",
  "hero.trust.keys": "La clave privada no sale de tu equipo",
  "hero.trust.formats": "CAdES, PAdES, XAdES y FacturaE",
  "hero.trust.langs": "En cinco idiomas",
  "hero.trust.mass": "Firma en lote",
  "hero.window.title": "rFirma — Solicitud-subvencion.pdf",
  "hero.screenshot.alt":
    "Ventana principal de rFirma: visor del documento, colocación de la firma visible y panel lateral de firma",
  "hero.card.cert.label": "Certificado",
  "hero.card.cert.value": "ADA LOVELACE BYRON",
  "hero.card.cert.issuer": "AC FNMT Usuarios",
  "hero.card.phase.label": "Fase",
  "hero.card.phase.value": "Ensamblando",
  "hero.card.stamp.label": "Firma visible",
  "hero.card.stamp.value": "Colocada en la página 3",
  "hero.card.format.value": "PAdES · 2 firmas",

  "formats.aria": "Formatos y almacenes compatibles",

  "how.kicker": "Paso a paso",
  "how.title": "Así se firma un documento",
  "how.tablist.aria": "Pasos de la firma",
  "how.step1.title": "Abre el documento",
  "how.step1.body":
    "rFirma abre el PDF y te enseña cuántas páginas tiene, cuánto ocupa y qué firmas lleva ya. Si alguien lo ha firmado antes, la tuya se añade como cofirma.",
  "how.step2.title": "Elige el certificado",
  "how.step2.body":
    "En una misma lista tienes los certificados del sistema, los de tus navegadores y los de tus módulos PKCS#11. De cada uno verás si es personal, de representante o un sello de entidad. Los caducados también salen, pero no se pueden elegir.",
  "how.step3.title": "Escribe el PIN",
  "how.step3.body":
    "Si el certificado lleva PIN, te lo pide una ventana del sistema, no una página web, y se borra de la memoria en cuanto termina la firma.",
  "how.step4.title": "Listo, ya está firmado",
  "how.step4.body":
    "El PDF firmado se guarda junto al original y el resumen te dice en qué formato está la firma.",
  "how.step1.alt": "rFirma con un PDF abierto que ya lleva una firma válida",
  "how.step2.alt":
    "Selector de certificado abierto, con el buscador y los certificados disponibles",
  "how.step3.alt": "Diálogo nativo para introducir el PIN del certificado",
  "how.step4.alt": "PDF firmado en PAdES, con el resumen de la firma",

  "pillars.kicker": "Por qué rFirma",
  "pillars.title": "En qué se diferencia",
  "pillars.body":
    "rFirma cambia las ventanas de Java y los servidores locales de AutoFirma, pero no el motor criptográfico: sigue siendo el de clienteafirma.",
  "pillars.native.title": "Rendimiento nativo",
  "pillars.native.body":
    "Una aplicación de escritorio hecha con Tauri v2, Rust y React, sin máquina virtual de Java.",
  "pillars.keys.title": "Tu clave privada no sale del sistema",
  "pillars.keys.body":
    "Se firma en tu equipo, con los almacenes del sistema y los módulos PKCS#11. La parte que viene de Java nunca ve la clave.",
  "pillars.crypto.title": "Criptografía oficial",
  "pillars.crypto.body":
    "Las firmas CAdES, PAdES, XAdES y FacturaE se generan con el código de <code>clienteafirma</code>, compilado a binario nativo con GraalVM.",
  "pillars.stamp.title": "Coloca la firma con el ratón",
  "pillars.stamp.body":
    "Arrastra la rúbrica por la página y ajusta su tamaño viendo cómo va a quedar, sin andar probando coordenadas a ciegas.",

  "joint.kicker": "Próximamente",
  "joint.title": "Firma conjunta: un PDF, varias firmas",
  "joint.body":
    "Varias personas podrán firmar el mismo PDF, cada una desde su rFirma y con su certificado.",
  "joint.how.title": "Repartes un enlace",
  "joint.how.body":
    "Quien organiza firma primero y manda un enlace a los demás. Ellos lo pegan en rFirma y firman, sin cuenta de Google.",
  "joint.drive.title": "Se guarda en tu Google Drive",
  "joint.drive.body":
    "Solo quien organiza inicia sesión en Google. rFirma guarda allí el PDF, cifrado en tu equipo, y solo accede a los ficheros que ella misma crea.",
  "joint.optional.title": "Google es opcional",
  "joint.optional.body":
    "Para firmar tus documentos o en una sede no hace falta. Y si organizas una firma conjunta, puedes usar tu propio cliente de Google cargando su JSON de credenciales.",
  "joint.purpose":
    "rFirma es una aplicación para firmar documentos con certificado digital. Solo usa las API de Google para guardar en tu Drive los ficheros de una firma conjunta. No usa inteligencia artificial ni genera imágenes.",
  "joint.privacy": "Qué hace rFirma con tus datos",

  "comparison.kicker": "Comparativa",
  "comparison.title": "AutoFirma frente a rFirma",
  "comparison.head.autofirma": "AutoFirma",
  "comparison.head.rfirma": "rFirma",
  "comparison.java.label": "Java",
  "comparison.java.autofirma": "Necesario",
  "comparison.java.rfirma": "No lo usa",
  "comparison.pin.label": "Lectura del PIN en Linux",
  "comparison.pin.autofirma": "Ventana de Java",
  "comparison.pin.rfirma": "Diálogo nativo y memoria protegida",
  "comparison.dnie.label": "Detección del DNIe",
  "comparison.dnie.autofirma": "Al arrancar",
  "comparison.dnie.rfirma": "En cualquier momento",
  "comparison.store.label": "Certificados <code>.p12</code>",
  "comparison.store.autofirma": "Eliges el fichero en un diálogo",
  "comparison.store.rfirma": "Almacén cifrado propio",
  "comparison.stores.label": "Búsqueda de certificados",
  "comparison.stores.autofirma": "En un solo almacén cada vez",
  "comparison.stores.rfirma": "En todos a la vez, con buscador",
  "comparison.browsers.label": "Navegadores en Linux",
  "comparison.browsers.autofirma": "Solo el primer almacén que encuentra. Sin Flatpak ni LibreWolf",
  "comparison.browsers.rfirma":
    "Todos a la vez: familias Firefox y Chromium, ya sean nativos, Snap o Flatpak",
  "comparison.stamp.label": "Firma visible",
  "comparison.stamp.autofirma": "Por coordenadas",
  "comparison.stamp.rfirma": "Arrastrándola sobre la página",
  "comparison.lang.label": "Idiomas",
  "comparison.lang.autofirma": "Castellano",
  "comparison.lang.rfirma": "Castellano, catalán, euskera, gallego e inglés",
  "comparison.os.label": "Sistemas operativos",
  "comparison.os.autofirma": "Windows, macOS, Linux, Android e iOS",
  "comparison.os.rfirma": "Linux, macOS y Windows",
  "comparison.cli.label": "Línea de órdenes",
  "comparison.cli.autofirma":
    "<code>sign</code>, <code>cosign</code>, <code>listaliases</code> y <code>verify</code>",
  "comparison.cli.rfirma": "Las mismas y, además, <code>masssign</code> para firmar en lote",
  "comparison.updates.label": "Actualizaciones",
  "comparison.updates.autofirma": "Descarga manual",
  "comparison.updates.rfirma": "Automáticas",
  "comparison.desktop.label": "Apariencia",
  "comparison.desktop.autofirma": "Ventanas de Java",
  "comparison.desktop.rfirma": "Las de tu escritorio, con tema claro y oscuro",

  "install.kicker": "Instalación",
  "install.title": "Elige tu sistema operativo",
  "install.body":
    "En Linux, añades el repositorio de rFirma una vez y las actualizaciones te llegan con las del resto del sistema. En Windows y macOS, rFirma se actualiza sola.",
  "install.tablist.aria": "Canales de distribución",
  "install.copy": "Copiar",
  "install.copied": "Copiado",
  "install.copy.flatpak.aria": "Copiar orden de Flatpak",
  "install.copy.apt.aria": "Copiar órdenes para APT",
  "install.copy.dnf.aria": "Copiar órdenes para DNF",
  "install.copy.macos.aria": "Copiar orden de Homebrew",
  "install.flatpak.body":
    "La opción recomendada si tu distribución de Linux no usa APT ni DNF. Se añaden dos repositorios: Flathub, de donde sale el runtime <code>org.gnome.Platform</code>, y el de rFirma, que así aparece también al buscar en GNOME Software. Solo necesitas tener instalados <code>flatpak</code> y <code>xdg-desktop-portal</code>.",
  "install.apt.body":
    "Para Debian, Ubuntu y derivadas. Estas órdenes guardan la clave GPG en <code>/usr/share/keyrings/</code> y añaden el repositorio en el formato actual de APT, <code>deb822</code>.",
  "install.dnf.body":
    "Para Fedora y otras distribuciones con paquetes RPM. DNF comprobará siempre la firma de los paquetes y la de los metadatos del repositorio (<code>gpgcheck=1</code> y <code>repo_gpgcheck=1</code>).",
  "install.manual":
    "En el manual tienes las instrucciones detalladas, la huella de la clave y cómo verificar las descargas",
  "install.uninstall":
    "Antes de desinstalar rFirma, pulsa <em>Retirar certificado</em> en el panel de estado para que su certificado no se quede en el navegador.",
  "install.windows.title": "rFirma para Windows",
  "install.windows.body":
    "Se instala solo para tu usuario, sin permisos de administrador. Usa los certificados que ya tienes en Windows y se actualiza sola.",
  "install.windows.download": "Descargar el instalador de Windows",
  "install.windows.note":
    'Windows te avisará de que el instalador no está firmado: pulsa «Más información» y luego «Ejecutar de todas formas». Si quieres comprobar la descarga, compara su hash con el que aparece en <code>SHA256SUMS</code>, en la <a href="https://github.com/sgomez/rfirma/releases/latest" target="_blank" rel="noopener noreferrer">Release</a>:',
  "install.macos.title": "rFirma para macOS",
  "install.macos.body":
    "Para Mac con Apple Silicon y macOS 15.4 o posterior. Puedes instalarla con Homebrew o con el .dmg; después se actualiza sola.",
  "install.macos.download": "Descargar el .dmg de macOS",
  "install.macos.note":
    "La primera vez, macOS no te dejará abrirla porque no está firmada por Apple. Para permitirlo, ejecuta esto en el Terminal:",

  "transparency.kicker": "Transparencia",
  "transparency.title": "Todo el código, a la vista",
  "transparency.body":
    "rFirma es software libre con licencia <strong>EUPL 1.2</strong> y cualquiera puede auditarla. Tanto la aplicación como el motor criptográfico están en repositorios públicos.",
  "transparency.repo1.title": "Aplicación y puente FFI",
  "transparency.repo1.body":
    'En <a href="https://github.com/sgomez/rfirma" target="_blank" rel="noopener noreferrer">sgomez/rfirma</a> están la interfaz en Tauri (Rust + React), el puente FFI (<code>rfirma-native-bridge</code>) y el empaquetado.',
  "transparency.repo2.title": "Motor criptográfico original",
  "transparency.repo2.body":
    'El código que construye las firmas es el de <a href="https://github.com/ctt-gob-es/clienteafirma" target="_blank" rel="noopener noreferrer">ctt-gob-es/clienteafirma</a>, compilado como biblioteca nativa con GraalVM Native Image.',
  "transparency.key.title": "Clave de firma de paquetes",
  "transparency.key.body":
    'Descarga la clave pública, <a href="https://rfirma.com/rfirma.asc">rfirma.asc</a>, y comprueba su huella con <code>gpg --show-keys rfirma.asc</code>:',

  "footer.tagline":
    "Firma electrónica nativa para tu escritorio, con el motor criptográfico oficial y sin instalar Java.",
  "footer.license": "Licencia EUPL 1.2",
  "footer.col.project": "Proyecto",
  "footer.repo": "Repositorio en GitHub",
  "footer.releases": "Releases",
  "footer.gpg": "Clave GPG pública",
  "footer.privacy": "Política de privacidad",
  "footer.col.origin": "Origen",
  "footer.clienteafirma": "clienteafirma",
  "footer.comparison": "Diferencias con AutoFirma",

  "notFound.title": "Página no encontrada — rFirma",
  "notFound.description": "La dirección que has abierto no existe en rfirma.com.",
  "notFound.heading": "Esta página no existe",
  "notFound.body": "Puede que el enlace esté mal escrito o que la página haya cambiado de sitio.",
  "notFound.home": "Volver a la portada",
} as const;

export type Key = keyof typeof es;
export type Dictionary = Record<Key, string>;
