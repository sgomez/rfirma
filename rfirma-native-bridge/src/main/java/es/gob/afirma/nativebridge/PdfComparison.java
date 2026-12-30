//! Compara dos versiones de un PDF objeto a objeto desde el catálogo: todo lo alcanzable tiene que ser igual salvo el campo de una firma nueva y lo que escribe el firmador sin que se vea.
package es.gob.afirma.nativebridge;

import java.util.ArrayDeque;
import java.util.ArrayList;
import java.util.Arrays;
import java.util.Deque;
import java.util.HashSet;
import java.util.List;
import java.util.Set;

import com.aowagie.text.pdf.PRIndirectReference;
import com.aowagie.text.pdf.PRStream;
import com.aowagie.text.pdf.PdfArray;
import com.aowagie.text.pdf.PdfDictionary;
import com.aowagie.text.pdf.PdfName;
import com.aowagie.text.pdf.PdfObject;
import com.aowagie.text.pdf.PdfReader;
import com.aowagie.text.pdf.PdfString;

/** La comparacion de una version con la siguiente, que se le ha escrito detras; se usa una sola vez. */
final class PdfComparison {

    private static final PdfName SIG_FLAGS = new PdfName("SigFlags");
    private static final PdfName PERMS = new PdfName("Perms");
    private static final PdfName LOCK = new PdfName("Lock");
    private static final PdfName ITEXT_VERSION = new PdfName("ITXT");

    private static final Set<PdfName> CATALOG_APART =
            Set.of(PdfName.ACROFORM, PERMS, PdfName.METADATA);
    private static final Set<PdfName> FORM_APART =
            Set.of(PdfName.FIELDS, SIG_FLAGS, PdfName.DR, PdfName.DA, PdfName.NEEDAPPEARANCES);
    /** Los derechos de uso de Adobe, que el firmador del original quita. */
    private static final Set<PdfName> USAGE_RIGHTS =
            Set.of(new PdfName("UR"), new PdfName("UR3"));
    private static final Set<PdfName> INFO_APART =
            Set.of(new PdfName("ModDate"), new PdfName("Producer"));

    /** Lo que haria del campo algo mas que una firma. */
    private static final List<PdfName> NOT_IN_A_PLAIN_FIELD =
            List.of(PdfName.A, PdfName.AA, PdfName.KIDS, PdfName.PARENT, LOCK);

    private record Pair(PdfObject before, PdfObject after) { }

    private final PdfReader before;

    private final PdfReader after;

    private final Deque<Pair> pending = new ArrayDeque<>();

    private final Set<String> compared = new HashSet<>();

    private String signature;

    PdfComparison(final PdfReader before, final PdfReader after) {
        this.before = before;
        this.after = after;
    }

    boolean onlyAddsASignature() {
        signature = addedSignatureField();
        if (signature == null) {
            return false;
        }
        compared.add(referenceOf(before.getTrailer().get(PdfName.ROOT)));
        final PdfDictionary catalog = before.getCatalog();
        final PdfDictionary nextCatalog = after.getCatalog();
        compareEntries(catalog, nextCatalog, CATALOG_APART);
        compareEntries(dictionaryAt(catalog, PERMS), dictionaryAt(nextCatalog, PERMS), USAGE_RIGHTS);
        compareEntries(dictionaryAt(before.getTrailer(), PdfName.INFO),
                dictionaryAt(after.getTrailer(), PdfName.INFO), INFO_APART);
        return isTheSameForm(dictionaryAt(catalog, PdfName.ACROFORM),
                dictionaryAt(nextCatalog, PdfName.ACROFORM)) && everythingPendingIsTheSame();
    }

    /** La referencia del unico campo que gana el formulario, o {@code null} si no es solo una firma. */
    private String addedSignatureField() {
        final Set<String> known = new HashSet<>();
        for (final PdfObject field : fieldsOf(before)) {
            known.add(referenceOf(field));
        }
        PdfObject added = null;
        for (final PdfObject field : fieldsOf(after)) {
            final String reference = referenceOf(field);
            if (known.contains(reference)) {
                continue;
            }
            if (reference == null || added != null && !reference.equals(referenceOf(added))) {
                return null;
            }
            added = field;
        }
        if (added == null
                || resolved(before.getPdfObject(((PRIndirectReference) added).getNumber())) != null) {
            return null;
        }
        return resolved(added) instanceof PdfDictionary field && isAPlainSignatureField(field)
                ? referenceOf(added)
                : null;
    }

    private static List<PdfObject> fieldsOf(final PdfReader reader) {
        final PdfArray fields =
                dictionaryAt(reader.getCatalog(), PdfName.ACROFORM).getAsArray(PdfName.FIELDS);
        return fields == null ? List.of() : itemsOf(fields);
    }

    static boolean isAPlainSignatureField(final PdfDictionary field) {
        return PdfName.SIG.equals(field.getAsName(PdfName.FT))
                && PdfName.WIDGET.equals(field.getAsName(PdfName.SUBTYPE))
                && NOT_IN_A_PLAIN_FIELD.stream().allMatch(key -> field.get(key) == null);
    }

    /** El firmador pone {@code /DA} y {@code /DR} si faltan y quita {@code /NeedAppearances}; al reves, no. */
    private boolean isTheSameForm(final PdfDictionary form, final PdfDictionary nextForm) {
        compareEntries(form, nextForm, FORM_APART);
        if (form.get(PdfName.DA) != null) {
            pending.add(new Pair(form.get(PdfName.DA), nextForm.get(PdfName.DA)));
        }
        if (nextForm.get(PdfName.NEEDAPPEARANCES) != null) {
            pending.add(new Pair(form.get(PdfName.NEEDAPPEARANCES),
                    nextForm.get(PdfName.NEEDAPPEARANCES)));
        }
        compareResources(dictionaryAt(form, PdfName.DR), dictionaryAt(nextForm, PdfName.DR));
        return isTheSameListButForTheSignature(form.get(PdfName.FIELDS),
                nextForm.get(PdfName.FIELDS));
    }

    /** Los recursos por defecto pueden ganar entradas, que nada anterior usa, pero no cambiar las que hay. */
    private void compareResources(final PdfDictionary resources, final PdfDictionary nextResources) {
        for (final PdfName kind : resources.getKeys()) {
            final PdfObject named = resolved(resources.get(kind));
            final PdfObject nextNamed = resolved(nextResources.get(kind));
            if (named instanceof PdfDictionary known && nextNamed instanceof PdfDictionary next) {
                for (final PdfName name : known.getKeys()) {
                    pending.add(new Pair(known.get(name), next.get(name)));
                }
            }
            else {
                pending.add(new Pair(resources.get(kind), nextResources.get(kind)));
            }
        }
    }

    private void compareEntries(final PdfDictionary one, final PdfDictionary other,
            final Set<PdfName> apart) {
        final Set<PdfName> keys = new HashSet<>(one.getKeys());
        keys.addAll(other.getKeys());
        keys.removeAll(apart);
        for (final PdfName key : keys) {
            pending.add(new Pair(one.get(key), other.get(key)));
        }
    }

    private boolean everythingPendingIsTheSame() {
        while (!pending.isEmpty()) {
            final Pair pair = pending.poll();
            if (!isTheSame(pair.before(), pair.after())) {
                return false;
            }
        }
        return true;
    }

    private boolean isTheSame(final PdfObject one, final PdfObject other) {
        final PdfObject value = resolved(one);
        final PdfObject nextValue = resolved(other);
        if (value == null || nextValue == null) {
            return value == nextValue;
        }
        final String reference = referenceOf(one);
        if (reference == null ? referenceOf(other) != null : !reference.equals(referenceOf(other))) {
            return false;
        }
        if (reference != null && !compared.add(reference)) {
            return true;
        }
        if (value.type() != nextValue.type()) {
            return false;
        }
        if (value instanceof PRStream stream && !isUntouched(stream, (PRStream) nextValue)) {
            return false;
        }
        if (value instanceof PdfDictionary dictionary) {
            return isTheSameDictionary(dictionary, (PdfDictionary) nextValue);
        }
        if (value instanceof PdfArray array) {
            return isTheSameList(itemsOf(array), itemsOf((PdfArray) nextValue));
        }
        return Arrays.equals(bytesOf(value), bytesOf(nextValue));
    }

    /** Un firmador no reescribe ningun flujo: vale el que sigue en su sitio del fichero, y ninguno mas. */
    private static boolean isUntouched(final PRStream stream, final PRStream next) {
        return stream.getOffset() == next.getOffset() && stream.getLength() == next.getLength();
    }

    private boolean isTheSameDictionary(final PdfDictionary dictionary, final PdfDictionary next) {
        final boolean unmarked = dictionary.get(ITEXT_VERSION) == null;
        compareEntries(dictionary, next,
                unmarked ? Set.of(PdfName.ANNOTS, ITEXT_VERSION) : Set.of(PdfName.ANNOTS));
        return isTheSameListButForTheSignature(dictionary.get(PdfName.ANNOTS),
                next.get(PdfName.ANNOTS));
    }

    private boolean isTheSameListButForTheSignature(final PdfObject list, final PdfObject next) {
        final PdfObject items = resolved(list);
        final PdfObject nextItems = resolved(next);
        if (items != null && !(items instanceof PdfArray)
                || nextItems != null && !(nextItems instanceof PdfArray)) {
            return isTheSame(list, next);
        }
        final List<PdfObject> rest = new ArrayList<>(itemsOf((PdfArray) nextItems));
        rest.removeIf(item -> signature.equals(referenceOf(item)));
        return isTheSameList(itemsOf((PdfArray) items), rest);
    }

    private boolean isTheSameList(final List<PdfObject> items, final List<PdfObject> next) {
        if (items.size() != next.size()) {
            return false;
        }
        for (int i = 0; i < items.size(); i++) {
            pending.add(new Pair(items.get(i), next.get(i)));
        }
        return true;
    }

    private static List<PdfObject> itemsOf(final PdfArray array) {
        final List<PdfObject> items = new ArrayList<>();
        for (int i = 0; array != null && i < array.size(); i++) {
            items.add(array.getPdfObject(i));
        }
        return items;
    }

    private static byte[] bytesOf(final PdfObject value) {
        return value instanceof PdfString string ? string.getOriginalBytes() : value.getBytes();
    }

    private static PdfDictionary dictionaryAt(final PdfDictionary parent, final PdfName key) {
        final PdfDictionary found = parent.getAsDict(key);
        return found == null ? new PdfDictionary() : found;
    }

    /** El objeto, seguida su referencia; ninguno si es nulo o la referencia no lleva a nada. */
    private static PdfObject resolved(final PdfObject object) {
        final PdfObject value = PdfReader.getPdfObject(object);
        return value == null || value.isNull() ? null : value;
    }

    private static String referenceOf(final PdfObject object) {
        return object instanceof PRIndirectReference reference
                ? reference.getNumber() + " " + reference.getGeneration()
                : null;
    }
}
