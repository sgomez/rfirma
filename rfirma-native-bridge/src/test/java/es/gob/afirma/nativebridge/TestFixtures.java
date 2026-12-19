package es.gob.afirma.nativebridge;

import java.io.ByteArrayOutputStream;
import java.io.InputStream;
import java.nio.charset.StandardCharsets;
import java.nio.file.Files;
import java.nio.file.Path;
import java.security.KeyStore;
import java.security.PrivateKey;
import java.security.Signature;
import java.security.cert.Certificate;
import java.security.cert.X509Certificate;
import java.util.ArrayList;
import java.util.Base64;
import java.util.Enumeration;
import java.util.List;
import java.util.Properties;

import com.aowagie.text.Document;
import com.aowagie.text.Paragraph;
import com.aowagie.text.Rectangle;
import com.aowagie.text.pdf.PRIndirectReference;
import com.aowagie.text.pdf.PdfAnnotation;
import com.aowagie.text.pdf.PdfArray;
import com.aowagie.text.pdf.PdfDictionary;
import com.aowagie.text.pdf.PdfFormField;
import com.aowagie.text.pdf.PdfName;
import com.aowagie.text.pdf.PdfReader;
import com.aowagie.text.pdf.PdfString;
import com.aowagie.text.pdf.PdfWriter;

/**
 * Material de las pruebas del puente.
 *
 * <p>El certificado sale del kit FNMT versionado en {@code testdata/fnmt/}: es
 * material publico por diseno, con la contrasena publicada por su emisor. El
 * certificado personal del titular no se usa en ningun punto del proyecto.
 *
 * <p>El PDF se fabrica aqui en vez de versionarlo: es una pagina, lo genera
 * iText —que ya esta en el classpath por afirma-crypto-pdf— y asi no hay un
 * binario mas que explicar en el repositorio.
 */
final class TestFixtures {

    /** Camino feliz del kit: RSA 2048, OCSP good, caduca el 2028-10-30. */
    private static final Path ACTIVE_P12 = Path.of("..", "testdata", "fnmt", "active-rsa.p12");
    /** El segundo certificado del kit. Aqui solo se usa por ser OTRO, no por estar revocado. */
    private static final Path REVOKED_P12 = Path.of("..", "testdata", "fnmt", "revoked-rsa.p12");
    /** El caducado del kit. Su contrasena NO es la de los otros dos (ver testdata/fnmt/README.md). */
    private static final Path EXPIRED_P12 = Path.of("..", "testdata", "fnmt", "expired-rsa.p12");
    /** Certificado con seudonimo de empleado publico del kit (notAfter 2027-02-05). */
    private static final Path PSEUDONYM_P12 = Path.of("..", "testdata", "fnmt", "pseudonym-rsa.p12");
    private static final char[] PASSWORD = "1234".toCharArray();
    private static final char[] EXPIRED_PASSWORD = "G5cp,fYC9gje".toCharArray();
    private static final String SIGN_ALGORITHM = "SHA256withRSA";
    /** El {@code /SubFilter} que ningun detector de formato PAdES/CAdES del original reconoce. */
    private static final String UNRECOGNIZED_SUBFILTER = "rfirma.unknown-format";

    /** Nombre de campo que el {@code HashMap} de {@code AcroFields} pone antes que {@code Signature1}. */
    static final String FIRST_SIGNATURE_FIELD = "EarlierSignature";

    static final String TEXT_FIELD = "Nombre";

    private static final Rectangle TEXT_FIELD_BOX = new Rectangle(100, 300, 300, 330);

    private TestFixtures() { }

    static byte[] samplePdf() throws Exception {
        final ByteArrayOutputStream out = new ByteArrayOutputStream();
        final Document document = new Document();
        PdfWriter.getInstance(document, out);
        document.open();
        document.add(new Paragraph("Documento de prueba de rfirma."));
        document.close();
        return out.toByteArray();
    }

    /** Un PDF de {@code pages} paginas, una linea en cada una. */
    static byte[] pdfOfPages(final int pages) throws Exception {
        final ByteArrayOutputStream out = new ByteArrayOutputStream();
        final Document document = new Document();
        PdfWriter.getInstance(document, out);
        document.open();
        for (int page = 1; page <= pages; page++) {
            if (page > 1) {
                document.newPage();
            }
            document.add(new Paragraph("Pagina " + page));
        }
        document.close();
        return out.toByteArray();
    }

    /** El mismo PDF firmado con la version de su cabecera cambiada, que cae dentro del {@code ByteRange}. */
    static byte[] withOneByteChangedInsideTheSignedRange(final byte[] pdf) {
        final int header = new String(pdf, StandardCharsets.ISO_8859_1).indexOf("%PDF-1.");
        if (header < 0) {
            throw new IllegalArgumentException("el PDF no trae encabezado");
        }
        final byte[] altered = pdf.clone();
        final int version = header + "%PDF-1.".length();
        altered[version] = (byte) (altered[version] == '7' ? '4' : '7');
        return altered;
    }

    /** PDF certificado sin cambios permitidos con una segunda firma en una revision posterior. */
    static byte[] certifiedPdfWithSignatureInALaterRevision() throws Exception {
        final Properties certificationLevel = new Properties();
        certificationLevel.setProperty("certificationLevel", "1");
        final byte[] certified =
                pades(samplePdf(), certificateChain(), privateKey(), certificationLevel);

        // /M tiene resolucion de segundo.
        Thread.sleep(1_100);

        final Properties overCertified = new Properties();
        overCertified.setProperty("allowSigningCertifiedPdfs", "true");
        return pades(certified, otherCertificateChain(), otherPrivateKey(), overCertified);
    }

    /**
     * PDF certificado dos veces —primero admitiendo formularios, despues sin cambios permitidos y
     * con el otro certificado— y firmado al final con el caducado del kit.
     */
    static byte[] pdfCertifiedTwiceAndSignedAfter() throws Exception {
        final Properties formsAllowed = new Properties();
        formsAllowed.setProperty("certificationLevel", "2");
        final byte[] first = pades(samplePdf(), certificateChain(), privateKey(), formsAllowed);
        Thread.sleep(1_100);

        final Properties closing = new Properties();
        closing.setProperty("certificationLevel", "1");
        closing.setProperty("allowSigningCertifiedPdfs", "true");
        final byte[] closed = pades(first, otherCertificateChain(), otherPrivateKey(), closing);
        Thread.sleep(1_100);

        final Properties overCertified = new Properties();
        overCertified.setProperty("allowSigningCertifiedPdfs", "true");
        return pades(closed, expiredCertificateChain(), expiredPrivateKey(), overCertified);
    }

    /** Dos firmas corrientes, sin certificacion, la segunda en una revision posterior. */
    static byte[] pdfWithTwoOrdinarySignatures() throws Exception {
        final byte[] once = pades(samplePdf(), certificateChain(), privateKey(), new Properties());
        Thread.sleep(1_100);
        return pades(once, otherCertificateChain(), otherPrivateKey(), new Properties());
    }

    /**
     * Una firma en un campo visible de nombre {@link #FIRST_SIGNATURE_FIELD} y una cofirma visible
     * nueva solapada con ella, sin nada despues: iText lista primero el campo de la antigua.
     */
    static byte[] pdfWithAVisibleCosignOverTheFirstSignature() throws Exception {
        final byte[] once = signedInTheFirstSignatureField();
        Thread.sleep(1_100);
        return pades(once, otherCertificateChain(), otherPrivateKey(),
                visibleAt(new Rectangle(150, 620, 350, 720)));
    }

    /**
     * Una firma en un campo visible de nombre {@link #FIRST_SIGNATURE_FIELD} y {@code cosigns}
     * cofirmas visibles apartadas de ella y entre si, sin nada despues de la ultima.
     */
    static byte[] pdfWithVisibleCosignsApartFromTheFirstSignature(final int cosigns)
            throws Exception {
        byte[] pdf = signedInTheFirstSignatureField();
        for (int cosign = 0; cosign < cosigns; cosign++) {
            Thread.sleep(1_100);
            final int bottom = 450 - 150 * cosign;
            pdf = pades(pdf, otherCertificateChain(), otherPrivateKey(),
                    visibleAt(new Rectangle(100, bottom, 300, bottom + 100)));
        }
        return pdf;
    }

    private static byte[] signedInTheFirstSignatureField() throws Exception {
        final Properties inTheField = new Properties();
        inTheField.setProperty("signatureField", FIRST_SIGNATURE_FIELD);
        return pades(pdfWithAnEmptySignatureField(FIRST_SIGNATURE_FIELD,
                new Rectangle(100, 600, 300, 700)), certificateChain(), privateKey(), inTheField);
    }

    private static Properties visibleAt(final Rectangle box) {
        final Properties visible = new Properties();
        visible.setProperty("signaturePage", "1");
        visible.setProperty("signaturePositionOnPageLowerLeftX", corner(box.getLeft()));
        visible.setProperty("signaturePositionOnPageLowerLeftY", corner(box.getBottom()));
        visible.setProperty("signaturePositionOnPageUpperRightX", corner(box.getRight()));
        visible.setProperty("signaturePositionOnPageUpperRightY", corner(box.getTop()));
        return visible;
    }

    private static String corner(final float coordinate) {
        return Integer.toString(Math.round(coordinate));
    }

    private static byte[] pdfWithAnEmptySignatureField(final String name, final Rectangle box)
            throws Exception {
        final ByteArrayOutputStream out = new ByteArrayOutputStream();
        final Document document = new Document();
        final PdfWriter writer = PdfWriter.getInstance(document, out);
        document.open();
        document.add(new Paragraph("Documento de prueba de rfirma."));
        final PdfFormField field = PdfFormField.createSignature(writer);
        field.setWidget(box, new PdfName("I"));
        field.setFieldName(name);
        field.setFlags(PdfAnnotation.FLAGS_PRINT);
        field.setPage(1);
        writer.addAnnotation(field);
        document.close();
        return out.toByteArray();
    }

    /**
     * El PDF firmado con un {@code /SubFilter} que el original no reconoce, en
     * vez de con {@code ETSI.CAdES.detached}: la firma sigue siendo integra.
     */
    static byte[] signedWithUnrecognizedSubFilter(final byte[] pdf, final X509Certificate[] chain,
            final PrivateKey key) throws Exception {
        final Properties extraParams = new Properties();
        extraParams.setProperty("signatureSubFilter", UNRECOGNIZED_SUBFILTER);
        return pades(pdf, chain, key, extraParams);
    }

    private static byte[] pades(final byte[] pdf, final X509Certificate[] chain,
            final PrivateKey key, final Properties extraParams) throws Exception {
        final PadesBridge.PreSignResult pre =
                PadesBridge.preSign(pdf, SIGN_ALGORITHM, chain, extraParams);

        final Signature signature = Signature.getInstance(SIGN_ALGORITHM);
        signature.initSign(key);
        signature.update(Base64.getDecoder().decode(pre.preSignB64()));

        return PadesBridge.postSign(pdf, chain, pre.stamp(), pre.session(),
                Base64.getEncoder().encodeToString(signature.sign()));
    }

    /**
     * Repinta la pagina en una revision incremental posterior a la firma, que es
     * el ataque que el original llama PDF Shadow Attack.
     */
    static byte[] withThePageRepaintedAfterSigning(final byte[] pdf) throws Exception {
        final PdfReader reader = new PdfReader(pdf);
        final int page =
                ((PRIndirectReference) reader.getPageN(1).get(PdfName.CONTENTS)).getNumber();
        final String painting = "1 0 0 RG 1 0 0 rg 50 50 400 300 re f\n";
        return withAnObjectRewrittenAfterSigning(pdf, page,
                "<< /Length " + painting.length() + " >>\nstream\n" + painting + "endstream");
    }

    /** Un PDF con el campo de texto {@link #TEXT_FIELD}, firmado dos veces sin firma visible. */
    static byte[] pdfWithATextFieldSignedTwice() throws Exception {
        final ByteArrayOutputStream out = new ByteArrayOutputStream();
        final Document document = new Document();
        final PdfWriter writer = PdfWriter.getInstance(document, out);
        document.open();
        document.add(new Paragraph("Formulario de prueba de rfirma."));
        final PdfFormField field = PdfFormField.createTextField(writer, false, false, 0);
        field.setWidget(TEXT_FIELD_BOX, new PdfName("I"));
        field.setFieldName(TEXT_FIELD);
        field.setValueAsString("antes");
        field.setFlags(PdfAnnotation.FLAGS_PRINT);
        field.setPage(1);
        writer.addAnnotation(field);
        document.close();

        final byte[] once = pades(out.toByteArray(), certificateChain(), privateKey(),
                new Properties());
        Thread.sleep(1_100);
        return pades(once, otherCertificateChain(), otherPrivateKey(), new Properties());
    }

    /** Cambia el valor de {@link #TEXT_FIELD} en una revision incremental sin firmar. */
    static byte[] withTheTextFieldFilledInAfterSigning(final byte[] pdf) throws Exception {
        final PdfReader reader = new PdfReader(pdf);
        final PdfArray fields =
                reader.getCatalog().getAsDict(PdfName.ACROFORM).getAsArray(PdfName.FIELDS);
        for (int i = 0; i < fields.size(); i++) {
            final PdfDictionary field =
                    (PdfDictionary) PdfReader.getPdfObject(fields.getPdfObject(i));
            final PdfString name = field.getAsString(PdfName.T);
            if (name != null && TEXT_FIELD.equals(name.toUnicodeString())) {
                return withAnObjectRewrittenAfterSigning(pdf,
                        ((PRIndirectReference) fields.getPdfObject(i)).getNumber(),
                        "<< /FT /Tx /T (" + TEXT_FIELD + ") /V (despues) /Type /Annot"
                                + " /Subtype /Widget /F 4 /Rect [100 300 300 330] /P "
                                + reader.getPageOrigRef(1).getNumber() + " 0 R >>");
            }
        }
        throw new IllegalStateException("sin campo " + TEXT_FIELD);
    }

    /**
     * Reescribe un objeto en una revision incremental. Se escribe a mano porque el PDF
     * firmado cierra con un flujo de referencias cruzadas y una tabla clasica encadenada
     * a el no la lee ni iText.
     */
    private static byte[] withAnObjectRewrittenAfterSigning(final byte[] pdf, final int number,
            final String body) throws Exception {
        final PdfReader reader = new PdfReader(pdf);
        final int root = ((PRIndirectReference) reader.getTrailer().get(PdfName.ROOT)).getNumber();
        final int table = reader.getXrefSize();

        final String rewritten = "\n" + number + " 0 obj\n" + body + "\nendobj\n";
        final int objectOffset = pdf.length + 1;
        final int tableOffset = pdf.length + rewritten.length();

        final ByteArrayOutputStream rows = new ByteArrayOutputStream();
        rows.write(new byte[] {0, 0, 0, 0, 0, (byte) 0xff, (byte) 0xff});
        rows.write(inUse(objectOffset));
        rows.write(inUse(tableOffset));

        final String opening = table + " 0 obj\n<< /Type /XRef /Size " + (table + 1)
                + " /Index [0 1 " + number + " 1 " + table + " 1] /W [1 4 2] /Root " + root
                + " 0 R /Prev " + reader.getLastXref() + " /Length " + rows.size()
                + " >>\nstream\n";
        final String closing = "\nendstream\nendobj\nstartxref\n" + tableOffset + "\n%%EOF\n";

        final ByteArrayOutputStream out = new ByteArrayOutputStream();
        out.write(pdf);
        out.write(rewritten.getBytes(StandardCharsets.ISO_8859_1));
        out.write(opening.getBytes(StandardCharsets.ISO_8859_1));
        out.write(rows.toByteArray());
        out.write(closing.getBytes(StandardCharsets.ISO_8859_1));
        return out.toByteArray();
    }

    private static byte[] inUse(final int offset) {
        return new byte[] {1, (byte) (offset >>> 24), (byte) (offset >>> 16),
                (byte) (offset >>> 8), (byte) offset, 0, 0};
    }

    /** Los 64 bytes que firman las pruebas de CAdES, donde el documento da igual. */
    static byte[] challenge() {
        final byte[] challenge = new byte[64];
        for (int i = 0; i < challenge.length; i++) {
            challenge[i] = (byte) i;
        }
        return challenge;
    }

    static KeyStore keyStore() throws Exception {
        return keyStore(ACTIVE_P12);
    }

    private static KeyStore keyStore(final Path p12) throws Exception {
        return keyStore(p12, PASSWORD);
    }

    private static KeyStore keyStore(final Path p12, final char[] password) throws Exception {
        final KeyStore ks = KeyStore.getInstance("PKCS12");
        try (InputStream in = Files.newInputStream(p12)) {
            ks.load(in, password);
        }
        return ks;
    }

    static String alias() throws Exception {
        return alias(keyStore());
    }

    private static String alias(final KeyStore ks) throws Exception {
        for (final Enumeration<String> aliases = ks.aliases(); aliases.hasMoreElements();) {
            final String alias = aliases.nextElement();
            if (ks.isKeyEntry(alias)) {
                return alias;
            }
        }
        throw new IllegalStateException("el kit FNMT no tiene ninguna entrada con clave privada");
    }

    static X509Certificate[] certificateChain() throws Exception {
        return certificateChain(keyStore());
    }

    /** Otra cadena distinta del kit, para las pruebas que necesitan una que no sea la del sello. */
    static X509Certificate[] otherCertificateChain() throws Exception {
        return certificateChain(keyStore(REVOKED_P12));
    }

    /** El certificado de titular del camino feliz, suelto. */
    static X509Certificate activeCertificate() throws Exception {
        return certificateChain()[0];
    }

    /**
     * El certificado <b>caducado</b> del kit (notAfter 2020-11-08), suelto.
     *
     * <p>Es lo que hace observable el {@code nonexpired} implicito de la ETSI
     * que hereda el motor de filtros (ID-254): sin el, «se oculta el caducado»
     * no se puede distinguir de «no se filtro nada».
     */
    static X509Certificate expiredCertificate() throws Exception {
        return expiredCertificateChain()[0];
    }

    /** La cadena del certificado caducado del kit. */
    static X509Certificate[] expiredCertificateChain() throws Exception {
        return certificateChain(keyStore(EXPIRED_P12, EXPIRED_PASSWORD));
    }

    /** La clave privada del certificado caducado del kit. */
    static PrivateKey expiredPrivateKey() throws Exception {
        final KeyStore ks = keyStore(EXPIRED_P12, EXPIRED_PASSWORD);
        return (PrivateKey) ks.getKey(alias(ks), EXPIRED_PASSWORD);
    }

    /** El certificado con seudonimo de empleado publico del kit, suelto. */
    static X509Certificate pseudonymCertificate() throws Exception {
        final KeyStore ks = keyStore(PSEUDONYM_P12);
        return certificateChain(ks)[0];
    }

    private static X509Certificate[] certificateChain(final KeyStore ks) throws Exception {
        final Certificate[] chain = ks.getCertificateChain(alias(ks));
        final List<X509Certificate> certs = new ArrayList<>();
        for (final Certificate cert : chain) {
            certs.add((X509Certificate) cert);
        }
        return certs.toArray(new X509Certificate[0]);
    }

    /** La cadena tal y como la recibe la frontera FFI: Base64 separado por ';'. */
    static String certificateChainB64() throws Exception {
        final StringBuilder sb = new StringBuilder();
        for (final X509Certificate cert : certificateChain()) {
            if (sb.length() > 0) {
                sb.append(';');
            }
            sb.append(Base64.getEncoder().encodeToString(cert.getEncoded()));
        }
        return sb.toString();
    }

    static PrivateKey privateKey() throws Exception {
        return (PrivateKey) keyStore().getKey(alias(), PASSWORD);
    }

    /** La clave privada de {@link #otherCertificateChain()}. */
    static PrivateKey otherPrivateKey() throws Exception {
        final KeyStore ks = keyStore(REVOKED_P12);
        return (PrivateKey) ks.getKey(alias(ks), PASSWORD);
    }
}
