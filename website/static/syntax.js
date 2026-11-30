// A small regex highlighter for Grizzly and SQL. One pass, first rule that matches wins.

const RULES = {
  grizzly: [
    ["com", /#.*/y],
    ["str", /"(?:\\.|[^"\\\n])*"?/y],
    ["num", /\d+(?:\.\d+)?/y],
    ["kw", /\b(?:return|if|else|match|case|for|in|while|and|or|not|table)\b/y],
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

function highlight(source, lang = "grizzly") {
  const rules = RULES[lang];
  let html = "";
  let plain = "";
  let i = 0;
  outer: while (i < source.length) {
    for (const [kind, re] of rules) {
      re.lastIndex = i;
      const match = re.exec(source);
      if (match && match[0]) {
        html += escape(plain) + `<span class="hl-${kind}">${escape(match[0])}</span>`;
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
  return html + escape(plain);
}

// Fence names used in Markdown, mapped to a rule set.
const ALIASES = { grizzly: "grizzly", griz: "grizzly", sql: "sql", python: "python", py: "python" };

addEventListener("DOMContentLoaded", () => {
  for (const code of document.querySelectorAll("code[data-lang]")) {
    const lang = ALIASES[code.dataset.lang];
    if (lang) code.innerHTML = highlight(code.textContent, lang);
  }
});
