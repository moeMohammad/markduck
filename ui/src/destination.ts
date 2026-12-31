/**
 * The destination as it really is. Web addresses are normalized by the URL parser, which turns
 * look-alike letters into `xn--…`; anything else has invisible and direction-changing characters escaped.
 */
export function destination(href: string): string {
  if (/^(https?|mailto):/i.test(href.trim())) {
    try {
      return new URL(href).href;
    } catch {
      // Not a valid address; show it as written.
    }
  }
  return href.replace(/[\p{Cc}\p{Cf}\u2028\u2029]/gu, (char) => encodeURIComponent(char));
}

/** Short enough for the narrowest window. */
const HOST_END = 26;

/**
 * Splits a destination by what may be cut when space is short: the path first, then the beginning
 * of the host, never its end. Who owns an address stands at the end of the host.
 */
export function splitDestination(text: string): { start: string; hostEnd: string; rest: string } {
  const host = /^(https?:\/\/)([^/?#]*)/i.exec(text);
  if (!host) return { start: "", hostEnd: "", rest: text };
  const end = host[0].length;
  const cut = Math.max(host[1]!.length + host[2]!.lastIndexOf("@") + 1, end - HOST_END);
  return { start: text.slice(0, cut), hostEnd: text.slice(cut, end), rest: text.slice(end) };
}
