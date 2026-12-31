/**
 * Text wider than on any device. It names the font of the CI machines, which is wider than
 * most, so that a layout that is too tight fails on every machine and not only there.
 */
export const WIDE_TEXT =
  '* { font-family: "DejaVu Sans", Verdana, sans-serif !important; letter-spacing: 0.12em !important; }';
