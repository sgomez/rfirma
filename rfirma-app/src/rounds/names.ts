//! Los nombres de quienes faltan por firmar mientras se escriben: un campo por persona, con uno vacío siempre al final. Sin React.

export interface NameField {
  key: number;
  name: string;
}

let lastKey = 0;

function fieldOf(name: string): NameField {
  lastKey += 1;
  return { key: lastKey, name };
}

function withBlank(fields: readonly NameField[]): readonly NameField[] {
  return fields.at(-1)?.name === "" ? fields : [...fields, fieldOf("")];
}

export function fieldsOf(names: readonly string[]): readonly NameField[] {
  return withBlank(names.map(fieldOf));
}

/** Los nombres escritos, sin los campos vacíos. */
export function namesIn(fields: readonly NameField[]): readonly string[] {
  return fields.map(({ name }) => name.trim()).filter((name) => name !== "");
}

export function renamed(
  fields: readonly NameField[],
  key: number,
  name: string,
): readonly NameField[] {
  return withBlank(fields.map((field) => (field.key === key ? { ...field, name } : field)));
}

export function without(fields: readonly NameField[], key: number): readonly NameField[] {
  return withBlank(fields.filter((field) => field.key !== key));
}

/** Los nombres de un texto pegado, separados por líneas, comas o puntos y comas. */
export function pastedNames(text: string): readonly string[] {
  return text
    .split(/[\r\n\t,;]+/)
    .map((name) => name.trim())
    .filter((name) => name !== "");
}

/** Los pegados, a partir de ese campo. */
export function spread(
  fields: readonly NameField[],
  key: number,
  names: readonly string[],
): readonly NameField[] {
  return withBlank(
    fields.flatMap((field) => {
      if (field.key !== key) return [field];
      const [first = "", ...rest] = names;
      return [{ ...field, name: first }, ...rest.map(fieldOf)];
    }),
  );
}
