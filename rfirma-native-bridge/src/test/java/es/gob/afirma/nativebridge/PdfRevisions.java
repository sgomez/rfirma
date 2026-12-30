package es.gob.afirma.nativebridge;

import java.io.ByteArrayOutputStream;
import java.nio.charset.StandardCharsets;
import java.util.HexFormat;
import java.util.Map;
import java.util.Properties;
import java.util.TreeMap;
import java.util.function.Consumer;

import com.aowagie.text.pdf.PRIndirectReference;
import com.aowagie.text.pdf.PdfArray;
import com.aowagie.text.pdf.PdfDictionary;
import com.aowagie.text.pdf.PdfLiteral;
import com.aowagie.text.pdf.PdfName;
import com.aowagie.text.pdf.PdfNumber;
import com.aowagie.text.pdf.PdfObject;
import com.aowagie.text.pdf.PdfReader;
import com.aowagie.text.pdf.PdfString;

/** Revisiones incrementales de un PDF: la firma como una mas, y los cambios sin firmar que se cuelan antes. */
final class PdfRevisions {

    private PdfRevisions() { }

    static byte[] signed(final byte[] pdf) throws Exception {
        return ByteRangeSamples.signedWith(pdf, incremental());
    }

    static byte[] signedVisibly(final byte[] pdf, final String pages) throws Exception {
        final Properties visible = incremental();
        visible.setProperty("signaturePages", pages);
        visible.setProperty("signaturePositionOnPageLowerLeftX", "100");
        visible.setProperty("signaturePositionOnPageLowerLeftY", "100");
        visible.setProperty("signaturePositionOnPageUpperRightX", "300");
        visible.setProperty("signaturePositionOnPageUpperRightY", "200");
        visible.setProperty("layer2Text", "Firmado por la prueba");
        return ByteRangeSamples.signedWith(pdf, visible);
    }

    static byte[] signedWithTheExpiredCertificate(final byte[] pdf) throws Exception {
        return TestFixtures.pades(pdf, TestFixtures.expiredCertificateChain(),
                TestFixtures.expiredPrivateKey(), incremental());
    }

    static Properties incremental() {
        final Properties options = new Properties();
        options.setProperty("alwaysCreateRevision", "true");
        return options;
    }

    static byte[] withThePagePainted(final byte[] pdf, final int page) throws Exception {
        final String painting = "1 0 0 rg 50 50 400 300 re f\n";
        final int added = new PdfReader(pdf).getXrefSize();
        return withThePageDictionary(pdf, page, dictionary -> {
            final PdfArray contents = new PdfArray(dictionary.get(PdfName.CONTENTS));
            contents.add(new PdfLiteral(added + " 0 R"));
            dictionary.put(PdfName.CONTENTS, contents);
        }, Map.of(added, new PdfLiteral("<< /Length " + painting.length() + " >>\nstream\n"
                + painting + "endstream")));
    }

    static byte[] withANote(final byte[] pdf, final int page) throws Exception {
        final int added = new PdfReader(pdf).getXrefSize();
        return withThePageDictionary(pdf, page, dictionary -> annotate(dictionary, added),
                Map.of(added, new PdfLiteral("<< /Type /Annot /Subtype /Text"
                        + " /Rect [400 400 420 420] /Contents (nota) >>")));
    }

    static byte[] withATextField(final byte[] pdf, final int page) throws Exception {
        final PdfReader reader = new PdfReader(pdf);
        final int added = reader.getXrefSize();
        final PdfDictionary dictionary = reader.getPageN(page);
        annotate(dictionary, added);
        final PdfDictionary catalog = reader.getCatalog();
        catalog.getAsDict(PdfName.ACROFORM).getAsArray(PdfName.FIELDS)
                .add(new PdfLiteral(added + " 0 R"));
        return withObjects(pdf, Map.of(
                reader.getPageOrigRef(page).getNumber(), dictionary,
                rootOf(reader), catalog,
                added, new PdfLiteral("<< /FT /Tx /T (Importe) /V (1000000) /Type /Annot"
                        + " /Subtype /Widget /F 4 /Rect [100 300 300 330] >>")));
    }

    private static void annotate(final PdfDictionary page, final int annotation) {
        final PdfArray annotations = page.getAsArray(PdfName.ANNOTS) == null
                ? new PdfArray()
                : page.getAsArray(PdfName.ANNOTS);
        annotations.add(new PdfLiteral(annotation + " 0 R"));
        page.put(PdfName.ANNOTS, annotations);
    }

    static byte[] withThePageDictionary(final byte[] pdf, final int page,
            final Consumer<PdfDictionary> edit) throws Exception {
        return withThePageDictionary(pdf, page, edit, Map.of());
    }

    private static byte[] withThePageDictionary(final byte[] pdf, final int page,
            final Consumer<PdfDictionary> edit, final Map<Integer, PdfObject> more)
            throws Exception {
        final PdfReader reader = new PdfReader(pdf);
        final PdfDictionary dictionary = reader.getPageN(page);
        edit.accept(dictionary);
        final Map<Integer, PdfObject> objects = new TreeMap<>(more);
        objects.put(reader.getPageOrigRef(page).getNumber(), dictionary);
        return withObjects(pdf, objects);
    }

    /** El objeto del nodo raiz del arbol de paginas, con la primera pagina repetida al final. */
    static byte[] withAPageMore(final byte[] pdf) throws Exception {
        final PdfReader reader = new PdfReader(pdf);
        final PRIndirectReference reference =
                (PRIndirectReference) reader.getCatalog().get(PdfName.PAGES);
        final PdfDictionary pages = (PdfDictionary) PdfReader.getPdfObject(reference);
        final PdfArray kids = pages.getAsArray(PdfName.KIDS);
        kids.add(kids.getPdfObject(0));
        pages.put(PdfName.COUNT, new PdfNumber(kids.size()));
        return withObjects(pdf, Map.of(reference.getNumber(), pages));
    }

    static byte[] withAnotherTitle(final byte[] pdf) throws Exception {
        final PRIndirectReference reference =
                (PRIndirectReference) new PdfReader(pdf).getTrailer().get(PdfName.INFO);
        return withObjects(pdf, Map.of(reference.getNumber(),
                new PdfLiteral("<< /Title (Otro contrato) >>")));
    }

    static byte[] withTheCatalog(final byte[] pdf, final Consumer<PdfDictionary> edit)
            throws Exception {
        final PdfReader reader = new PdfReader(pdf);
        final PdfDictionary catalog = reader.getCatalog();
        edit.accept(catalog);
        return withObjects(pdf, Map.of(rootOf(reader), catalog));
    }

    private static int rootOf(final PdfReader reader) {
        return ((PRIndirectReference) reader.getTrailer().get(PdfName.ROOT)).getNumber();
    }

    /** Una revision con esos objetos reescritos y una tabla clasica encadenada a la anterior. */
    static byte[] withObjects(final byte[] pdf, final Map<Integer, ? extends PdfObject> objects)
            throws Exception {
        final PdfReader reader = new PdfReader(pdf);
        if (reader.isNewXrefType()) {
            throw new IllegalArgumentException("la tabla clasica no se encadena a un flujo");
        }
        final ByteArrayOutputStream out = new ByteArrayOutputStream();
        out.write(pdf);
        final Map<Integer, Integer> offsets = new TreeMap<>();
        int size = reader.getXrefSize();
        for (final Map.Entry<Integer, ? extends PdfObject> object : objects.entrySet()) {
            write(out, "\n");
            offsets.put(object.getKey(), out.size());
            size = Math.max(size, object.getKey() + 1);
            write(out, object.getKey() + " 0 obj\n");
            write(out, printed(object.getValue()));
            write(out, "\nendobj\n");
        }
        final int table = out.size();
        write(out, "xref\n0 1\n0000000000 65535 f \n");
        for (final Map.Entry<Integer, Integer> offset : offsets.entrySet()) {
            write(out, String.format("%d 1%n%010d 00000 n %n", offset.getKey(), offset.getValue())
                    .replace(System.lineSeparator(), "\n"));
        }
        write(out, "trailer\n<< /Size " + size + " /Root "
                + reader.getTrailer().get(PdfName.ROOT) + " /Info "
                + reader.getTrailer().get(PdfName.INFO) + " /Prev " + reader.getLastXref()
                + " >>\nstartxref\n" + table + "\n%%EOF\n");
        return out.toByteArray();
    }

    /** El objeto como se escribe en el fichero: iText solo lo hace con un escritor detras. */
    private static String printed(final PdfObject object) {
        final StringBuilder text = new StringBuilder();
        if (object instanceof PdfDictionary dictionary) {
            text.append("<<");
            for (final PdfName key : dictionary.getKeys()) {
                text.append(' ').append(key).append(' ').append(printed(dictionary.get(key)));
            }
            return text.append(" >>").toString();
        }
        if (object instanceof PdfArray array) {
            text.append('[');
            for (int i = 0; i < array.size(); i++) {
                text.append(' ').append(printed(array.getPdfObject(i)));
            }
            return text.append(" ]").toString();
        }
        return object instanceof PdfString string
                ? "<" + HexFormat.of().formatHex(string.getOriginalBytes()) + ">"
                : object.toString();
    }

    static byte[] withASinglePageThatInheritsEverything() throws Exception {
        final byte[] pdf = TestFixtures.samplePdf();
        final PdfReader reader = new PdfReader(pdf);
        final PRIndirectReference root =
                (PRIndirectReference) reader.getCatalog().get(PdfName.PAGES);
        final PdfDictionary pages = (PdfDictionary) PdfReader.getPdfObject(root);
        final PdfDictionary page = reader.getPageN(1);
        for (final PdfName inherited : new PdfName[] {PdfName.MEDIABOX, PdfName.RESOURCES}) {
            pages.put(inherited, page.get(inherited));
            page.remove(inherited);
        }
        pages.put(PdfName.ROTATE, new PdfNumber(90));
        page.remove(PdfName.ROTATE);
        return withObjects(pdf, Map.of(root.getNumber(), pages,
                reader.getPageOrigRef(1).getNumber(), page));
    }

    private static void write(final ByteArrayOutputStream out, final String text) {
        out.writeBytes(text.getBytes(StandardCharsets.ISO_8859_1));
    }
}
