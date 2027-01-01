/**
 * Checks whether `value` is an object with keys, not `null` or an array. For
 * example, before reading the fields of parsed or imported data.
 */
export function isPlainObject(value) {
  return value !== null && typeof value === 'object' && !Array.isArray(value);
}
