/** Length unit of a session's scripts. */
export type Units = "mm" | "cm" | "m" | "in";
export type ViewName = "front" | "back" | "left" | "right" | "top" | "bottom" | "iso";

export interface LookOptions {
  /** Default: front, right, top, iso. */
  views?: ViewName[];
  /** Pixels per view tile, 128–1024. Default 384. */
  size?: number;
  /** Draw this part normally and fade the rest. */
  highlight?: string;
  /** Write each part's name on the image. */
  labels?: boolean;
}

export interface Picture {
  png: Uint8Array;
  /** Image size and each view's scale, such as "768x768 px | FRONT -Y 0.130mm/px, ...". */
  caption: string;
}

/** Thrown when a script fails; the message names the line and, when known, the fix. */
export class CincelScriptError extends Error {}

/** Thrown when the engine itself crashed: a bug in Cincel. The module cannot be used again. */
export class CincelEngineError extends Error {}

/** One modeling session. */
export class Cincel {
  private constructor();
  static create(options?: { units?: Units }): Promise<Cincel>;
  /** Runs a script (TypeScript or JavaScript) as one undoable step; returns its short report. */
  run(source: string): string;
  undo(): string;
  checkpoint(label: string): string;
  history(): string;
  /** One part's size and volume, or the gap and overlap between two parts. */
  measure(first: string, second?: string): string;
  /** Orthographic views tiled in one PNG, with each view's scale in the caption. */
  look(options?: LookOptions): Picture;
  /** Binary glTF: Y up, meters, one node per part. */
  exportGlb(): Uint8Array;
  /** Binary STL of all parts, in the session's units, Z up. */
  exportStl(): Uint8Array;
  /** STEP with exact surfaces, for CAD programs. */
  exportStep(): string;
  /** Frees the session's WebAssembly memory. */
  free(): void;
}

/** The script API as TypeScript declarations, for editors and agents. */
export function apiDeclarations(): Promise<string>;
