import type { Document, Heading } from "../src/api";

/** Hand-written HTML in the shape the core produces (docs/ipc.md). */
export const readme = {
  name: "README.md",
  title: "Tide tables",
  hasMath: true,
  hasMermaid: true,
  outline: [
    { level: 1, text: "Tide tables", id: "md-tide-tables" },
    { level: 2, text: "Getting started", id: "md-getting-started" },
    { level: 3, text: "From source", id: "md-from-source" },
    { level: 2, text: "How a prediction is made", id: "md-how" },
    { level: 2, text: "Harbours", id: "md-harbours" },
    { level: 2, text: "Notes", id: "md-notes" },
  ] as Heading[],
  html: `<details class="md-frontmatter" data-sourcepos="1:1-4:3"><summary>Frontmatter</summary><div class="md-code" data-lang="yaml"><pre><code><span class="hl-property">title</span>: <span class="hl-string">Tide tables</span>
<span class="hl-property">draft</span>: <span class="hl-constant">false</span>
</code></pre></div></details>
<h1 data-sourcepos="6:1-6:13" id="md-tide-tables">Tide tables</h1>
<p data-sourcepos="8:1-9:60">A small library that predicts high and low water for any harbour with known
<a href="docs/constituents.md">harmonic constituents</a>. It needs no network, no database and about 40 KB of memory, so it also runs on the plotter itself.</p>
<p data-sourcepos="11:1-11:80">Predictions are good to a few minutes in <strong>open water</strong> and somewhat worse up rivers; see <a href="#notes">the notes</a> before you trust them with a keel. Press <kbd>Ctrl</kbd> + <kbd>F</kbd> to search.</p>
<h2 data-sourcepos="13:1-13:18" id="md-getting-started">Getting started</h2>
<div class="md-code" data-lang="rust" data-sourcepos="15:1-24:3"><pre><code><span class="hl-comment">// Next high water at Dover, in local time.</span>
<span class="hl-keyword">use</span> <span class="hl-type">tides</span>::{<span class="hl-type">Harbour</span>, <span class="hl-type">Tide</span>};

<span class="hl-keyword">fn</span> <span class="hl-function">main</span>() -&gt; <span class="hl-type">Result</span>&lt;()&gt; {
    <span class="hl-keyword">let</span> dover = <span class="hl-type">Harbour</span>::<span class="hl-function">load</span>(<span class="hl-string">"dover"</span>)?;
    <span class="hl-keyword">let</span> next = dover.<span class="hl-function">after</span>(now()).<span class="hl-function">find</span>(|t| t.height &gt; <span class="hl-number">5.2</span>);
    <span class="hl-function">println!</span>(<span class="hl-string">"{}"</span>, next?);
}
</code></pre></div>
<h3 data-sourcepos="26:1-26:15" id="md-from-source">From source</h3>
<ol data-sourcepos="28:1-30:30">
<li data-sourcepos="28:1-28:40">Install a recent Rust toolchain.</li>
<li data-sourcepos="29:1-29:40">Run <code>cargo test --all</code> once, to fetch the reference data.</li>
<li data-sourcepos="30:1-30:30">Copy <code>config.example.toml</code> and set your home harbour.</li>
</ol>
<ul data-sourcepos="32:1-34:20">
<li class="md-task" data-sourcepos="32:1-32:30"><input type="checkbox" checked="" disabled=""> Semi-diurnal ports</li>
<li class="md-task" data-sourcepos="33:1-33:30"><input type="checkbox" checked="" disabled=""> Diurnal ports</li>
<li class="md-task" data-sourcepos="34:1-34:30"><input type="checkbox" disabled=""> River corrections</li>
</ul>
<h2 data-sourcepos="36:1-36:28" id="md-how">How a prediction is made</h2>
<p data-sourcepos="38:1-39:40">The height at time <span class="md-math">t</span> is a sum of cosines, one for each constituent <span class="md-math">k</span> with amplitude <span class="md-math">A_k</span> and speed <span class="md-math">\\omega_k</span>:</p>
<div class="md-math md-math-display" data-sourcepos="41:1-43:2">h(t) = Z_0 + \\sum_{k=1}^{37} f_k A_k \\cos\\left(\\omega_k t + V_k - \\varphi_k\\right)</div>
<div class="md-mermaid" data-sourcepos="45:1-50:3"><pre><code>flowchart LR
  A[Constituents] --> B(Sum of cosines)
  B --> C{Turning point?}
  C -->|yes| D[High or low water]
  C -->|no| B
</code></pre></div>
<blockquote data-sourcepos="52:1-53:30">
<p data-sourcepos="52:3-53:30">Time and tide wait for no man, but both can be computed in advance.</p>
</blockquote>
<h2 data-sourcepos="55:1-55:11" id="md-harbours">Harbours</h2>
<div class="md-table" data-sourcepos="57:1-61:50"><table data-sourcepos="57:1-61:50">
<thead><tr data-sourcepos="57:1-57:50"><th>Harbour</th><th>Type</th><th align="right">Mean range</th><th>Station</th></tr></thead>
<tbody><tr data-sourcepos="59:1-59:50"><td>Dover</td><td>Semi-diurnal</td><td align="right">5.9 m</td><td><code>GB-015</code></td></tr>
<tr data-sourcepos="60:1-60:50"><td>Mumbai</td><td>Mixed</td><td align="right">3.7 m</td><td><code>IN-043</code></td></tr>
<tr data-sourcepos="61:1-61:50"><td>Đồ Sơn</td><td>Diurnal</td><td align="right">3.1 m</td><td><code>VN-002</code></td></tr>
</tbody></table></div>
<div class="md-alert md-alert-warning" data-sourcepos="63:1-64:60"><p class="md-alert-title">Warning</p>
<p data-sourcepos="64:3-64:60">Storm surge is weather, not tide. It is not included, and it can add two metres.</p></div>
<div class="md-alert md-alert-note" data-sourcepos="66:1-67:60"><p class="md-alert-title">Note</p>
<p data-sourcepos="67:3-67:60">Heights are above chart datum, as printed on your chart.</p></div>
<h2 data-sourcepos="69:1-69:8" id="md-notes">Notes</h2>
<p data-sourcepos="71:1-71:90">Constituents drift over an 18.6-year cycle<sup><a href="#fn-1" id="md-fnref-1">1</a></sup>, so the tables carry nodal corrections until 2040. <del>The old format is still read.</del></p>
<details data-sourcepos="73:1-78:10"><summary>Why 37 constituents?</summary>
<p data-sourcepos="75:1-75:60">Because that is what the hydrographic offices publish; the remaining ones are smaller than a ripple.</p></details>
<hr data-sourcepos="80:1-80:3">
<p data-sourcepos="82:1-82:60">Released under the MIT licence.</p>
<section class="md-footnotes"><ol><li id="md-fn-1" data-sourcepos="84:1-84:60"><p data-sourcepos="84:7-84:60">The precession of the lunar nodes. <a href="#fnref-1">↩</a></p></li></ol></section>
`,
} satisfies Partial<Document>;

/** Numbered sections with several paragraphs each; every paragraph names its number. */
export function long(sections: number, edit: (n: number) => string = () => "") {
  const outline: Heading[] = [{ level: 1, text: "Long document", id: "md-long-document" }];
  let line = 1;
  let html = `<h1 data-sourcepos="1:1-1:15" id="md-long-document">Long document</h1>\n`;
  for (let n = 1; n <= sections; n++) {
    const extra = edit(n);
    if (extra) {
      line += 2;
      html += `<p data-sourcepos="${line}:1-${line}:20">${extra}</p>\n`;
    }
    line += 2;
    outline.push({ level: 2, text: `Section ${n}`, id: `md-section-${n}` });
    html += `<h2 data-sourcepos="${line}:1-${line}:12" id="md-section-${n}">Section ${n}</h2>\n`;
    for (const part of ["first", "second", "third"]) {
      line += 2;
      html += `<p data-sourcepos="${line}:1-${line}:80">This is the ${part} paragraph of section ${n}. It is long enough to wrap onto a second line in a window of ordinary width, as real paragraphs do.</p>\n`;
    }
  }
  return { html, outline, title: "Long document" };
}
