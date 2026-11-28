// A made-up greeting service. It is the input of the golden file of the rule
// of JavaScript and TypeScript.
import { Clock } from "./clock";

/* A block comment on many lines.
function notADefinition() {}
*/

export const LIMIT = 3;
const pattern = /[`'"]\/*/g;
let { first, last } = load();

/** The form of a greeting. */
export interface Greeting {
  text: string;
}

export type Level =
  | "low"
  | "high";

enum Mode {
  Quiet,
}

const banner = `
function thisLineIsText() {}
  ${[1, 2].map((n) => `
class AlsoText {}
${n}`).join("")}
export class StillText {}
`;

@Service({
  name: "greeter",
})
export class Greeter {
  private readonly seen: Map<string, number> = new Map();
  static count = 0;
  label = "x";

  constructor(private clock: Clock) {}

  get size(): number {
    return this.seen.size;
  }

  /** Greets one person. */
  async greet<T extends Greeting>(
    name: string,
    form?: T,
  ): Promise<string> {
    if (name) {
      return `
  hello() {
${name}`;
    }
    return form?.text ?? "";
  }

  @Log()
  reset(): void {
    this.seen.clear();
  }
}

export default function greet(name: string) {
  return new Greeter(clock).greet(name);
}

export async function load() {}
