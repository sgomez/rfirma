package es.gob.afirma.nativebridge;

import static org.junit.jupiter.api.Assertions.assertArrayEquals;
import static org.junit.jupiter.api.Assertions.assertEquals;
import static org.junit.jupiter.api.Assertions.assertFalse;
import static org.junit.jupiter.api.Assertions.assertTrue;

import java.io.ByteArrayOutputStream;
import java.nio.charset.StandardCharsets;
import java.util.Arrays;
import java.util.Calendar;
import java.util.Map;

import org.junit.jupiter.api.BeforeAll;
import org.junit.jupiter.api.Test;

import com.aowagie.text.pdf.PRIndirectReference;
import com.aowagie.text.pdf.PdfArray;
import com.aowagie.text.pdf.PdfBoolean;
import com.aowagie.text.pdf.PdfDictionary;
import com.aowagie.text.pdf.PdfName;
import com.aowagie.text.pdf.PdfNumber;
import com.aowagie.text.pdf.PdfReader;
import com.aowagie.text.pdf.PdfStamper;

import es.gob.afirma.nativebridge.VersionExtension.Verdict;

/** Que version de un PDF extiende a otra y cual no: la comparacion va siempre entre la anterior y la nueva. */
class VersionExtensionTest {

    private static final int PAGES = 12;

    /** Las constantes de {@code PdfWriter}, que iText no exporta. */
    private static final int ALLOW_PRINTING = 4 + 2048;
    private static final int STANDARD_ENCRYPTION_128 = 1;

    private static byte[] unsigned;

    private static byte[] original;

    @BeforeAll
    static void sign_the_original() throws Exception {
        unsigned = TestFixtures.pdfOfPages(PAGES);
        original = PdfRevisions.signedVisibly(unsigned, "1");
    }

    private static void assertExtends(final byte[] previous, final byte[] next) {
        assertEquals(Verdict.EXTENDS, VersionExtension.judge(previous, next));
    }

    private static void assertRefused(final Verdict expected, final byte[] previous,
            final byte[] next) {
        assertEquals(expected, VersionExtension.judge(previous, next));
    }

    /** Lo que hace quien cuela un cambio: lo mete en una revision y firma encima. */
    private static void assertRefusedWhenSignedOver(final byte[] tampered) throws Exception {
        assertRefused(Verdict.CONTENT_CHANGED, original, PdfRevisions.signed(tampered));
    }

    @Test
    void an_incremental_first_signature_keeps_every_byte_and_extends_the_document()
            throws Exception {
        final byte[] signed = PdfRevisions.signed(unsigned);

        assertArrayEquals(unsigned, Arrays.copyOf(signed, unsigned.length));
        assertExtends(unsigned, signed);
        assertExtends(unsigned, original);
    }

    @Test
    void one_more_signature_extends_the_version_whether_invisible_or_visible() throws Exception {
        assertExtends(original, PdfRevisions.signed(original));
        assertExtends(original, PdfRevisions.signedVisibly(original, "2"));
    }

    @Test
    void a_visible_signature_over_another_one_extends_the_version() throws Exception {
        assertExtends(original, PdfRevisions.signedVisibly(original, "1"));
    }

    @Test
    void a_signature_shown_on_every_page_extends_the_version() throws Exception {
        assertExtends(original, PdfRevisions.signedVisibly(original, "all"));
    }

    @Test
    void a_signature_over_a_form_with_a_compressed_reference_table_extends_the_version()
            throws Exception {
        final byte[] form = TestFixtures.pdfWithATextFieldSignedTwice();

        assertExtends(form, PdfRevisions.signedVisibly(form, "1"));
    }

    @Test
    void a_page_that_inherits_its_size_and_turn_from_its_parent_is_not_a_change()
            throws Exception {
        final byte[] inheriting = PdfRevisions.withASinglePageThatInheritsEverything();

        assertExtends(inheriting, PdfRevisions.signedVisibly(inheriting, "1"));
    }

    @Test
    void a_signature_that_drops_the_usage_rights_of_adobe_extends_the_version() throws Exception {
        final byte[] extended = PdfRevisions.withTheCatalog(unsigned, catalog -> {
            final PdfDictionary permissions = new PdfDictionary();
            permissions.put(new PdfName("UR3"), new PdfDictionary());
            catalog.put(new PdfName("Perms"), permissions);
        });

        assertExtends(extended, PdfRevisions.signed(extended));
    }

    @Test
    void an_expired_certificate_does_not_break_the_chain() throws Exception {
        final byte[] second = PdfRevisions.signedWithTheExpiredCertificate(original);

        assertExtends(original, second);
        assertExtends(second, PdfRevisions.signed(second));
    }

    @Test
    void a_version_that_loses_a_previous_byte_is_refused() throws Exception {
        final byte[] next = PdfRevisions.signed(original);
        next[original.length / 2] ^= 1;

        assertRefused(Verdict.PREVIOUS_BYTES_LOST, original, next);
        assertRefused(Verdict.PREVIOUS_BYTES_LOST, original,
                Arrays.copyOf(original, original.length - 1));
        assertRefused(Verdict.PREVIOUS_BYTES_LOST, unsigned, ByteRangeSamples.signed(unsigned));
    }

    @Test
    void a_version_without_a_new_signature_is_refused() throws Exception {
        assertRefused(Verdict.NOT_ONE_MORE_SIGNATURE, original, original);
        assertRefused(Verdict.NOT_ONE_MORE_SIGNATURE, original,
                PdfRevisions.withThePagePainted(original, 1));
    }

    @Test
    void a_version_with_two_new_signatures_is_refused() throws Exception {
        assertRefused(Verdict.NOT_ONE_MORE_SIGNATURE, original,
                PdfRevisions.signed(PdfRevisions.signed(original)));
    }

    @Test
    void a_document_timestamp_is_not_the_signature_that_was_missing() throws Exception {
        final var stamp = PdfRevisions.incremental();
        stamp.setProperty("signatureSubFilter", "ETSI.RFC3161");

        assertRefused(Verdict.NOT_ONE_MORE_SIGNATURE, original,
                ByteRangeSamples.signedWith(original, stamp));
    }

    @Test
    void a_version_whose_new_signature_does_not_hold_is_refused() throws Exception {
        final byte[] next = PdfRevisions.signed(original);
        final int date = new String(next, StandardCharsets.ISO_8859_1).lastIndexOf("/M(D:2")
                + "/M(D:2".length();
        next[date] = '1';

        assertRefused(Verdict.BROKEN_SIGNATURE, original, next);
    }

    @Test
    void a_signature_over_a_broken_one_is_refused() throws Exception {
        final byte[] broken = TestFixtures.withOneByteChangedInsideTheSignedRange(original);

        assertRefused(Verdict.BROKEN_SIGNATURE, broken, PdfRevisions.signed(broken));
    }

    @Test
    void a_broken_signature_with_an_expired_certificate_is_refused() throws Exception {
        final byte[] broken = TestFixtures.withOneByteChangedInsideTheSignedRange(
                PdfRevisions.signedWithTheExpiredCertificate(unsigned));

        assertRefused(Verdict.BROKEN_SIGNATURE, broken, PdfRevisions.signed(broken));
    }

    @Test
    void a_version_with_something_after_its_last_signature_is_refused() throws Exception {
        final byte[] next = PdfRevisions.signed(original);

        assertRefused(Verdict.DOCUMENT_NOT_COVERED, original,
                PdfRevisions.withThePagePainted(next, 1));
        assertRefused(Verdict.DOCUMENT_NOT_COVERED, original,
                ByteRangeSamples.withSpareBytesAfterTheLastEof(next));
    }

    @Test
    void content_changed_before_signing_is_refused_on_any_page() throws Exception {
        assertRefusedWhenSignedOver(PdfRevisions.withThePagePainted(original, 1));
        assertRefusedWhenSignedOver(PdfRevisions.withThePagePainted(original, PAGES));
    }

    @Test
    void a_page_turned_cropped_or_added_before_signing_is_refused() throws Exception {
        assertRefusedWhenSignedOver(PdfRevisions.withThePageDictionary(original, PAGES,
                page -> page.put(PdfName.ROTATE, new PdfNumber(180))));
        assertRefusedWhenSignedOver(PdfRevisions.withThePageDictionary(original, PAGES,
                page -> page.put(PdfName.CROPBOX, new PdfArray(new PdfNumber(1)))));
        assertRefusedWhenSignedOver(PdfRevisions.withAPageMore(original));
    }

    @Test
    void a_resource_that_the_page_shares_changed_before_signing_is_refused() throws Exception {
        final PdfReader reader = new PdfReader(original);
        final PdfDictionary fonts = reader.getPageN(PAGES).getAsDict(PdfName.RESOURCES)
                .getAsDict(PdfName.FONT);
        final PRIndirectReference reference =
                (PRIndirectReference) fonts.get(fonts.getKeys().iterator().next());
        final PdfDictionary font = (PdfDictionary) PdfReader.getPdfObject(reference);
        font.put(PdfName.BASEFONT, PdfName.ZAPFDINGBATS);

        assertRefusedWhenSignedOver(
                PdfRevisions.withObjects(original, Map.of(reference.getNumber(), font)));
    }

    @Test
    void an_annotation_added_before_signing_is_refused_on_any_page() throws Exception {
        assertRefusedWhenSignedOver(PdfRevisions.withANote(original, 1));
        assertRefusedWhenSignedOver(PdfRevisions.withANote(original, PAGES));
    }

    @Test
    void an_annotation_removed_or_moved_before_signing_is_refused() throws Exception {
        final byte[] noted = PdfRevisions.signed(PdfRevisions.withANote(unsigned, PAGES));

        assertRefused(Verdict.CONTENT_CHANGED, noted, PdfRevisions.signed(
                PdfRevisions.withThePageDictionary(noted, PAGES,
                        page -> page.remove(PdfName.ANNOTS))));

        final PRIndirectReference reference = (PRIndirectReference) new PdfReader(noted)
                .getPageN(PAGES).getAsArray(PdfName.ANNOTS).getPdfObject(0);
        final PdfDictionary note = (PdfDictionary) PdfReader.getPdfObject(reference);
        final PdfArray moved = new PdfArray();
        moved.add(new int[] {10, 10, 30, 30});
        note.put(PdfName.RECT, moved);
        assertRefused(Verdict.CONTENT_CHANGED, noted, PdfRevisions.signed(
                PdfRevisions.withObjects(noted, Map.of(reference.getNumber(), note))));
    }

    @Test
    void the_look_of_a_previous_signature_changed_before_signing_is_refused() throws Exception {
        final PRIndirectReference reference = (PRIndirectReference) new PdfReader(original)
                .getPageN(1).getAsArray(PdfName.ANNOTS).getPdfObject(0);
        final PdfDictionary widget = (PdfDictionary) PdfReader.getPdfObject(reference);
        widget.remove(PdfName.AP);

        assertRefusedWhenSignedOver(
                PdfRevisions.withObjects(original, Map.of(reference.getNumber(), widget)));
    }

    @Test
    void a_field_filled_in_before_signing_is_refused() throws Exception {
        final byte[] form = TestFixtures.pdfWithATextFieldSignedTwice();

        assertRefused(Verdict.CONTENT_CHANGED, form, PdfRevisions.signed(
                TestFixtures.withTheTextFieldFilledInAfterSigning(form)));
    }

    @Test
    void a_field_added_before_signing_is_refused() throws Exception {
        assertRefusedWhenSignedOver(PdfRevisions.withATextField(original, PAGES));
    }

    @Test
    void a_catalog_with_something_new_besides_the_signature_is_refused() throws Exception {
        assertRefusedWhenSignedOver(PdfRevisions.withTheCatalog(original,
                catalog -> catalog.put(PdfName.OPENACTION, new PdfDictionary())));
        assertRefusedWhenSignedOver(PdfRevisions.withTheCatalog(original,
                catalog -> catalog.getAsDict(PdfName.ACROFORM)
                        .put(new PdfName("CO"), new PdfArray())));
    }

    @Test
    void a_signature_that_stops_asking_to_redraw_the_fields_extends_the_version() throws Exception {
        final byte[] redrawn = PdfRevisions.withTheCatalog(unsigned, catalog -> {
            final PdfDictionary form = new PdfDictionary();
            form.put(PdfName.FIELDS, new PdfArray());
            form.put(PdfName.NEEDAPPEARANCES, PdfBoolean.PDFTRUE);
            catalog.put(PdfName.ACROFORM, form);
        });

        assertExtends(redrawn, PdfRevisions.signed(redrawn));
    }

    @Test
    void a_signature_whose_field_carries_an_action_is_refused() throws Exception {
        final byte[] form = TestFixtures.pdfWithATextFieldSignedTwice();
        final byte[] next = PdfRevisions.signed(original);

        assertTrue(PdfComparison.isAPlainSignatureField(lastField(next)));
        for (final PdfName key : new PdfName[] {PdfName.A, PdfName.AA, PdfName.KIDS,
                PdfName.PARENT, new PdfName("Lock")}) {
            final PdfDictionary field = lastField(next);
            field.put(key, new PdfDictionary());
            assertFalse(PdfComparison.isAPlainSignatureField(field), key.toString());
        }
        final PdfReader reader = new PdfReader(form);
        assertFalse(PdfComparison.isAPlainSignatureField((PdfDictionary) PdfReader
                .getPdfObject(reader.getCatalog().getAsDict(PdfName.ACROFORM)
                        .getAsArray(PdfName.FIELDS).getPdfObject(0))));
    }

    private static PdfDictionary lastField(final byte[] pdf) throws Exception {
        final PdfArray fields = new PdfReader(pdf).getCatalog().getAsDict(PdfName.ACROFORM)
                .getAsArray(PdfName.FIELDS);
        return (PdfDictionary) PdfReader.getPdfObject(fields.getPdfObject(fields.size() - 1));
    }

    @Test
    void the_title_of_the_document_changed_before_signing_is_refused() throws Exception {
        assertRefusedWhenSignedOver(PdfRevisions.withAnotherTitle(original));
    }

    @Test
    void what_cannot_be_compared_is_refused() throws Exception {
        final byte[] garbage = "esto no es un PDF".getBytes(StandardCharsets.US_ASCII);
        final byte[] longer = "esto no es un PDF, ni esto".getBytes(StandardCharsets.US_ASCII);
        assertRefused(Verdict.NOT_COMPARABLE, garbage, longer);

        final byte[] withoutItsTable = PdfRevisions.signed(original);
        final int pointer = new String(withoutItsTable, StandardCharsets.ISO_8859_1)
                .lastIndexOf("startxref") + "startxref\n".length();
        withoutItsTable[pointer] = '9';
        assertRefused(Verdict.NOT_COMPARABLE, original, withoutItsTable);

        final byte[] encrypted = encrypted();
        assertRefused(Verdict.NOT_COMPARABLE, encrypted,
                (new String(encrypted, StandardCharsets.ISO_8859_1) + "\n")
                        .getBytes(StandardCharsets.ISO_8859_1));
    }

    private static byte[] encrypted() throws Exception {
        final var out = new ByteArrayOutputStream();
        final var stamper = new PdfStamper(new PdfReader(unsigned), out,
                Calendar.getInstance());
        stamper.setEncryption(new byte[0], "propietario".getBytes(StandardCharsets.US_ASCII),
                ALLOW_PRINTING, STANDARD_ENCRYPTION_128);
        stamper.close();
        return out.toByteArray();
    }
}
