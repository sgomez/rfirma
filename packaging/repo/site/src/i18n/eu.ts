import type { Dictionary } from "./es";

export const eu: Dictionary = {
  "meta.title": "rFirma: sinadura elektronikoa Javarik gabe, AutoFirmaren alternatiba",
  "meta.description":
    "AutoFirmaren alternatiba, Javarik gabe. Sinatu PDFak zure ziurtagiri digitalarekin edo NANe elektronikoarekin Linux, macOS eta Windows sistemetan, baita AutoFirma eskatzen duten egoitzetan ere. Alfa bertsioa.",
  "meta.image.alt":
    "rFirmaren logotipoa hondo berdearen gainean, «Alternativa a AutoFirma» leloarekin eta rfirma.com domeinuarekin",

  "notice.aria": "Titulartasun ofizialari buruzko oharra",
  "notice.badge": "Oharra",
  "notice.official":
    "<strong>rFirma ez da Administrazio Publikoaren produktu ofiziala.</strong> Kode irekiko proiektu independentea da, EUPL 1.2 lizentziapean.",

  "nav.aria": "Nabigazio nagusia",
  "nav.home.aria": "rFirma — hasiera",
  "nav.badge.alpha": "Alfa",
  "nav.how": "Horrela sinatzen da",
  "nav.comparison": "Konparaketa",
  "nav.install": "Instalazioa",
  "nav.manual": "Eskuliburua",
  "nav.transparency": "Gardentasuna",
  "nav.github": "GitHub",

  "lang.aria": "Hizkuntza",
  "lang.current": "Euskara",
  "lang.es": "Español",
  "lang.ca": "Català",
  "lang.eu": "Euskara",
  "lang.gl": "Galego",
  "lang.en": "English",

  "hero.kicker": "AutoFirmaren alternatiba",
  "hero.title.line1": "rFirma: jatorrizko sinadura elektronikoa,",
  "hero.title.line2": "Javarik gabe.",
  "hero.body":
    "Rust eta React erabiliz egindako mahaigaineko aplikazioa: AutoFirmaren Java leihoak eta tokiko zerbitzariak ordezten ditu, eta Administrazioaren kriptografia ofizialari eusten dio. Itxaronaldirik gabe.",
  "hero.cta.primary": "Instalatu rFirma",
  "hero.cta.secondary": "Ikusi nola sinatzen den",
  "hero.trust.oss": "Kode irekia, EUPL 1.2",
  "hero.trust.keys": "Gako pribatua ez da zure ordenagailutik ateratzen",
  "hero.trust.formats": "CAdES, PAdES, XAdES eta FacturaE",
  "hero.trust.langs": "Bost hizkuntzatan",
  "hero.trust.mass": "Dokumentuen sinadura masiboa",
  "hero.window.title": "rFirma — Solicitud-subvencion.pdf",
  "hero.screenshot.alt":
    "rFirmaren leiho nagusia: dokumentuaren ikustailea, sinadura ikusgaiaren kokapena eta alboko sinadura-panela",
  "hero.card.cert.label": "Ziurtagiria",
  "hero.card.cert.value": "ADA LOVELACE BYRON",
  "hero.card.cert.issuer": "AC FNMT Usuarios",
  "hero.card.phase.label": "Fasea",
  "hero.card.phase.value": "Muntatzen",
  "hero.card.stamp.label": "Sinadura ikusgaia",
  "hero.card.stamp.value": "3. orrialdean kokatuta",
  "hero.card.format.value": "PAdES · 2 sinadura",

  "formats.aria": "Formatu eta biltegi bateragarriak",

  "how.kicker": "Urratsez urrats",
  "how.title": "Horrela sinatzen da dokumentu bat",
  "how.tablist.aria": "Sinaduraren urratsak",
  "how.step1.title": "Ireki dokumentua",
  "how.step1.body":
    "rFirmak PDFa irekitzen du, eta zenbat orrialde dituen, zenbat okupatzen duen eta dagoeneko zein sinadura dituen erakusten dizu. Norbaitek lehenago sinatu badu, zurea kosinadura gisa gehitzen da.",
  "how.step2.title": "Aukeratu ziurtagiria",
  "how.step2.body":
    "Zerrenda bakarrean dituzu sistemaren ziurtagiriak, zure nabigatzaileenak eta zure PKCS#11 moduluenak. Bakoitzean ikusiko duzu pertsonala, ordezkariarena edo erakunde-zigilua den. Iraungitakoak ere agertzen dira, baina ezin dira aukeratu.",
  "how.step3.title": "Idatzi PINa",
  "how.step3.body":
    "Ziurtagiriak PINa badu, sistemaren leiho batek eskatzen dizu, ez web-orri batek, eta sinadura amaitu bezain laster memoriatik ezabatzen da.",
  "how.step4.title": "Eginda, sinatuta dago",
  "how.step4.body":
    "Sinatutako PDFa jatorrizkoaren ondoan gordetzen da, eta laburpenak sinadura zein formatutan dagoen esaten dizu.",
  "how.step1.alt": "rFirma, baliozko sinadura bat duen PDF bat irekita duela",
  "how.step2.alt":
    "Ziurtagiri-hautatzailea irekita, bilatzailearekin eta ziurtagiri erabilgarriekin",
  "how.step3.alt": "PINa sartzeko elkarrizketa-koadro natiboa",
  "how.step4.alt": "PAdES formatuan sinatutako PDFa, sinaduraren laburpenarekin",

  "pillars.kicker": "Zergatik rFirma",
  "pillars.title": "Zertan den desberdina",
  "pillars.body":
    "rFirmak AutoFirmaren Java leihoak eta tokiko zerbitzariak aldatzen ditu, baina ez motor kriptografikoa: clienteafirmarena da oraindik ere.",
  "pillars.native.title": "Errendimendu natiboa",
  "pillars.native.body":
    "Tauri v2, Rust eta React erabiliz egindako mahaigaineko aplikazioa, Javaren makina birtualik gabe.",
  "pillars.keys.title": "Zure gako pribatua ez da sistematik ateratzen",
  "pillars.keys.body":
    "Zure ordenagailuan sinatzen da, sistemaren biltegiekin eta PKCS#11 moduluekin. Javatik datorren zatiak ez du inoiz gakoa ikusten.",
  "pillars.crypto.title": "Kriptografia ofiziala",
  "pillars.crypto.body":
    "CAdES, PAdES, XAdES eta FacturaE sinadurak <code>clienteafirma</code>ren kodearekin sortzen dira, GraalVMrekin bitar natibo gisa konpilatuta.",
  "pillars.stamp.title": "Kokatu sinadura saguarekin",
  "pillars.stamp.body":
    "Arrastatu errubrika orrialdean zehar eta doitu haren tamaina, nola geratuko den ikusiz, koordenatuak itsu-itsuan probatzen ibili gabe.",

  "joint.kicker": "Laster",
  "joint.title": "Sinadura bateratua: PDF bat, hainbat sinadura",
  "joint.body":
    "Hainbat pertsonak PDF bera sinatu ahal izango dute, bakoitzak bere rFirmatik eta bere ziurtagiriarekin.",
  "joint.how.title": "Esteka bat partekatzen duzu",
  "joint.how.body":
    "Antolatzaileak lehenik sinatzen du, eta esteka bat bidaltzen die besteei. Haiek rFirman itsatsi eta sinatzen dute, Google konturik gabe.",
  "joint.drive.title": "Zure Google Driven gordetzen da",
  "joint.drive.body":
    "Antolatzaileak bakarrik hasten du saioa Googlen. rFirmak han gordetzen du PDFa, zure ordenagailuan zifratuta, eta berak sortutako fitxategiak bakarrik atzitzen ditu.",
  "joint.optional.title": "Google aukerakoa da",
  "joint.optional.body":
    "Zure dokumentuak sinatzeko edo egoitza batean sinatzeko ez da behar. Eta sinadura bateratu bat antolatzen baduzu, zure Google bezeroa erabil dezakezu, haren kredentzialen JSON fitxategia kargatuta.",
  "joint.purpose":
    "rFirma dokumentuak ziurtagiri digitalarekin sinatzeko aplikazio bat da. Googleren APIak sinadura bateratu baten fitxategiak zure Driven gordetzeko bakarrik erabiltzen ditu. Ez du adimen artifizialik erabiltzen, ezta irudirik sortzen ere.",
  "joint.privacy": "Zer egiten duen rFirmak zure datuekin",

  "comparison.kicker": "Konparaketa",
  "comparison.title": "AutoFirma eta rFirma, aurrez aurre",
  "comparison.head.autofirma": "AutoFirma",
  "comparison.head.rfirma": "rFirma",
  "comparison.java.label": "Java",
  "comparison.java.autofirma": "Beharrezkoa",
  "comparison.java.rfirma": "Ez du erabiltzen",
  "comparison.pin.label": "PINa idaztea Linuxen",
  "comparison.pin.autofirma": "Javaren leiho bat",
  "comparison.pin.rfirma": "Sistemaren leihoa eta memoria babestua",
  "comparison.dnie.label": "DNIe-aren detekzioa",
  "comparison.dnie.autofirma": "Abiaraztean",
  "comparison.dnie.rfirma": "Edozein unetan",
  "comparison.store.label": "<code>.p12</code> ziurtagiriak",
  "comparison.store.autofirma": "Fitxategia leiho batean aukeratzen duzu",
  "comparison.store.rfirma": "Biltegi zifratu propioa",
  "comparison.stores.label": "Ziurtagirien bilaketa",
  "comparison.stores.autofirma": "Biltegi bakar batean aldi bakoitzean",
  "comparison.stores.rfirma": "Guztietan batera, bilatzailearekin",
  "comparison.browsers.label": "Nabigatzaileak Linuxen",
  "comparison.browsers.autofirma":
    "Aurkitzen duen lehen biltegia bakarrik. Flatpak eta LibreWolf gabe",
  "comparison.browsers.rfirma":
    "Guztiak batera: Firefox eta Chromium familiak, natiboak, Snap zein Flatpak izan",
  "comparison.stamp.label": "Sinadura ikusgaia",
  "comparison.stamp.autofirma": "Koordenatuen bidez",
  "comparison.stamp.rfirma": "Orrira arrastatuta",
  "comparison.lang.label": "Hizkuntzak",
  "comparison.lang.autofirma": "Gaztelania",
  "comparison.lang.rfirma": "Gaztelania, katalana, euskara, galiziera eta ingelesa",
  "comparison.os.label": "Sistema eragileak",
  "comparison.os.autofirma": "Windows, macOS, Linux, Android eta iOS",
  "comparison.os.rfirma": "Linux, macOS eta Windows",
  "comparison.cli.label": "Agindu-lerroa",
  "comparison.cli.autofirma":
    "<code>sign</code>, <code>cosign</code>, <code>listaliases</code> eta <code>verify</code>",
  "comparison.cli.rfirma":
    "Berberak eta, gainera, <code>masssign</code>, dokumentu asko batera sinatzeko",
  "comparison.updates.label": "Eguneraketak",
  "comparison.updates.autofirma": "Eskuz deskargatuta",
  "comparison.updates.rfirma": "Automatikoak",
  "comparison.desktop.label": "Itxura",
  "comparison.desktop.autofirma": "Javaren leihoak",
  "comparison.desktop.rfirma": "Zure mahaigainekoak, gai argi eta ilunarekin",

  "install.kicker": "Instalazioa",
  "install.title": "Aukeratu zure sistema eragilea",
  "install.body":
    "Linuxen, rFirmaren biltegia behin gehitzen duzu, eta eguneraketak sistemaren gainerakoekin batera iristen zaizkizu. Windowsen eta macOSen, rFirma bere kabuz eguneratzen da.",
  "install.tablist.aria": "Banaketa-bideak",
  "install.copy": "Kopiatu",
  "install.copied": "Kopiatuta",
  "install.copy.flatpak.aria": "Kopiatu Flatpaken agindua",
  "install.copy.apt.aria": "Kopiatu APTrako aginduak",
  "install.copy.dnf.aria": "Kopiatu DNFrako aginduak",
  "install.copy.macos.aria": "Kopiatu Homebrewen agindua",
  "install.flatpak.body":
    "Zure Linux banaketak APT edo DNF erabiltzen ez badu, hau da gomendatutako aukera. Bi biltegi gehitzen dira: Flathub, <code>org.gnome.Platform</code> runtimea handik baitator, eta rFirmarena, horrela GNOME Software-n bilatzean ere ager dadin. <code>flatpak</code> eta <code>xdg-desktop-portal</code> instalatuta izatea besterik ez duzu behar.",
  "install.apt.body":
    "Debian, Ubuntu eta eratorrientzat. Agindu hauek GPG gakoa <code>/usr/share/keyrings/</code> karpetan gordetzen dute, eta biltegia APTren egungo formatuan gehitzen dute: <code>deb822</code>.",
  "install.dnf.body":
    "Fedorarentzat eta RPM paketeak erabiltzen dituzten beste banaketentzat. DNFk beti egiaztatuko ditu paketeen sinadura eta biltegiaren metadatuena (<code>gpgcheck=1</code> eta <code>repo_gpgcheck=1</code>).",
  "install.manual":
    "Eskuliburuan (gaztelaniaz) dituzu argibide zehatzak, gakoaren hatz-marka eta deskargak egiaztatzeko modua",
  "install.uninstall":
    "rFirma desinstalatu aurretik, sakatu <em>Ziurtagiria kendu</em> egoera-panelean, haren ziurtagiria nabigatzailean gera ez dadin.",
  "install.windows.title": "rFirma Windowsentzat",
  "install.windows.body":
    "Zure erabiltzailearentzat bakarrik instalatzen da, administratzaile-baimenik gabe. Windowsen dituzun ziurtagiriak erabiltzen ditu eta bere kabuz eguneratzen da.",
  "install.windows.download": "Deskargatu Windowseko instalatzailea",
  "install.windows.note":
    'Windowsek abisatuko dizu instalatzailea ez dagoela sinatuta: sakatu «Informazio gehiago» eta gero «Exekutatu hala ere». Deskarga egiaztatu nahi baduzu, alderatu haren hash-a <a href="https://github.com/sgomez/rfirma/releases/latest" target="_blank" rel="noopener noreferrer">Release</a>-ko <code>SHA256SUMS</code> fitxategian agertzen denarekin:',
  "install.macos.title": "rFirma macOSentzat",
  "install.macos.body":
    "macOS 15.4 edo berriagoa duten Apple Silicon Mac-entzat. Homebrew-rekin edo .dmg-arekin instala dezakezu; gero bere kabuz eguneratzen da.",
  "install.macos.download": "Deskargatu macOSeko .dmg-a",
  "install.macos.note":
    "Lehen aldian, macOSek ez dizu irekitzen utziko, Applek ez duelako sinatu. Baimentzeko, exekutatu hau Terminalean:",

  "transparency.kicker": "Gardentasuna",
  "transparency.title": "Kode osoa, ikusgai",
  "transparency.body":
    "rFirma software librea da, <strong>EUPL 1.2</strong> lizentziarekin, eta edonork audita dezake. Bai aplikazioa bai motor kriptografikoa biltegi publikoetan daude.",
  "transparency.repo1.title": "Aplikazioa eta FFI zubia",
  "transparency.repo1.body":
    '<a href="https://github.com/sgomez/rfirma" target="_blank" rel="noopener noreferrer">sgomez/rfirma</a>n daude Tauriko interfazea (Rust + React), FFI zubia (<code>rfirma-native-bridge</code>) eta enpaketatzea.',
  "transparency.repo2.title": "Jatorrizko motor kriptografikoa",
  "transparency.repo2.body":
    'Sinadurak eraikitzen dituen kodea <a href="https://github.com/ctt-gob-es/clienteafirma" target="_blank" rel="noopener noreferrer">ctt-gob-es/clienteafirma</a>rena da, GraalVM Native Image bidez liburutegi natibo gisa konpilatuta.',
  "transparency.key.title": "Paketeak sinatzeko gakoa",
  "transparency.key.body":
    'Deskargatu gako publikoa, <a href="https://rfirma.com/rfirma.asc">rfirma.asc</a>, eta egiaztatu haren hatz-marka <code>gpg --show-keys rfirma.asc</code> erabiliz:',

  "footer.tagline":
    "Zure mahaigainerako sinadura elektroniko natiboa, motor kriptografiko ofizialarekin eta Java instalatu gabe.",
  "footer.license": "EUPL 1.2 lizentzia",
  "footer.col.project": "Proiektua",
  "footer.repo": "Biltegia GitHuben",
  "footer.releases": "Releases",
  "footer.gpg": "GPG gako publikoa",
  "footer.privacy": "Pribatutasun-politika",
  "footer.col.origin": "Jatorria",
  "footer.clienteafirma": "clienteafirma",
  "footer.comparison": "AutoFirmarekiko desberdintasunak",

  "notFound.title": "Ez da orria aurkitu — rFirma",
  "notFound.description": "Ireki duzun helbidea ez dago rfirma.com webgunean.",
  "notFound.heading": "Orri hau ez dago",
  "notFound.body": "Baliteke esteka gaizki idatzita egotea edo orria lekuz aldatu izana.",
  "notFound.home": "Itzuli hasierara",
};
