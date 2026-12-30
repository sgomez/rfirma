import type { Dictionary } from "./es";

export const ca: Dictionary = {
  "meta.title": "rFirma: signatura electrònica sense Java, alternativa a AutoFirma",
  "meta.description":
    "Alternativa a AutoFirma sense Java. Signa PDF amb el teu certificat digital o DNIe a Linux, macOS i Windows, també a les seus que demanen AutoFirma. Versió alfa.",
  "meta.image.alt":
    "Logotip de rFirma sobre fons verd amb el lema «Alternativa a AutoFirma» i el domini rfirma.com",

  "notice.aria": "Avís sobre titularitat oficial",
  "notice.badge": "Avís",
  "notice.official":
    "<strong>rFirma no és un producte oficial de l'Administració Pública.</strong> És un projecte independent de codi obert sota llicència EUPL 1.2.",

  "nav.aria": "Navegació principal",
  "nav.home.aria": "rFirma — inici",
  "nav.badge.alpha": "Alfa",
  "nav.how": "Així es signa",
  "nav.comparison": "Comparativa",
  "nav.install": "Instal·lació",
  "nav.manual": "Manual",
  "nav.transparency": "Transparència",
  "nav.github": "GitHub",

  "lang.aria": "Idioma",
  "lang.current": "Català",
  "lang.es": "Español",
  "lang.ca": "Català",
  "lang.eu": "Euskara",
  "lang.gl": "Galego",
  "lang.en": "English",

  "hero.kicker": "Una alternativa a AutoFirma",
  "hero.title.line1": "rFirma: signatura electrònica nativa,",
  "hero.title.line2": "sense Java.",
  "hero.body":
    "Una aplicació d'escriptori feta en Rust i React que substitueix les finestres de Java i els servidors locals d'AutoFirma i conserva la criptografia oficial de l'Administració. Sense esperes.",
  "hero.cta.primary": "Instal·lar rFirma",
  "hero.cta.secondary": "Veure com es signa",
  "hero.trust.oss": "Codi obert, EUPL 1.2",
  "hero.trust.keys": "La clau privada no surt del teu equip",
  "hero.trust.formats": "CAdES, PAdES, XAdES i FacturaE",
  "hero.trust.langs": "En cinc idiomes",
  "hero.trust.mass": "Signatura en lot",
  "hero.window.title": "rFirma — Solicitud-subvencion.pdf",
  "hero.screenshot.alt":
    "Finestra principal de rFirma: visor del document, col·locació de la signatura visible i tauler lateral de signatura",
  "hero.card.cert.label": "Certificat",
  "hero.card.cert.value": "ADA LOVELACE BYRON",
  "hero.card.cert.issuer": "AC FNMT Usuarios",
  "hero.card.phase.label": "Fase",
  "hero.card.phase.value": "Muntant",
  "hero.card.stamp.label": "Signatura visible",
  "hero.card.stamp.value": "Col·locada a la pàgina 3",
  "hero.card.format.value": "PAdES · 2 signatures",

  "formats.aria": "Formats i magatzems compatibles",

  "how.kicker": "Pas a pas",
  "how.title": "Així es signa un document",
  "how.tablist.aria": "Passos de la signatura",
  "how.step1.title": "Obre el document",
  "how.step1.body":
    "rFirma obre el PDF i t'ensenya quantes pàgines té, quant ocupa i quines signatures ja porta. Si algú l'ha signat abans, la teva s'hi afegeix com a cosignatura.",
  "how.step2.title": "Tria el certificat",
  "how.step2.body":
    "En una mateixa llista tens els certificats del sistema, els dels teus navegadors i els dels teus mòduls PKCS#11. De cadascun veuràs si és personal, de representant o un segell d'entitat. Els caducats també hi surten, però no es poden triar.",
  "how.step3.title": "Escriu el PIN",
  "how.step3.body":
    "Si el certificat té PIN, te'l demana una finestra del sistema, no una pàgina web, i s'esborra de la memòria tan bon punt acaba la signatura.",
  "how.step4.title": "Fet, ja està signat",
  "how.step4.body":
    "El PDF signat es desa al costat de l'original i el resum et diu en quin format és la signatura.",
  "how.step1.alt": "rFirma amb un PDF obert que ja porta una signatura vàlida",
  "how.step2.alt": "Selector de certificat obert, amb el cercador i els certificats disponibles",
  "how.step3.alt": "Diàleg natiu per introduir el PIN del certificat",
  "how.step4.alt": "PDF signat en PAdES, amb el resum de la signatura",

  "pillars.kicker": "Per què rFirma",
  "pillars.title": "En què es diferencia",
  "pillars.body":
    "rFirma canvia les finestres de Java i els servidors locals d'AutoFirma, però no el motor criptogràfic: continua sent el de clienteafirma.",
  "pillars.native.title": "Rendiment natiu",
  "pillars.native.body":
    "Una aplicació d'escriptori feta amb Tauri v2, Rust i React, sense màquina virtual de Java.",
  "pillars.keys.title": "La teva clau privada no surt del sistema",
  "pillars.keys.body":
    "Se signa al teu equip, amb els magatzems del sistema i els mòduls PKCS#11. La part que ve de Java no veu mai la clau.",
  "pillars.crypto.title": "Criptografia oficial",
  "pillars.crypto.body":
    "Les signatures CAdES, PAdES, XAdES i FacturaE es generen amb el codi de <code>clienteafirma</code>, compilat a binari natiu amb GraalVM.",
  "pillars.stamp.title": "Col·loca la signatura amb el ratolí",
  "pillars.stamp.body":
    "Arrossega la rúbrica per la pàgina i ajusta'n la mida veient com quedarà, sense haver de provar coordenades a cegues.",

  "joint.kicker": "Properament",
  "joint.title": "Signatura conjunta: un PDF, diverses signatures",
  "joint.body":
    "Diverses persones podran signar el mateix PDF, cadascuna des del seu rFirma i amb el seu certificat.",
  "joint.how.title": "Reparteixes un enllaç",
  "joint.how.body":
    "Qui organitza signa primer i envia un enllaç als altres. Ells l'enganxen a rFirma i signen, sense compte de Google.",
  "joint.drive.title": "Es desa al teu Google Drive",
  "joint.drive.body":
    "Només qui organitza inicia sessió a Google. rFirma hi desa el PDF, xifrat al teu equip, i només accedeix als fitxers que ella mateixa crea.",
  "joint.optional.title": "Google és opcional",
  "joint.optional.body":
    "Per signar els teus documents o en una seu no cal. I si organitzes una signatura conjunta, pots fer servir el teu propi client de Google carregant-ne el JSON de credencials.",
  "joint.purpose":
    "rFirma és una aplicació per signar documents amb certificat digital. Només fa servir les API de Google per desar al teu Drive els fitxers d'una signatura conjunta. No fa servir intel·ligència artificial ni genera imatges.",
  "joint.privacy": "Què fa rFirma amb les teves dades",

  "comparison.kicker": "Comparativa",
  "comparison.title": "AutoFirma versus rFirma",
  "comparison.head.autofirma": "AutoFirma",
  "comparison.head.rfirma": "rFirma",
  "comparison.java.label": "Java",
  "comparison.java.autofirma": "Cal tenir-lo",
  "comparison.java.rfirma": "No el fa servir",
  "comparison.pin.label": "Introducció del PIN a Linux",
  "comparison.pin.autofirma": "Finestra de Java",
  "comparison.pin.rfirma": "Diàleg del sistema i memòria protegida",
  "comparison.dnie.label": "Detecció del DNIe",
  "comparison.dnie.autofirma": "En arrencar",
  "comparison.dnie.rfirma": "En qualsevol moment",
  "comparison.store.label": "Certificats <code>.p12</code>",
  "comparison.store.autofirma": "Tries el fitxer en un diàleg",
  "comparison.store.rfirma": "Magatzem xifrat propi",
  "comparison.stores.label": "Cerca de certificats",
  "comparison.stores.autofirma": "En un sol magatzem cada vegada",
  "comparison.stores.rfirma": "En tots alhora, amb cercador",
  "comparison.browsers.label": "Navegadors a Linux",
  "comparison.browsers.autofirma": "Només el primer magatzem que troba. Sense Flatpak ni LibreWolf",
  "comparison.browsers.rfirma":
    "Tots alhora: famílies Firefox i Chromium, tant si són natius com Snap o Flatpak",
  "comparison.stamp.label": "Signatura visible",
  "comparison.stamp.autofirma": "Amb coordenades",
  "comparison.stamp.rfirma": "L'arrossegues sobre la pàgina",
  "comparison.lang.label": "Idiomes",
  "comparison.lang.autofirma": "Castellà",
  "comparison.lang.rfirma": "Castellà, català, basc, gallec i anglès",
  "comparison.os.label": "Sistemes operatius",
  "comparison.os.autofirma": "Windows, macOS, Linux, Android i iOS",
  "comparison.os.rfirma": "Linux, macOS i Windows",
  "comparison.cli.label": "Línia d'ordres",
  "comparison.cli.autofirma":
    "<code>sign</code>, <code>cosign</code>, <code>listaliases</code> i <code>verify</code>",
  "comparison.cli.rfirma": "Les mateixes i, a més, <code>masssign</code> per signar en lot",
  "comparison.updates.label": "Actualitzacions",
  "comparison.updates.autofirma": "Descàrrega manual",
  "comparison.updates.rfirma": "Automàtiques",
  "comparison.desktop.label": "Aparença",
  "comparison.desktop.autofirma": "Finestres de Java",
  "comparison.desktop.rfirma": "Les del teu escriptori, amb tema clar i fosc",

  "install.kicker": "Instal·lació",
  "install.title": "Tria el teu sistema operatiu",
  "install.body":
    "A Linux, afegeixes el repositori de rFirma una vegada i les actualitzacions t'arriben amb les de la resta del sistema. A Windows i macOS, rFirma s'actualitza sola.",
  "install.tablist.aria": "Canals de distribució",
  "install.copy": "Copiar",
  "install.copied": "Copiat",
  "install.copy.flatpak.aria": "Copiar l'ordre de Flatpak",
  "install.copy.apt.aria": "Copiar les ordres per a APT",
  "install.copy.dnf.aria": "Copiar les ordres per a DNF",
  "install.copy.macos.aria": "Copiar l'ordre d'Homebrew",
  "install.flatpak.body":
    "L'opció recomanada si la teva distribució de Linux no fa servir APT ni DNF. S'afegeixen dos repositoris: Flathub, d'on surt el runtime <code>org.gnome.Platform</code>, i el de rFirma, que així també apareix quan cerques a GNOME Software. Només cal que tinguis instal·lats <code>flatpak</code> i <code>xdg-desktop-portal</code>.",
  "install.apt.body":
    "Per a Debian, Ubuntu i derivades. Aquestes ordres desen la clau GPG a <code>/usr/share/keyrings/</code> i afegeixen el repositori en el format actual d'APT, <code>deb822</code>.",
  "install.dnf.body":
    "Per a Fedora i altres distribucions amb paquets RPM. DNF comprovarà sempre la signatura dels paquets i la de les metadades del repositori (<code>gpgcheck=1</code> i <code>repo_gpgcheck=1</code>).",
  "install.manual":
    "Al manual (en castellà) tens les instruccions detallades, l'empremta de la clau i com verificar les baixades",
  "install.uninstall":
    "Abans de desinstal·lar rFirma, prem <em>Retira el certificat</em> al panell d'estat perquè el seu certificat no es quedi al navegador.",
  "install.windows.title": "rFirma per a Windows",
  "install.windows.body":
    "S'instal·la només per al teu usuari, sense permisos d'administrador. Fa servir els certificats que ja tens a Windows i s'actualitza sola.",
  "install.windows.download": "Descarrega l'instal·lador de Windows",
  "install.windows.note":
    'Windows t\'avisarà que l\'instal·lador no està signat: prem «Més informació» i després «Executa igualment». Si vols comprovar la baixada, compara\'n el hash amb el que apareix a <code>SHA256SUMS</code>, a la <a href="https://github.com/sgomez/rfirma/releases/latest" target="_blank" rel="noopener noreferrer">Release</a>:',
  "install.macos.title": "rFirma per a macOS",
  "install.macos.body":
    "Per a Mac amb Apple Silicon i macOS 15.4 o posterior. La pots instal·lar amb Homebrew o amb el .dmg; després s'actualitza sola.",
  "install.macos.download": "Descarrega el .dmg de macOS",
  "install.macos.note":
    "La primera vegada, macOS no te la deixarà obrir perquè no està signada per Apple. Per permetre-ho, executa això al Terminal:",

  "transparency.kicker": "Transparència",
  "transparency.title": "Tot el codi, a la vista",
  "transparency.body":
    "rFirma és programari lliure amb llicència <strong>EUPL 1.2</strong> i qualsevol persona la pot auditar. Tant l'aplicació com el motor criptogràfic són en repositoris públics.",
  "transparency.repo1.title": "Aplicació i pont FFI",
  "transparency.repo1.body":
    'A <a href="https://github.com/sgomez/rfirma" target="_blank" rel="noopener noreferrer">sgomez/rfirma</a> hi ha la interfície en Tauri (Rust + React), el pont FFI (<code>rfirma-native-bridge</code>) i l\'empaquetament.',
  "transparency.repo2.title": "Motor criptogràfic original",
  "transparency.repo2.body":
    'El codi que construeix les signatures és el de <a href="https://github.com/ctt-gob-es/clienteafirma" target="_blank" rel="noopener noreferrer">ctt-gob-es/clienteafirma</a>, compilat com a biblioteca nativa amb GraalVM Native Image.',
  "transparency.key.title": "Clau de signatura de paquets",
  "transparency.key.body":
    "Baixa la clau pública, <a href=\"https://rfirma.com/rfirma.asc\">rfirma.asc</a>, i comprova'n l'empremta amb <code>gpg --show-keys rfirma.asc</code>:",

  "footer.tagline":
    "Signatura electrònica nativa per al teu escriptori, amb el motor criptogràfic oficial i sense instal·lar Java.",
  "footer.license": "Llicència EUPL 1.2",
  "footer.col.project": "Projecte",
  "footer.repo": "Repositori a GitHub",
  "footer.releases": "Releases",
  "footer.gpg": "Clau GPG pública",
  "footer.privacy": "Política de privacitat",
  "footer.col.origin": "Origen",
  "footer.clienteafirma": "clienteafirma",
  "footer.comparison": "Diferències amb AutoFirma",

  "notFound.title": "Pàgina no trobada — rFirma",
  "notFound.description": "L'adreça que has obert no existeix a rfirma.com.",
  "notFound.heading": "Aquesta pàgina no existeix",
  "notFound.body": "Potser l'enllaç està mal escrit o la pàgina ha canviat de lloc.",
  "notFound.home": "Tornar a la portada",
};
