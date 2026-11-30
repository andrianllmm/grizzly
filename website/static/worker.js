// Runs the interpreter off the main thread, so a long run can be stopped.
const ready = WebAssembly.instantiateStreaming(fetch("grizzly.wasm"));

onmessage = async ({ data: { source, mode } }) => {
  const { instance } = await ready;
  const w = instance.exports;
  const bytes = new TextEncoder().encode(source);
  const ptr = w.alloc(bytes.length);
  new Uint8Array(w.memory.buffer, ptr, bytes.length).set(bytes);
  try {
    w.run(ptr, bytes.length, mode);
  } catch {
    // The browser's call stack is smaller than the native one.
    postMessage({ status: 2, out: "", err: "Stack overflow" });
    close();
    return;
  }
  w.dealloc(ptr, bytes.length);

  // Status byte, then output, `\0`, then errors.
  const result = new Uint8Array(w.memory.buffer, w.result_ptr(), w.result_len()).slice();
  const split = result.indexOf(0, 1);
  const text = new TextDecoder();
  postMessage({
    status: result[0],
    out: text.decode(result.slice(1, split)),
    err: text.decode(result.slice(split + 1)),
  });
};
