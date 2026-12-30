//! Si una versión de un PDF extiende a otra: conserva sus bytes, añade una sola firma y no cambia nada más de lo que se ve; lo que no se puede comparar no extiende.
package es.gob.afirma.nativebridge;

import java.io.IOException;
import java.util.ArrayList;
import java.util.Arrays;
import java.util.List;

import com.aowagie.text.pdf.AcroFields;
import com.aowagie.text.pdf.PdfReader;

/** El juicio de una version de un PDF contra la anterior. */
final class VersionExtension {

    private VersionExtension() { }

    /** El veredicto, con el nombre con el que cruza a Rust. */
    enum Verdict {
        EXTENDS("extends"),
        PREVIOUS_BYTES_LOST("previousBytesLost"),
        NOT_ONE_MORE_SIGNATURE("notOneMoreSignature"),
        BROKEN_SIGNATURE("brokenSignature"),
        DOCUMENT_NOT_COVERED("documentNotCovered"),
        CONTENT_CHANGED("contentChanged"),
        NOT_COMPARABLE("notComparable");

        private final String wireName;

        Verdict(final String wireName) {
            this.wireName = wireName;
        }

        String wireName() {
            return wireName;
        }
    }

    static Verdict judge(final byte[] previous, final byte[] next) {
        if (next.length < previous.length
                || !Arrays.equals(previous, 0, previous.length, next, 0, previous.length)) {
            return Verdict.PREVIOUS_BYTES_LOST;
        }
        try {
            return judgeWhatWasAdded(new PdfReader(previous), new PdfReader(next), next);
        }
        catch (final IOException | RuntimeException | StackOverflowError e) {
            return Verdict.NOT_COMPARABLE;
        }
    }

    private static Verdict judgeWhatWasAdded(final PdfReader before, final PdfReader after,
            final byte[] next) {
        if (!isReadAsWritten(before) || !isReadAsWritten(after)) {
            return Verdict.NOT_COMPARABLE;
        }
        final AcroFields fields = after.getAcroFields();
        final String added = onlyAddedSignature(before.getAcroFields(), fields);
        if (added == null) {
            return Verdict.NOT_ONE_MORE_SIGNATURE;
        }
        if (!allSignaturesHold(next)) {
            return Verdict.BROKEN_SIGNATURE;
        }
        if (!fields.signatureCoversWholeDocument(added)) {
            return Verdict.DOCUMENT_NOT_COVERED;
        }
        return new PdfComparison(before, after).onlyAddsASignature()
                ? Verdict.EXTENDS
                : Verdict.CONTENT_CHANGED;
    }

    /** Ni cifrado ni con la tabla de referencias adivinada por iText, que otro visor adivinaria de otra forma. */
    private static boolean isReadAsWritten(final PdfReader reader) {
        return !reader.isEncrypted() && !reader.isRebuilt();
    }

    private static String onlyAddedSignature(final AcroFields before, final AcroFields after) {
        final List<String> added = new ArrayList<>(after.getSignatureNames());
        final List<String> known = before.getSignatureNames();
        if (!added.containsAll(known)) {
            return null;
        }
        added.removeAll(known);
        return added.size() == 1 && !PreviousSignaturesBridge.isTimestamp(after, added.get(0))
                ? added.get(0)
                : null;
    }

    private static boolean allSignaturesHold(final byte[] pdf) {
        final List<PreviousSignaturesBridge.Signature> signatures =
                PreviousSignaturesBridge.read(pdf).signatures();
        return !signatures.isEmpty() && signatures.stream().noneMatch(signature ->
                signature.validity() == PreviousSignaturesBridge.Validity.INVALID);
    }
}
