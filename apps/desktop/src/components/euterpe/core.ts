/**
 * Shared helpers for the EUTERPE component system.
 *
 * Components here never invent colours or sizes: every value resolves to a
 * design token defined in `styles.css`, so light and dark mode are inherited
 * from the document root instead of being re-declared per component.
 */

/** Join class names, dropping falsy entries. */
export function cn(...parts: Array<string | false | null | undefined>): string {
  return parts.filter(Boolean).join(" ");
}

/** Shared focus ring used by every interactive component. */
export const focusRing =
  "focus:outline-none focus-visible:ring-2 focus-visible:ring-accent/60";
