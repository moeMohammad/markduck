// What a formula may cost. KaTeX's own `maxExpand` counts macro calls but not the size of their
// bodies, so two kilobytes of TeX could still unfold into millions of characters.

const MAX_LENGTH = 20_000;
const MAX_LENGTH_DEFINED = 500;
/** Hundreds of nested delimiters take seconds, and layout of nested fractions gets slow as well. */
const MAX_DEPTH = 100;
const MAX_EXPAND = 1000;
const MAX_EXPAND_DEFINED = 100;
/** Roughly the most characters that a formula with its own macros can become. */
const MAX_UNFOLDED = 20_000;

const DEFINES = /\\(?:[gex]?def|let|futurelet|global|long|newcommand|renewcommand|providecommand)(?![a-zA-Z])/;

export const definesMacros = (tex: string) => DEFINES.test(tex);

/** KaTeX's `maxExpand`: how many macros it may replace, its own included. */
export const expansions = (tex: string) =>
  definesMacros(tex) ? Math.min(MAX_EXPAND_DEFINED, Math.floor(MAX_UNFOLDED / tex.length)) : MAX_EXPAND;

function isDeep(tex: string): boolean {
  let depth = 0;
  for (const [token] of tex.matchAll(/\\left(?![a-zA-Z])|\\right(?![a-zA-Z])|\\.|[{}]/gs)) {
    if (token === "{" || token === "\\left") {
      if (++depth > MAX_DEPTH) return true;
    } else if (token === "}" || token === "\\right") depth--;
  }
  return false;
}

/** Such a formula stays as its source. */
export const isTooMuch = (tex: string) =>
  tex.length > MAX_LENGTH || (tex.length > MAX_LENGTH_DEFINED && definesMacros(tex)) || isDeep(tex);
