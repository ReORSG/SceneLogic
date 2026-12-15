import assert from "node:assert/strict";
import {spawnSync} from "node:child_process";
import {createRequire} from "node:module";
import {test} from "node:test";
import {fileURLToPath} from "node:url";

const require = createRequire(import.meta.url);
const client = require("../../Client/target/contract-wasm/reorsg_client.js");
const tools = fileURLToPath(new URL(
  "../../Tools/target/debug/scene-tools-bridge" + (process.platform === "win32" ? ".exe" : ""),
  import.meta.url,
));

function runTools(operation, input) {
  const result = spawnSync(tools, [operation], {
    input: JSON.stringify(input),
    encoding: "utf8",
  });
  if (result.error) throw result.error;
  return result;
}

test("Client and Tools agree on atlas restoration and packed bounds", () => {
  for (const rotated of [false, true]) {
    const frame = {x: 3, y: 7, sw: 4, sh: 8, width: 12, height: 14, ox: 2, oy: 1, rotated};
    const input = {
      texture: [32, 32], original: [12, 14], packed_origin: [3, 7],
      packed_size: [4, 8], rotation: rotated ? "cw" : "none", trim: [2, 1],
    };
    const result = runTools("atlas-restore", input);
    assert.equal(result.status, 0, result.stderr);
    const [size, [left, top, right, bottom], origin] = JSON.parse(result.stdout);
    const clientPlan = JSON.parse(client.animation("restoreAtlasFrame", JSON.stringify([frame, 32, 32])));
    assert.equal(clientPlan.ok, true);
    assert.deepEqual(clientPlan.value, {
      size, source: [left, top, right - left, bottom - top], origin, rotated,
    });
    assert.deepEqual([size, origin], [[12, 14], [2, 1]]);

    const rejected = runTools("atlas-restore", {...input, packed_origin: [30, 7]});
    assert.equal(rejected.status, 1);
    assert.match(rejected.stderr, /Invalid packed atlas bounds/);
    const invalidFrame = {...frame, x: 30};
    assert.equal(JSON.parse(client.animation("restoreAtlasFrame", JSON.stringify([invalidFrame, 32, 32]))).ok, false);
  }
});

test("Client and Tools agree on animation dependency lookup", () => {
  const root = "./assets/materials/unit";
  const base = `${root}/animation/model.ExportJson`;
  const paths = [
    `${root}/animation/Page.PNG`, `${root}/animation/sub/page.png`,
    `${root}/animation/one/shared.png`, `${root}/animation/two/shared.png`,
    `${root}/textures/peer.png`, "./assets/elsewhere/missing.png",
  ];
  const references = ["page.png", "sub/page.png", "peer.png", "shared.png", "missing.png"];
  const result = runTools("resolve-animation-dependencies", {base, paths, references});
  assert.equal(result.status, 0, result.stderr);
  const outcomes = JSON.parse(result.stdout);
  assert.deepEqual(outcomes, [
    {path: "materials/unit/animation/Page.PNG"},
    {path: "materials/unit/animation/sub/page.png"},
    {path: "materials/unit/textures/peer.png"},
    {error: "AmbiguousDependency"},
    {path: null},
  ]);

  const resolver = new client.AnimationDependencyCore(base, paths);
  try {
    assert.deepEqual(JSON.parse(resolver.resolve_batch(references)), outcomes.map(
      outcome => outcome.error
        ? {ok: false, error: "Ambiguous animation dependency"}
        : {ok: true, value: outcome.path === null ? null : `./assets/${outcome.path}`},
    ));
  } finally {
    resolver.free();
  }
});
