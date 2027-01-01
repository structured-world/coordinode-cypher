import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import { check, complete, format } from "@structured-world/coordinode-cypher";

// Use the public exports from a clean install to catch missing WASM or notices.
const query = "MATCH (n:Return) RETURN n.order AS label";
assert.deepEqual(check(format(query)).diagnostics, []);
const draft = "MATCH (n:Team) RETURN n.";
const schema = {
  labels: [{ name: "Team", properties: ["name"] }],
  relationships: [],
};
assert.deepEqual(
  complete(draft, draft.length, schema).options.map((option) => option.label),
  ["name"],
);
const notice = import.meta.resolve("@structured-world/coordinode-cypher/NOTICE");
assert.match(readFileSync(new URL(notice), "utf8"), /Apache License/);
