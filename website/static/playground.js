// Needs `highlight` from syntax.js and `encodeCode`/`decodeCode` from site.js.
const TIMEOUT_MS = 3000;

// URLs come from the template, so the site works under any base path.
const { worker: WORKER_URL, examples: EXAMPLES_URL } = document.getElementById("playground").dataset;

const source = document.getElementById("source");
const output = document.getElementById("output");
const status = document.getElementById("status");
const example = document.getElementById("example");
const mode = document.getElementById("mode");
const share = document.getElementById("share");
const highlighted = document.getElementById("highlight");

const STATUS = {
  0: ["ok", "Ok"],
  1: ["error", "Syntax error"],
  2: ["error", "Runtime error"],
};

function paint() {
  // A trailing newline needs content after it, or the last line collapses.
  highlighted.innerHTML = highlight(source.value) + "\n ";
  highlighted.scrollTop = source.scrollTop;
  highlighted.scrollLeft = source.scrollLeft;
}

function setStatus(kind, label) {
  status.className = `status ${kind}`;
  status.textContent = label;
}

function show(out, err) {
  output.replaceChildren(out);
  if (err) {
    const span = document.createElement("span");
    span.className = "stderr";
    span.textContent = err;
    output.append(span);
  }
}

let worker = null;

function run() {
  // A fresh worker per run: a trap or timeout can't leave bad state behind.
  if (worker) worker.terminate();
  worker = new Worker(WORKER_URL);
  const current = worker;
  const started = performance.now();

  const timer = setTimeout(() => {
    current.terminate();
    setStatus("error", "Timed out");
    show("", `Stopped after ${TIMEOUT_MS / 1000}s. Is there an infinite loop?`);
  }, TIMEOUT_MS);

  current.onmessage = ({ data }) => {
    clearTimeout(timer);
    current.terminate();
    const [kind, label] = STATUS[data.status];
    setStatus(kind, `${label} · ${Math.round(performance.now() - started)} ms`);
    show(data.out, data.err);
  };
  current.onerror = () => {
    clearTimeout(timer);
    setStatus("error", "Failed");
    show("", "Couldn't load the interpreter.");
  };

  setStatus("", "Running…");
  current.postMessage({ source: source.value, mode: Number(mode.value) });
}

function setSource(text) {
  source.value = text;
  paint();
  run();
}

async function loadExample(name) {
  const response = await fetch(`${EXAMPLES_URL}/${name}.griz`);
  history.replaceState(null, "", location.pathname);
  setSource(await response.text());
}

example.addEventListener("change", () => loadExample(example.value));
mode.addEventListener("change", run);
document.getElementById("run").addEventListener("click", run);

share.addEventListener("click", async () => {
  history.replaceState(null, "", `#code=${encodeCode(source.value)}`);
  try {
    await navigator.clipboard.writeText(location.href);
    share.textContent = "Link copied";
  } catch {
    share.textContent = "Link in address bar";
  }
  setTimeout(() => (share.textContent = "Share"), 2000);
});

source.addEventListener("input", () => {
  paint();
  example.value = "";
});
source.addEventListener("scroll", () => {
  highlighted.scrollTop = source.scrollTop;
  highlighted.scrollLeft = source.scrollLeft;
});
source.addEventListener("keydown", (e) => {
  if (e.key === "Enter" && (e.ctrlKey || e.metaKey)) {
    e.preventDefault();
    run();
  } else if (e.key === "Tab") {
    e.preventDefault();
    source.setRangeText("  ", source.selectionStart, source.selectionEnd, "end");
    paint();
  }
});

// Index 0 is the hidden "Your code" option, shown once the code is edited.
function showFirstExample() {
  example.selectedIndex = 1;
  loadExample(example.value);
}

// Code from a shared link wins over the default example.
const shared = location.hash.match(/^#code=(.*)$/);
if (shared) {
  example.value = "";
  try {
    setSource(decodeCode(shared[1]));
  } catch {
    showFirstExample();
  }
} else {
  showFirstExample();
}
