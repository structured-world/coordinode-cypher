export interface Entry {
  name: string;
  properties: string[];
  types?: Record<string, string>;
}
export interface Catalog {
  labels: Entry[];
  relationships: Entry[];
  procedures?: { name: string; signature: string; description: string }[];
}
export function check(text: string): {
  symbols: {
    variable: string;
    definitionPosition: number;
    types: string[];
    references: number[];
  }[];
  diagnostics: {
    from: number;
    to: number;
    message: string;
    severity: "warning" | "error";
    source: string;
  }[];
};
export function format(text: string): string;
export function complete(
  text: string,
  pos: number,
  schema: Catalog,
): {
  from: number;
  options: {
    label: string;
    apply?: string;
    type: string;
    detail?: string;
    info?: string;
  }[];
};
