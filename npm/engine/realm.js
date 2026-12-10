// Runs one Cincel script the way the native QuickJS sandbox does: the prelude, then the script
// under the file name script.ts (the prelude finds each call's line in stack traces by that name),
// with lazy `field` and `lib` namespaces, in a realm of its own so runs share no globals.

const SCRIPT_LINE = /script\.ts:(\d+)/;
/** Same limit as the native sandbox; only Node can interrupt a running script. */
const TIME_LIMIT_MS = 10_000;

/**
 * The program evaluated in the realm. The script runs through a direct `eval` so it sees the
 * prelude's declarations, and each library the same way on first use.
 */
function program(prelude) {
  return `${prelude}
;const __libraries = JSON.parse(__librariesJson);
const __loaded = new Map();
function __loadLibrary(name) {
  if (!__loaded.has(name)) {
    const sources = __libraries[name];
    if (!sources) throw new Error("no library \`" + name + "\`");
    const code = sources.map(([source]) => source).join("\\n");
    __loaded.set(name, eval(code + "\\n;" + name + "\\n//# sourceURL=prelude_" + name + ".js"));
  }
  return __loaded.get(name);
}
eval(__script);
//# sourceURL=prelude.js`;
}

/** The line in script.ts an exception came from, from its stack, when the stack shows one. */
function scriptLine(error) {
  const match = SCRIPT_LINE.exec(typeof error?.stack === "string" ? error.stack : "");
  return match ? Number(match[1]) : undefined;
}

function messageOf(error) {
  if (error && typeof error.message === "string") return error.message;
  return typeof error === "string" ? error : "a non-error value was thrown";
}

/** Node: a fresh `vm` context per run, with the native sandbox's time limit. */
async function nodeEvaluator() {
  const vm = await import("node:vm");
  return (code, globals) => vm.runInContext(code, vm.createContext({ ...globals }), { filename: "prelude.js", timeout: TIME_LIMIT_MS });
}

/** Browsers: a fresh same-origin iframe per run. Workers have no DOM and use their own global. */
function browserEvaluator() {
  if (typeof document === "undefined") {
    return (code, globals) => {
      Object.assign(globalThis, globals);
      try {
        return (0, eval)(code);
      } finally {
        for (const name of Object.keys(globals)) delete globalThis[name];
      }
    };
  }
  return (code, globals) => {
    const frame = document.createElement("iframe");
    frame.style.display = "none";
    document.body.appendChild(frame);
    try {
      Object.assign(frame.contentWindow, globals);
      return frame.contentWindow.eval(code);
    } finally {
      frame.remove();
    }
  };
}

export async function createRunner(bindings) {
  const isNode = typeof process !== "undefined" && process.versions?.node !== undefined;
  const evaluate = isNode ? await nodeEvaluator() : browserEvaluator();
  const code = program(bindings.prelude());
  const librariesJson = bindings.libraries();
  /** Runs `source` on `engine` and returns its report; throws the script's error. */
  return (engine, source) => {
    const javascript = engine.beginRun(source);
    let failure;
    try {
      evaluate(code, {
        __host: (json, line) => engine.record(json, line),
        __print: (text) => engine.print(text),
        __specJson: engine.specJson(),
        __librariesJson: librariesJson,
        __script: `${javascript}\n//# sourceURL=script.ts`,
      });
    } catch (error) {
      // A trap inside the engine leaves nothing to finish; the caller reports the crash.
      if (error instanceof WebAssembly.RuntimeError) throw error;
      failure = error;
    }
    const message = failure === undefined ? undefined : messageOf(failure);
    return engine.finishRun(message, failure === undefined ? undefined : scriptLine(failure));
  };
}
