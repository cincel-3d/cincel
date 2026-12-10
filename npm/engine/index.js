// @cincel-3d/engine: Cincel's modeling engine in WebAssembly for browsers and Node. A `Cincel` is
// one modeling session: run TypeScript scripts, look at the model, measure it, export it.

import init, { Engine, apiDeclarations as declarations, initSync, lastPanic, libraries, prelude } from "./wasm/cincel_wasm.js";
import { createRunner } from "./realm.js";

const WASM_URL = new URL("./wasm/cincel_wasm_bg.wasm", import.meta.url);
let loading;

/** Loads the WebAssembly module once: from disk in Node, over fetch in browsers. */
function load() {
  loading ??= (async () => {
    const isNode = typeof process !== "undefined" && process.versions?.node !== undefined;
    if (isNode) {
      const { readFile } = await import("node:fs/promises");
      initSync({ module: await readFile(WASM_URL) });
    } else {
      await init({ module_or_path: WASM_URL });
    }
    return createRunner({ prelude, libraries });
  })();
  return loading;
}

/** Thrown when a script fails; the message names the line and, when known, the fix. */
export class CincelScriptError extends Error {
  name = "CincelScriptError";
}

/** Thrown when the engine itself crashed: a bug in Cincel. The module cannot be used again. */
export class CincelEngineError extends Error {
  name = "CincelEngineError";
}

/** A WebAssembly trap becomes a CincelEngineError carrying the Rust panic's message. */
function engineCrash(error) {
  if (!(error instanceof WebAssembly.RuntimeError)) return error;
  const cause = lastPanic() ?? error.message;
  return new CincelEngineError(`Cincel's engine crashed (${cause}); reload the page or restart the process, and please report it`);
}

export class Cincel {
  #engine;
  #run;

  constructor(engine, run) {
    this.#engine = engine;
    this.#run = run;
  }

  /** A new session. `units` is the length unit scripts use: "mm" (default), "cm", "m" or "in". */
  static async create({ units = "mm" } = {}) {
    const run = await load();
    return new Cincel(new Engine(units), run);
  }

  /** Runs a script (TypeScript or JavaScript) as one undoable step; returns its short report. */
  run(source) {
    try {
      return this.#run(this.#engine, source);
    } catch (error) {
      const crash = engineCrash(error);
      throw crash === error ? new CincelScriptError(error?.message ?? String(error)) : crash;
    }
  }

  undo() {
    return this.#call((engine) => engine.undo());
  }

  checkpoint(label) {
    return this.#call((engine) => engine.checkpoint(label));
  }

  history() {
    return this.#call((engine) => engine.history());
  }

  /** One part's size and volume, or the gap and overlap between two parts. */
  measure(first, second) {
    return this.#call((engine) => engine.measure(first, second));
  }

  /** Orthographic views tiled in one PNG, with each view's scale in the caption. */
  look({ views = [], size, highlight, labels = false } = {}) {
    return this.#call((engine) => {
      const picture = engine.look(views, size, highlight, labels);
      const result = { png: picture.png, caption: picture.caption };
      picture.free();
      return result;
    });
  }

  exportGlb() {
    return this.#call((engine) => engine.exportGlb());
  }

  exportStl() {
    return this.#call((engine) => engine.exportStl());
  }

  exportStep() {
    return this.#call((engine) => engine.exportStep());
  }

  #call(action) {
    try {
      return action(this.#engine);
    } catch (error) {
      throw engineCrash(error);
    }
  }

  /** Frees the session's WebAssembly memory; the object cannot be used afterwards. */
  free() {
    this.#engine.free();
  }
}

/** The script API as TypeScript declarations, for editors and agents. */
export async function apiDeclarations() {
  await load();
  return declarations();
}
