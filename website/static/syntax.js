// A small regex highlighter for Grizzly, SQL, and Python. One pass, first rule that matches wins.
// Grizzly strings are scanned by hand, since they hold escapes and `{expr}` interpolations.

const RULES = {
  grizzly: [
    ["com", /#.*/y],
    ["num", /\d+(?:\.\d+)?/y],
    ["kw", /\b(?:return|if|then|else|match|case|for|in|while|and|or|not|table)\b/y],
    ["lit", /\b(?:true|false|null)\b/y],
    ["fn", /\b[A-Za-z_]\w*(?=\s*\()/y],
    ["op", /\|>|\|=|->|=>/y],
  ],
  sql: [
    ["com", /--.*/y],
    ["str", /'(?:''|[^'\n])*'?/y],
    ["num", /\d+(?:\.\d+)?/y],
    ["kw", /\b(?:SELECT|FROM|WHERE|AND|OR|NOT|GROUP|BY|ORDER|AS|DESC|ASC|JOIN|ON|LEFT|LIMIT|HAVING)\b/iy],
    ["fn", /\b[A-Za-z_]\w*(?=\s*\()/y],
  ],
  python: [
    ["com", /#.*/y],
    ["str", /"(?:\\.|[^"\\\n])*"?|'(?:\\.|[^'\\\n])*'?/y],
    ["num", /\d+(?:\.\d+)?/y],
    ["kw", /\b(?:and|or|not|in|if|else|for|lambda|return|def|import|as)\b/y],
    ["lit", /\b(?:True|False|None)\b/y],
    ["fn", /\b[A-Za-z_]\w*(?=\s*\()/y],
  ],
};

function escape(text) {
  return text.replace(/&/g, "&amp;").replace(/</g, "&lt;").replace(/>/g, "&gt;");
}

const span = (kind, text) => `<span class="hl-${kind}">${escape(text)}</span>`;

// Escapes the scanner accepts (src/scanner.rs).
const ESCAPES = new Set(["n", "t", '"', "\\", "{", "}"]);

// Highlights from `i`. Inside an interpolation, stops before its closing `}` or at a newline.
function scan(source, i, lang, interpolating) {
  const rules = RULES[lang];
  let html = "";
  let plain = "";
  let depth = 0;
  outer: while (i < source.length) {
    const c = source[i];
    if (interpolating) {
      if (c === "\n" || (c === "}" && depth === 0)) break;
      if (c === "{") depth++;
      if (c === "}") depth--;
    }
    if (lang === "grizzly" && c === '"') {
      const str = scanString(source, i);
      html += escape(plain) + str.html;
      plain = "";
      i = str.i;
      continue;
    }
    for (const [kind, re] of rules) {
      re.lastIndex = i;
      const match = re.exec(source);
      if (match && match[0]) {
        html += escape(plain) + span(kind, match[0]);
        plain = "";
        i += match[0].length;
        continue outer;
      }
    }
    // Skip a whole word at once, so a rule can't match from its middle.
    const word = /\w+|./sy;
    word.lastIndex = i;
    const skipped = word.exec(source)[0];
    plain += skipped;
    i += skipped.length;
  }
  return { html: html + escape(plain), i };
}

// Highlights the Grizzly string starting at the `"` at `i`, ending at its closing `"` or the line's end.
function scanString(source, i) {
  let html = "";
  let text = '"';
  const flush = () => {
    if (text) html += span("str", text);
    text = "";
  };
  i++;
  while (i < source.length && source[i] !== "\n") {
    const c = source[i];
    if (c === '"') {
      text += c;
      i++;
      break;
    }
    if (c === "\\" && ESCAPES.has(source[i + 1])) {
      flush();
      html += span("esc", source.slice(i, i + 2));
      i += 2;
    } else if (c === "{") {
      flush();
      const inner = scan(source, i + 1, "grizzly", true);
      html += span("interp", "{") + inner.html;
      i = inner.i;
      if (source[i] === "}") {
        html += span("interp", "}");
        i++;
      }
    } else {
      text += c;
      i++;
    }
  }
  flush();
  return { html, i };
}

function highlight(source, lang = "grizzly") {
  return scan(source, 0, lang, false).html;
}

// Fence names used in Markdown, mapped to a rule set.
const ALIASES = { grizzly: "grizzly", griz: "grizzly", sql: "sql", python: "python", py: "python" };

addEventListener("DOMContentLoaded", () => {
  for (const code of document.querySelectorAll("code[data-lang]")) {
    const lang = ALIASES[code.dataset.lang];
    if (lang) code.innerHTML = highlight(code.textContent, lang);
  }
});
