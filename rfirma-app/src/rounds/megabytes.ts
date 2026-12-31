//! Un tamaño en bytes, escrito en MB para el idioma de la ventana. Sin React.

const BYTES_PER_MEGABYTE = 1024 * 1024;

/** Redondea hacia arriba a la décima, para que un byte de más se note. */
export function inMegabytes(bytes: number, language: string): string {
  const tenths = Math.ceil((bytes * 10) / BYTES_PER_MEGABYTE);
  return new Intl.NumberFormat(language, { maximumFractionDigits: 1 }).format(tenths / 10);
}
