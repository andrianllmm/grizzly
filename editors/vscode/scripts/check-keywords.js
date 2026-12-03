// Fails if the highlighters' keywords drift from the interpreter's (src/keyword.rs):
// the VS Code grammar and the website's highlighter (website/static/syntax.js).

const fs = require("fs");
const path = require("path");

const root = path.join(__dirname, "..", "..", "..");
const read = (file) => fs.readFileSync(path.join(root, file), "utf8");

const expected = new Set([...read("src/keyword.rs").matchAll(/"(\w+)"\s*=>/g)].map((m) => m[1]));

const grammar = require("../syntaxes/grizzly.tmLanguage.json");
const grammarKeywords = grammar.repository.keywords.patterns.flatMap((p) =>
  p.match.match(/\(([^)]*)\)/)[1].split("|"),
);

// The Grizzly rule set's `kw` and `lit` rules, written as /\b(?:a|b)\b/y.
const syntax = read("website/static/syntax.js");
const grizzlyRules = syntax.slice(syntax.indexOf("grizzly: ["), syntax.indexOf("sql: ["));
const websiteKeywords = [...grizzlyRules.matchAll(/\["(?:kw|lit)", \/\\b\(\?:([^)]*)\)/g)].flatMap((m) =>
  m[1].split("|"),
);

let failed = false;
for (const [name, keywords] of [
  ["VS Code grammar", grammarKeywords],
  ["website/static/syntax.js", websiteKeywords],
]) {
  const actual = new Set(keywords);
  const missing = [...expected].filter((k) => !actual.has(k));
  const extra = [...actual].filter((k) => !expected.has(k));
  if (missing.length) console.error(`Missing from ${name}: ${missing.join(", ")}`);
  if (extra.length) console.error(`Not keywords in src/keyword.rs but in ${name}: ${extra.join(", ")}`);
  if (missing.length || extra.length) failed = true;
  else console.log(`${name} keywords match src/keyword.rs (${expected.size}).`);
}
if (failed) process.exit(1);
