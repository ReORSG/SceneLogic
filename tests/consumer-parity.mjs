import assert from "node:assert/strict";
import {spawnSync} from "node:child_process";
import {createHash} from "node:crypto";
import {mkdir, mkdtemp, readFile, rm, writeFile} from "node:fs/promises";
import {createRequire} from "node:module";
import {tmpdir} from "node:os";
import {join} from "node:path";
import {test} from "node:test";
import {fileURLToPath} from "node:url";

const require = createRequire(import.meta.url);
const client = require(process.env.SCENE_CLIENT_WASM_JS ?? "../../Client/target/contract-wasm/reorsg_client.js");
const tools = process.env.SCENE_TOOLS_BRIDGE ?? fileURLToPath(new URL(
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

test("Tools renames validated Scene assets through the shared document", () => {
  const request = {
    source: "ui.image.before", name: "after",
    document: {version:2, scene:"rename_scene", assets:{bgm:{}, se:{}, background:{}, animation:{},
      ui:{image:{before:{px:1.5}}, button:{}, window:{}, "toggle button":{owner:{events:[
        {type:"show_existing", target:"ui.image.before"},
      ]}}}}, asset_order:["ui.image.before", "ui.toggle button.owner"],
      critical:["ui.image.before"], prefetch:[], scroll_groups:{}},
  };
  const result = runTools("rename-scene-asset", request);
  assert.equal(result.status, 0, result.stderr);
  const renamed = JSON.parse(result.stdout);
  assert.deepEqual(renamed.assets.ui.image, {after:{px:1.5}});
  assert.equal(renamed.asset_order[0], "ui.image.after");
  assert.deepEqual(renamed.critical, ["ui.image.after"]);
  assert.deepEqual(renamed.scroll_groups, {});
  assert.equal(renamed.assets.ui["toggle button"].owner.events[0].target, "ui.image.after");
  request.document.asset_order.push("ui.image.before");
  assert.equal(JSON.parse(runTools("rename-scene-asset", request).stdout), null);
});

test("Tools deletes validated Scene assets and repairs the exclusive toggle choice", () => {
  const selected = "ui.toggle button.selected";
  const document = {version:2, scene:"delete_scene", assets:{bgm:{}, se:{}, background:{}, animation:{},
    ui:{image:{keep:{}}, button:{}, window:{}, "toggle button":{
      selected:{group:"tabs",default:"on",events:[{type:"show",asset:{group:"image",name:"child",
        layer:1,critical:false,prefetch:false,data:{}}}]},
      first:{group:"tabs",default:"off",events:[{type:"hide",target:selected}]},
      preferred:{group:"tabs",default:"off"},
    }}}, asset_order:[selected,"ui.image.keep","ui.toggle button.preferred","ui.toggle button.first"],
    critical:[selected], prefetch:[],scroll_groups:{group:{members:[selected,"ui.image.child","ui.image.keep"]}}};
  const result = runTools("delete-scene-assets", {document,selected:[selected],initial_choices:{tabs:"preferred"}});
  assert.equal(result.status, 0, result.stderr);
  const next = JSON.parse(result.stdout);
  assert.deepEqual(next.asset_order,document.asset_order.slice(1));
  assert.deepEqual(next.critical,[]);
  assert.deepEqual(next.scroll_groups.group.members,["ui.image.keep"]);
  assert.deepEqual(next.assets.ui["toggle button"],{
    first:{group:"tabs",default:"off",events:[]},preferred:{group:"tabs",default:"on"},
  });
});

test("Tools inserts root assets through shared layout validation", () => {
  const document = {version:2, scene:"draft", assets:{bgm:{}, se:{}, background:{}, animation:{},
    ui:{image:{}, button:{}, window:{}, "toggle button":{owner:{events:[
      {type:"show", asset:{group:"image", name:"child", layer:0, critical:false, prefetch:false, data:{}}},
    ]}}}}, asset_order:["ui.toggle button.owner"], critical:[], prefetch:[]};
  const record = {file:"./assets/panel.png", px:10, py:20};
  const request = {document, reference:"ui.image.panel", record};
  const inserted = runTools("insert-root", request);
  assert.equal(inserted.status, 0, inserted.stderr);
  assert.deepEqual(JSON.parse(inserted.stdout), {
    record, asset_order:["ui.toggle button.owner", "ui.image.panel"],
  });
  const collision = runTools("insert-root", {...request, reference:"ui.image.child"});
  assert.equal(collision.status, 1);
  assert.match(collision.stderr, /NameCollision/);
  document.assets.ui.image.panel = record;
  document.asset_order.push("ui.image.panel");
  document.critical.push("ui.toggle button.owner");
  document.prefetch.push("ui.image.panel");
  const loading = {document, reference:"ui.image.panel", flag:"critical", enabled:true};
  const changed = runTools("edit-root-loading", loading);
  assert.equal(changed.status, 0, changed.stderr);
  assert.deepEqual(JSON.parse(changed.stdout), {
    critical:["ui.toggle button.owner", "ui.image.panel"], prefetch:["ui.image.panel"],
  });
  const cleared = runTools("edit-root-loading", {...loading, flag:"prefetch", enabled:false});
  assert.equal(cleared.status, 0, cleared.stderr);
  assert.deepEqual(JSON.parse(cleared.stdout), {critical:["ui.toggle button.owner"],prefetch:[]});
  for(const reference of ["ui.image.child", "ui.image.missing"]){
    assert.notEqual(runTools("edit-root-loading", {...loading,reference}).status, 0);
    assert.notEqual(runTools("edit-root-loading", {...loading,reference,enabled:false}).status, 0);
  }
});

test("Tools creates an exclusive toggle row as one validated insertion", () => {
  const document = {version:2, scene:"draft", assets:{bgm:{}, se:{}, background:{}, animation:{},
    ui:{image:{}, button:{}, window:{}, "toggle button":{owner:{default:"off",events:[
      {type:"show", asset:{group:"toggle button", name:"taken_2", layer:0, critical:false, prefetch:false,
        data:{default:"off"}}},
    ]}}}}, asset_order:["ui.toggle button.owner"], critical:[], prefetch:[]};
  const source = {file:"./assets/switch.png", uv:{u0:0,v0:0,u1:1,v1:1}};
  const request = {document, group:"tabs", prefix:"switch", count:3, initial:2, position:[639.5,-0.5], source};
  const result = runTools("insert-exclusive-toggles", request);
  assert.equal(result.status, 0, result.stderr);
  const plan = JSON.parse(result.stdout);
  assert.equal(plan.initial, "switch_2");
  assert.deepEqual(plan.asset_order, [...document.asset_order, ...[1,2,3].map(n=>`ui.toggle button.switch_${n}`)]);
  assert.deepEqual(plan.records.map(([name,record])=>[name,record.px,record.py,record.group,record.default]), [
    ["switch_1",496,0,"tabs","off"], ["switch_2",640,0,"tabs","on"], ["switch_3",640,0,"tabs","off"],
  ]);
  assert.deepEqual(plan.records[0][1].state, {off:source,on:source});
  assert.match(runTools("insert-exclusive-toggles", {...request, prefix:"taken"}).stderr, /NameCollision/);
  assert.notEqual(runTools("insert-exclusive-toggles", {...request, initial:4}).status, 0);
});

test("Tools plans a unique embedded image at the next absolute layer", () => {
  const references = ["ui.image.popup_3", "ui.toggle button.owner", "ui.image.popup_5", "ui.button.start"];
  const request = {references, previous:[...references,"ui.image.popup_4"], event_count:2,
    source:{file:"./assets/panel.png"}};
  const result = runTools("plan-show-image", request);
  assert.equal(result.status, 0, result.stderr);
  assert.deepEqual(JSON.parse(result.stdout), {type:"show",asset:{group:"image",name:"popup_6",layer:4,
    data:{file:"./assets/panel.png",px:0,py:0,sx:1,sy:1,rotate:0},critical:false,prefetch:false}});
  assert.notEqual(runTools("plan-show-image", {...request,source:{file:"./assets/panel.hca"}}).status, 0);
  const draft = [references[3],references[1],"ui.image.popup_6",references[2],references[0]];
  const layers = runTools("plan-event-layers", [request.previous,draft]);
  assert.equal(layers.status, 0, layers.stderr);
  assert.deepEqual(JSON.parse(layers.stdout), {removed:["ui.image.popup_4"],added:true,ordered:[...references,"ui.image.popup_6"]});
  assert.notEqual(runTools("plan-event-layers", [references,[...draft,draft[0]]]).status, 0);
});

test("Tools uses shared rules when adding reference and scroll events", () => {
  const roots = ["ui.toggle button.owner", "ui.button.start", "ui.image.panel"];
  const groups = {inside:{members:[roots[0],roots[1]]},outside:{members:[roots[2]]}};
  const request = {roots,owner:roots[0],groups,events:[],type:"show_existing",target:roots[2]};
  const accepted = runTools("plan-reference-event", request);
  assert.equal(accepted.status, 0, accepted.stderr);
  assert.deepEqual(JSON.parse(accepted.stdout), {type:"show_existing",target:roots[2]});
  for(const change of [{target:roots[0]}, {target:"ui.image.embedded"}, {target:"background.main"},
    {events:[{type:"show_existing",target:roots[2]}]}, {type:"show_scroll_group",target:"inside"},
    {type:"hide_scroll_group",target:"outside"}, {owner:roots[1]}]){
    assert.notEqual(runTools("plan-reference-event", {...request,...change}).status, 0);
  }
  const button = {...request,owner:roots[1],type:"hide_scroll_group",target:"inside"};
  const hidden = runTools("plan-reference-event", button);
  assert.equal(hidden.status, 0, hidden.stderr);
  assert.deepEqual(JSON.parse(hidden.stdout), {type:"hide_scroll_group",group:"inside"});
  for(const change of [{type:"show_scroll_group"},{type:"toggle_scroll_group"},{target:"missing"},
    {events:[{type:"hide_scroll_group",group:"inside"}]},
    {groups:{...groups,duplicate:{members:[roots[1]]}}}]){
    assert.notEqual(runTools("plan-reference-event", {...button,...change}).status, 0);
  }
});

test("Tools updates background button sounds during typed Scene audio edits", () => {
  const document = {
    version: 2, scene: "home",
    assets: {
      bgm: {}, se: {tap: {file: "./assets/tap.wav"}},
      background: {main: {button: {se: "tap"}}}, animation: {},
      ui: {image: {}, button: {start: {se: "tap"}}, window: {}, "toggle button": {}},
    },
    asset_order: ["ui.button.start"], critical: [], prefetch: ["se.tap"],
  };
  const renamed = runTools("rename-scene-asset", {document, source:"se.tap", name:"confirm"});
  assert.equal(renamed.status, 0, renamed.stderr);
  const next = JSON.parse(renamed.stdout);
  assert.equal(next.assets.background.main.button.se, "confirm");
  assert.equal(next.assets.ui.button.start.se, "confirm");
  assert.deepEqual(next.prefetch, ["se.confirm"]);
  const deleted = runTools("delete-scene-assets", {
    document: next, selected: ["se.confirm"], initial_choices: {},
  });
  assert.equal(deleted.status, 0, deleted.stderr);
  const after = JSON.parse(deleted.stdout);
  assert.deepEqual(after.assets.background.main.button, {});
  assert.deepEqual(after.assets.ui.button.start, {});
  assert.deepEqual(after.prefetch, []);
});

test("Tools registers and updates audio with shared loading and reference decisions", () => {
  const document = {version:2, scene:"draft", assets:{bgm:{}, se:{}, background:{}, animation:{},
    ui:{image:{}, button:{start:{se:"tap"}}, window:{}, "toggle button":{}}},
    asset_order:["ui.button.start"], critical:[], prefetch:[]};
  const request = {document, kind:"se", previous:null, name:"tap", file:"./assets/tap.wav", critical:true, prefetch:false};
  const added = runTools("edit-audio-registration", request);
  assert.equal(added.status, 0, added.stderr);
  const registered = JSON.parse(added.stdout);
  assert.deepEqual(registered.assets.se, {tap:{file:"./assets/tap.wav"}});
  assert.deepEqual(registered.asset_order, document.asset_order);
  assert.deepEqual(registered.critical, ["se.tap"]);
  registered.assets.se.tap.note = "preserved when only the name changes";
  const change = {...request,document:registered,previous:"tap",name:"confirm",file:null,critical:false,prefetch:true};
  const renamed = runTools("edit-audio-registration", change);
  assert.equal(renamed.status, 0, renamed.stderr);
  const next = JSON.parse(renamed.stdout);
  assert.deepEqual(next.assets.se, {confirm:registered.assets.se.tap});
  assert.equal(next.assets.ui.button.start.se, "confirm");
  assert.deepEqual(next.critical, []);
  assert.deepEqual(next.prefetch, ["se.confirm"]);
  const replaced = runTools("edit-audio-registration", {...change,document:next,previous:"confirm",file:"./assets/confirm.hca"});
  assert.equal(replaced.status, 0, replaced.stderr);
  assert.deepEqual(JSON.parse(replaced.stdout).assets.se.confirm, {file:"./assets/confirm.hca"});
  assert.notEqual(runTools("edit-audio-registration", {...request,document:registered}).status, 0);
  assert.notEqual(runTools("edit-audio-registration", {...request,file:"./assets/not_audio.png"}).status, 0);
});

test("Tools rewrites a validated scroll group and its button commands together", () => {
  const settings = {px:0,py:0,width:320,height:240,scroll_x:false,scroll_y:true,members:["ui.image.cell"]};
  const document = {version:2, scene:"scroll_scene", assets:{bgm:{}, se:{}, background:{}, animation:{},
    ui:{image:{cell:{}}, button:{action:{events:[{type:"show_scroll_group",group:"before"}]}},
      window:{}, "toggle button":{}}}, asset_order:["ui.image.cell","ui.button.action"],
    critical:[], prefetch:[], scroll_groups:{before:settings}};
  const edit = (doc, previous, replacement, nextSettings) => {
    const result = runTools("edit-scroll-group", {document:doc,previous,replacement,settings:nextSettings});
    assert.equal(result.status,0,result.stderr);
    return JSON.parse(result.stdout);
  };
  const renamed=edit(document,"before","after",{...settings,width:350});
  assert.deepEqual(renamed.scroll_groups,{after:{...settings,width:350}});
  assert.deepEqual(renamed.assets.ui.button.action.events,[{type:"show_scroll_group",group:"after"}]);
  const duplicate = runTools("edit-scroll-group", {
    document:renamed,previous:null,replacement:"overlap",settings,
  });
  assert.equal(duplicate.status, 1);
  assert.match(duplicate.stderr, /Duplicate.*ui\.image\.cell/);
  const removed=edit(renamed,"after",null,null);
  assert.deepEqual(removed.scroll_groups,{});
  assert.deepEqual(removed.assets.ui.button.action.events,[]);
  const created=edit(removed,null,"created",settings);
  assert.deepEqual(created.scroll_groups,{created:settings});
  const moved=edit(created,"created","created",{...settings,px:80,py:-60});
  assert.deepEqual(moved.scroll_groups,{created:{...settings,px:80,py:-60}});
  assert.deepEqual(moved.assets,created.assets);
  const updated=edit(moved,"created","created",{...moved.scroll_groups.created,height:400});
  assert.deepEqual(updated.scroll_groups,{created:{...settings,px:80,py:-60,height:400}});
  assert.deepEqual(updated.assets.ui.button.action.events,[]);
});

test("Tools rasterizes Widget keyframes with shared interpolation", () => {
  const key = (frameid, positionx, linear = true, visible) => ({
    frameid, positionx, tweenType:linear ? 0 : 1,
    ...(visible !== undefined && {visible}),
  });
  const result = runTools("animation-widget-matrices", {
    layout: [20, 20],
    geometry: [{size: [10, 10], anchor: [0.5, 0.5], children: []}],
    frames: [0, 2, 4, 6, 8, 10, 12, 14],
    tracks: [{
      options: {},
      keyframes: [key(2, 10), key(2, 20), key(6, 40, false),
        key(10, 80, true, "FaLsE"), key(14, null, true, "0.0")],
    }],
  });
  assert.equal(result.status, 0, result.stderr);
  const translated = JSON.parse(result.stdout).map(draws => draws.map(([, matrix]) => matrix[4]));
  assert.deepEqual(translated, [[0], [10], [20], [30], [30], [], [], [-10]]);
});

test("Tools rasterizes Armature bone tracks with shared easing, tint and inheritance", () => {
  const components = x => [x, 0, 1, 1, 0, 0];
  const key = (frame, x, tween, color, display, z, blend) => ({
    frame, transform: components(x), tween, color, display, z, blend,
  });
  const white = [255, 255, 255, 255];
  const request = {
    parents: [null, 0],
    frames: [0, 2, 4, 6],
    tracks: [
      {rest: components(10), display: 0, skins: [null, [4, 5, -2, 3, 0, 0]], keys: [
        key(0, 0, 4, [0, 0, 12, 255], 1, 3, [770, 1]),
        key(4, 16, null, [2, 6, 12, 255], -1, -2, null),
        key(6, 24, null, white, 0, 4, [770, 771]),
      ]},
      {rest: components(2), display: 0, keys: [
        key(-2, 0, 0, white, 0, 0, [770, 771]),
        key(6, 4, null, white, 0, 0, [770, 771]),
      ]},
    ],
  };
  const result = runTools("animation-bone-draws", request);
  assert.equal(result.status, 0, result.stderr);
  const draws = JSON.parse(result.stdout);
  assert.deepEqual(draws.map(pose => pose.map(([matrix]) => matrix[4])),
    [[10, 13], [14, 18], [26, 31], [34, 40]]);
  assert.deepEqual(draws.map(([[, tint]]) => tint),
    [[0, 0, 12, 255], [0, 2, 12, 255], [2, 6, 12, 255], white]);
  assert.deepEqual(draws.map(([parent, child]) => child[1]), draws.map(([parent]) => parent[1]));
  assert.deepEqual(draws.map(([[, , display, z]]) => [display, z]),
    [[1, 3], [1, 3], [null, -2], [0, 4]]);
  assert.deepEqual(draws.map(([[, , , , blend]]) => blend),
    [[770, 1], [770, 1], null, [770, 771]]);
  assert.deepEqual(draws.map(([[, , , , , sprite]]) => sprite?.map(value => value + 0) ?? null),
    [[-2, 0, 0, 3, 14, 5], [-2, 0, 0, 3, 18, 5], null, null]);
  const negativeZero = spawnSync(tools, ["animation-bone-draws"], {
    input: JSON.stringify({...request, frames:[0]}).replace('"frames":[0]', '"frames":[-0.0]'),
    encoding:"utf8",
  });
  assert.equal(negativeZero.status, 0, negativeZero.stderr);
  assert.deepEqual(JSON.parse(negativeZero.stdout), draws.slice(0,1));
  const reordered = runTools("animation-bone-draws", {...request, parents:[1,null], tracks:[...request.tracks].reverse()});
  assert.equal(reordered.status, 0, reordered.stderr);
  assert.deepEqual(JSON.parse(reordered.stdout), draws.map(pose => [...pose].reverse()));
  assert.notEqual(runTools("animation-bone-draws", {...request, parents:[1,0]}).status, 0);
  for (const [blend, expected] of [[[776,0],[776,0]],[[770,776],null],[[770.5,1],null]]) {
    const changed = structuredClone(request);
    changed.frames = [0];
    changed.tracks[0].keys[0].blend = blend;
    const result = runTools("animation-bone-draws", changed);
    assert.equal(result.status, 0, result.stderr);
    assert.deepEqual(JSON.parse(result.stdout)[0][0][4], expected);
  }
});

test("Tools samples fractional Armature frames without advancing discrete keys", () => {
  const transform = x => [x, 0, 1, 1, 0, 0];
  const key = (frame, x, display) => ({
    frame, transform: transform(x), tween: 0, display, z: 0,
    color: [255, 255, 255, 255],
  });
  const result = runTools("animation-bone-draws", {
    parents: [null],
    frames: [0.25, 1.25, 1.5, 1.75],
    tracks: [{rest: transform(10), display: 0, keys: [
      key(0.5, 0, 0), key(1.5, 8, 1), key(1.5, 12, -1),
    ]}],
  });
  assert.equal(result.status, 0, result.stderr);
  assert.deepEqual(JSON.parse(result.stdout).map(([[matrix, , display]]) => [matrix[4], display]),
    [[10, 0], [16, 0], [22, null], [22, null]]);
});

test("Tools preflight includes particle displays outside the ExportJson config list", () => {
  const result = runTools("read-exportjson-references", {
    config_file_path:["defined.plist"], armature_data:[{bone_data:[{display_data:[
      {displayType:2, plist:"defined.plist"}, {displayType:2, name:"additional.plist"},
      {displayType:0, name:"sprite.png"},
    ]}]}],
  });
  assert.equal(result.status, 0, result.stderr);
  assert.deepEqual(JSON.parse(result.stdout), ["defined.plist", "additional.plist"]);
});

test("Client WASM and the Tools native bridge agree on Gravity and Radius particle draws", () => {
  const rest = [10, 20, 1, 1, 0, 0];
  const keys = [[0, -1], [30, 0], [100, 1], [110, 99], [120, 0]];
  const settings = {emitterType:0, maxParticles:2, particleLifespan:2, duration:0.8,
    speed:4, gravityy:-8, startParticleSize:10, finishParticleSize:6,
    finishColorRed:0, blendFuncDestination:1};
  const request = {parents:[null], frames:[29, 90, 100, 110, 120, 165], tracks:[{
    rest, display:-1, skins:[null, null], keys:keys.map(([frame, display]) => ({
      frame, display, transform:[0, 0, 1, 1, 0, 0], z:2, tween:null,
      color:[128,255,0,128], blend:[770,771],
    })),
    particles:{displays:[{settings, texture:[20,10]},
      {settings:{...settings, emitterType:2}, texture:[20,10]}], keys, default:-1},
  }]};
  const result = runTools("animation-bone-draws", request);
  assert.equal(result.status, 0, result.stderr);
  const native = JSON.parse(result.stdout).map(([draw]) => draw[6]);
  assert.deepEqual(native.map(draws => draws.length), [0,1,0,0,0,1]);
  assert.deepEqual(native[1], [[[0.45,0,0,0.45,12,19], [96,255,0,128], [770,1]]]);

  const plist = (settings, path) => {
    const children = Object.entries({...settings, textureFileName:"particle.png"})
      .map(([key, value]) => {
        const tag = typeof value === "number" ? "real" : "string";
        return `<key>${key}</key><${tag}>${value}</${tag}>`;
      }).join("");
    return client.prepare_plist_particle_asset(
      new TextEncoder().encode(`<plist><dict>${children}</dict></plist>`), path, false);
  };
  const gravity = plist(settings, "./assets/fx/gravity.plist");
  const radius = plist({...settings, emitterType:1, maxRadius:20, minRadius:4,
    rotatePerSecond:180}, "./assets/fx/radius.plist");
  const unknown = plist({...settings, emitterType:2}, "./assets/fx/unknown.plist");
  const radiusEmitter = radius.take_emitter();
  const emitter = gravity.take_emitter();
  try {
    assert.equal(gravity.external_path(), "./assets/fx/particle.png");
    const nativePath = runTools("particle-texture-path", {
      plist:"./assets/fx/gravity.plist", name:"particle.png",
    });
    assert.equal(nativePath.status, 0, nativePath.stderr);
    assert.equal("./assets/" + JSON.parse(nativePath.stdout), gravity.external_path());
    const unsupported = runTools("particle-texture-path", {
      plist:"./assets/fx/gravity.plist", name:"particle.webp",
    });
    assert.match(unsupported.stderr, /Unsupported Scene particle texture format/);
    assert.equal(runTools("particle-texture-path", {name:"particle.webp"}).status, 0);
    assert.ok(radiusEmitter);
    assert.equal(unknown.take_emitter(), undefined);
    const radiusDraws = JSON.parse(radiusEmitter.sample(
      JSON.stringify([[90,30],[1,0,0,1,10,20],[1,1,1,1]]),20,10));
    assert.equal(radiusDraws.length, 1);
    assert.ok(Math.abs(radiusDraws[0][0][4] - 10) < 1e-10);
    assert.ok(Math.abs(radiusDraws[0][0][5] - 4) < 1e-10);
    const radiusRequest = structuredClone(request);
    radiusRequest.tracks[0].particles.displays[0].settings = {
      ...settings, emitterType:1, maxRadius:20, minRadius:4, rotatePerSecond:180,
    };
    const radiusNative = runTools("animation-bone-draws", radiusRequest);
    assert.equal(radiusNative.status, 0, radiusNative.stderr);
    const radiusNativeDraws = JSON.parse(radiusNative.stdout)[1][0][6];
    const tintedRadius = JSON.parse(radiusEmitter.sample(
      JSON.stringify([[90,30],[1,0,0,1,10,20],[128/255,1,0,128/255]]),20,10));
    assert.deepEqual(tintedRadius, radiusNativeDraws.map(([matrix,color,blend]) =>
      [matrix,color.map(channel => channel/255),blend]));
    const wire = JSON.parse(client.parse_export_json(new TextEncoder().encode(JSON.stringify({
      armature_data:[{name:"effect",bone_data:[{name:"bone",x:10,y:20,dI:-1,
        display_data:[{displayType:2,name:"gravity.plist"},{displayType:2,name:"radius.plist"}]}]}],
      animation_data:[{name:"effect",mov_data:[{name:"flash",dr:240,mov_bone_data:[{name:"bone",
        frame_data:keys.map(([fi,dI]) => ({fi,dI,tweenFrame:false,color:{r:128,g:255,b:0,a:128}}))}]}]}],
    }))));
    assert.equal(wire.ok, true, wire.error);
    const [armature] = wire.value.armatures;
    const [movement] = armature.movements;
    const wasmDraws = request.frames.map(frame => {
      const pose = JSON.parse(client.animation("pose", JSON.stringify([
        {ordered:armature.bones,order:["bone"]},
        {...movement,timelines:Object.fromEntries(movement.timelines)}, frame/60,
      ])));
      assert.equal(pose.ok, true, pose.error);
      const [draw] = pose.value.draw;
      if (draw?.displayIndex !== 0) return [];
      return JSON.parse(emitter.sample(JSON.stringify([draw.particle,draw.matrix,draw.tint]),20,10));
    });
    assert.deepEqual(wasmDraws, native.map(draws => draws.map(([matrix,color,blend]) =>
      [matrix,color.map(channel => channel/255),blend])));
  } finally {
    emitter.free();
    radiusEmitter?.free();
    unknown.free();
    radius.free();
    gravity.free();
  }
});

test("Tools extracts validated text labels from a shared Scene layout", () => {
  const label = {text: "日本語\nlabel", offset_x: 12, offset_y: -3,
    font: "./assets/fonts/ui.ttc", font_size: 24, color: "#33669980"};
  const document = {
    version: 2, scene: "title",
    assets: {bgm: {}, se: {}, background: {}, animation: {},
      ui: {image: {panel: {texts: [label]}}, button: {}, "toggle button": {}, window: {}}},
    asset_order: ["ui.image.panel"], critical: [], prefetch: [],
  };
  const valid = runTools("scene-text-labels", document);
  assert.equal(valid.status, 0, valid.stderr);
  const labels = JSON.parse(valid.stdout).map(([reference, text, {raster_key: rasterKey, ...style}]) => {
    if (rasterKey !== undefined) {
      assert.deepEqual(rasterKey, [label.text, label.font, label.font_size, [51, 102, 153, 128]]);
    }
    return [reference, text, style];
  });
  assert.deepEqual(labels, [[
    "ui.image.panel.texts[0]",
    {text: label.text, font: label.font, font_size: label.font_size},
    {code: 0, spacing: 4, rgba: [51, 102, 153, 128], font_path: "assets/fonts/ui.ttc", font_face: 0,
      font_max_bytes: 32 * 1024 * 1024},
  ]]);
  const preview = runTools("preview-scene-document", document);
  assert.equal(preview.status, 0, preview.stderr);
  const parsedPreview = JSON.parse(preview.stdout);
  assert.deepEqual(parsedPreview.data.assets.ui.image.panel.texts, [label]);
  assert.deepEqual(parsedPreview.layers, document.asset_order);
  document.assets.background.main = {texts: []};
  const invalid = runTools("scene-text-labels", document);
  assert.equal(invalid.status, 0, invalid.stderr);
  assert.match(JSON.parse(invalid.stdout).error, /InvalidOwner.*background\.main/);
  const invalidPreview = runTools("preview-scene-document", document);
  assert.equal(invalidPreview.status, 1);
  assert.match(invalidPreview.stderr, /Invalid Scene attached text:.*background\.main/);
  document.asset_order = [];
  const draft = runTools("scene-text-labels", document);
  assert.equal(draft.status, 0, draft.stderr);
  assert.equal(JSON.parse(draft.stdout), null);
});

test("Tools classifies structure and material changes with the shared asset revision", () => {
  const before = {source: "01".repeat(32), materials: {"atlas.png": "02".repeat(32)}};
  for (const [after, expected] of [
    [before, "unchanged"],
    [{...before, materials: {"atlas.png": "03".repeat(32)}}, "materials"],
    [{...before, materials: {}}, "materials"],
    [{...before, source: "04".repeat(32)}, "structure"],
  ]) {
    const result = runTools("compare-animation-revisions", [before, after]);
    assert.equal(result.status, 0, result.stderr);
    assert.equal(JSON.parse(result.stdout), expected);
  }
});

test("Tools frames structured pose settings with canonical JSON bytes", () => {
  const request = {version:13, source:"01".repeat(32), dependencies:{"atlas.png":"02".repeat(32)},
    parameters:["motion\n\"例", 1, 2]};
  const field = value => {
    const bytes = Buffer.from(value);
    const size = Buffer.alloc(8);
    size.writeBigUInt64BE(BigInt(bytes.length));
    return Buffer.concat([size, bytes]);
  };
  const expected = Buffer.concat([Buffer.from("scene-derived-v1"), field("pose"),
    Buffer.from([0,0,0,13]), Buffer.from(request.source,"hex"), Buffer.from([0,0,0,1]),
    field("atlas.png"), Buffer.from(request.dependencies["atlas.png"],"hex"),
    field(JSON.stringify(request.parameters))]).toString("hex");
  const result = runTools("pose-cache-preimage", request);
  assert.equal(result.status, 0, result.stderr);
  assert.equal(JSON.parse(result.stdout), expected);
  assert.notEqual(runTools("pose-cache-preimage", {...request, parameters:["motion", -1, 2]}).status, 0);
});

test("Tools save validation uses the shared viewport dimension limits", async () => {
  const sizes = [["maximum", [7680, 4320]], ["wide", [7681, 10]],
    ["tall", [10, 4320.5]], ["tiny", [0.99, 1]], ["minimum", [1, 1]]];
  const members = ["ui.image.root", "ui.image.embedded"];
  const scene = {version:2, scene:"home", assets:{bgm:{}, se:{}, background:{}, animation:{}, ui:{
    image:{root:{}}, button:{}, window:{}, "toggle button":{owner:{events:[
      {type:"show", asset:{group:"image", name:"embedded", layer:2, data:{}, critical:false, prefetch:false}},
    ]}},
  }}, asset_order:[members[0], "ui.toggle button.owner"], critical:[], prefetch:[]};
  const layout = runTools("scroll-visual-index", scene);
  assert.equal(layout.status, 0, layout.stderr);
  assert.deepEqual(Object.keys(JSON.parse(layout.stdout).records).sort(), [...members, "ui.toggle button.owner"].sort());
  assert.equal(JSON.parse(runTools("scroll-visual-index", {...scene, asset_order:[]}).stdout), null);
  scene.assets.ui["toggle button"].owner.events[0].asset.layer = 3;
  assert.deepEqual(JSON.parse(runTools("scroll-visual-index", scene).stdout), {invalid_layer:3});
  scene.assets.ui["toggle button"].owner.events[0].asset.layer = -1;
  assert.deepEqual(JSON.parse(runTools("scroll-visual-index", scene).stdout), {invalid_show:"ui.toggle button.owner"});
  const native = runTools("scroll-config-checks", [sizes, members, [["valid", members]]]);
  assert.equal(native.status, 0, native.stderr);
  const checks = JSON.parse(native.stdout);
  assert.deepEqual(checks.invalid_sizes, ["wide", "tall", "tiny"]);
  assert.deepEqual(checks.membership, {"ui.image.root": "valid", "ui.image.embedded": "valid"});
  for (const groups of [
    [["valid", members], ["duplicate", [members[1]]]],
    [["invalid", ["ui.image.unknown"]]],
  ]) {
    const invalid = runTools("scroll-config-checks", [[], members, groups]);
    assert.equal(invalid.status, 0, invalid.stderr);
    assert.equal(JSON.parse(invalid.stdout).membership, null);
  }
  const preview = await loadPreview();
  const rejected = sizes.filter(([, [width, height]]) => !preview.scroll_geometry(0, 0, width, height, 0));
  assert.deepEqual(rejected.map(([name]) => name), checks.invalid_sizes);
});

test("Tools validates the SceneID prefixes used by Client publication", () => {
  const names = ["home", "unit_hub", "title"];
  const entries = names.map(name => [name, [...createHash("sha256").update(name).digest()]]);
  const valid = runTools("validate-scene-ids", entries);
  assert.equal(valid.status, 0, valid.stderr);
  assert.deepEqual(JSON.parse(valid.stdout), entries.map(([, bytes]) => Buffer.from(bytes).readUIntBE(0, 6)));

  const [, titleDigest] = entries[2];
  const otherDigest = titleDigest.map((byte, index) => index >= 6 ? byte ^ 255 : byte);
  const collision = runTools("validate-scene-ids", [entries[2], ["other", otherDigest]]);
  assert.equal(collision.status, 1);
  assert.match(collision.stderr, /title, other: SceneID collision/);
  const zero = runTools("validate-scene-ids", [["zero", Array(32).fill(0)]]);
  assert.equal(zero.status, 1);
  assert.match(zero.stderr, /zero: SceneID is zero/);
  const duplicate = runTools("validate-scene-ids", [entries[0], ["home", titleDigest]]);
  assert.equal(duplicate.status, 1);
  assert.match(duplicate.stderr, /home: duplicate Scene name/);
});

test("Tools SceneID validation and Client accept the same Scene name length boundary", () => {
  for (const [length, accepted] of [[120, true], [121, false]]) {
    const name = "a".repeat(length);
    const digest = [...createHash("sha256").update(name).digest()];
    const document = {version: 2, scene: name, asset_order: [], critical: [], prefetch: [],
      assets: {bgm: {}, se: {}, background: {}, animation: {},
        ui: {image: {}, button: {}, "toggle button": {}, window: {}}}};
    const native = runTools("validate-scene-ids", [[name, digest]]);
    assert.equal(native.status, accepted ? 0 : 1, native.stderr);
    assert.equal(JSON.parse(client.validate_scene(JSON.stringify(document), name)).ok, accepted);
  }
});

test("Tools Quest button classification preserves exact authored names", () => {
  const embedded = "日本語.button";
  const names = ["dup", "Root", embedded, "root", "dup"];
  const result = runTools("classify-buttons", names);
  assert.equal(result.status, 0, result.stderr);
  assert.deepEqual(JSON.parse(result.stdout), [["Root", "root", embedded], ["dup"]]);
  const invalid = runTools("classify-buttons", [" "]);
  assert.equal(invalid.status, 1);
  assert.match(invalid.stderr, /EmptyKey/);
  const wire = {version: 2, scene: "quest_select", assets: {ui: {
    button: {[embedded]: {}, dup: {}}, "toggle button": {menu: {events: [
      {type: "show_existing", target: "ui.button." + embedded},
      {type: "show", asset: {group: "button", name: "dup", data: {}}},
      {type: "show", asset: {group: "toggle button", name: "nested", data: {events: [
        {type: "show", asset: {group: "button", name: "Root", data: {}}},
      ]}}},
    ]}},
  }}};
  const wireNames = runTools("quest-scene-buttons", wire);
  assert.equal(wireNames.status, 0, wireNames.stderr);
  assert.deepEqual(JSON.parse(wireNames.stdout), [["Root", embedded], ["dup"]]);
  const runtime = new client.SceneRuntimeCore();
  try {
    const scene = {...wire, asset_order:[], critical:[], prefetch:[], assets:{
      bgm:{}, se:{}, background:{}, animation:{}, ui:{image:{}, window:{}, ...wire.assets.ui},
    }};
    const check = routes => JSON.parse(runtime.call("questRouteIssue", JSON.stringify([scene, routes])));
    assert.deepEqual(check({Root:17, [embedded]:17}), {ok:true, value:null});
    assert.deepEqual(check({Root:0}), {ok:true, value:null});
    assert.deepEqual(check({Root:2 ** 32}), {ok:false, error:"Invalid Quest route binding"});
    assert.deepEqual(check({root:17}), {ok:true, value:{name:"root", reason:"missing"}});
    assert.deepEqual(check({dup:17}), {ok:true, value:{name:"dup", reason:"ambiguous"}});
    scene.version = 1;
    assert.deepEqual(check({Root:17}), {ok:false, error:"Invalid Quest selection Scene"});
  } finally {
    runtime.free();
  }
  const source = JSON.stringify(wire);
  const read = input => spawnSync(tools, ["quest-scene-buttons"], {input, encoding:"utf8"});
  const large = read(source + " ".repeat(8_000_000));
  assert.equal(large.status, 0, large.stderr);
  assert.deepEqual(JSON.parse(large.stdout), JSON.parse(wireNames.stdout));
  const duplicate = read(source.replace('"version":2', '"version":2,"version":2'));
  assert.equal(duplicate.status, 1);
  assert.match(duplicate.stderr, /duplicate JSON key/);
  const old = runTools("quest-scene-buttons", {...wire, version:1});
  assert.equal(old.status, 1);
  const routes = runTools("validate-quest-routes", [
    [[embedded, 17], ["Root", 17], ["root", 17], ["dup", 31], ["valid-button", 31]],
    [embedded, "Root", "dup", "dup", "valid-button"], [17],
  ]);
  assert.equal(routes.status, 0, routes.stderr);
  assert.deepEqual(JSON.parse(routes.stdout), [[2, "button"], [3, "button"], [3, "quest"], [4, "quest"]]);
  for (const [known, expected] of [[[0], []], [[], [[0, "quest"]]]]) {
    const zero = runTools("validate-quest-routes", [[["Root", 0]], ["Root"], known]);
    assert.equal(zero.status, 0, zero.stderr);
    assert.deepEqual(JSON.parse(zero.stdout), expected);
  }
  const repeated = runTools("validate-quest-routes", [[["Root", 17], ["Root", 31]], ["Root"], [17, 31]]);
  assert.equal(repeated.status, 1);
  assert.match(repeated.stderr, /DuplicateKey/);
});

test("Tools derives legacy generated source identities without guessing", () => {
  const classified = runTools("generated-scene-references", [
    "./assets/.scene_generated/a.png", "scene_generated_backup/a.png",
    null, "assets\\SCENE_GENERATED\\b.PNG", "assets/current/c.png",
  ]);
  assert.equal(classified.status, 0, classified.stderr);
  assert.deepEqual(JSON.parse(classified.stdout), [0, 3]);
  const id = "AABBCCDDEEFF00112233445566778899";
  const file = `./assets/.scene_generated/${id}.PNG`;
  const request = input => runTools("generated-source-identity", {file, ...input});
  const legacy = request({});
  assert.equal(legacy.status, 0, legacy.stderr);
  assert.deepEqual(JSON.parse(legacy.stdout), [null, id.toLowerCase()]);
  const decoded = {size: [32, 16], sha256: "a1".repeat(32)};
  const nearFull = {u0: 0.00001, v0: 0, u1: 1, v1: 1};
  const withPixels = request({decoded, uv: nearFull});
  assert.equal(withPixels.status, 0, withPixels.stderr);
  assert.deepEqual(JSON.parse(withPixels.stdout), [[32, 16], decoded.sha256]);
  assert.match(request({uv: nearFull}).stderr, /PartialUv/);
  assert.match(request({decoded, uv: {...nearFull, u1: 0.5}}).stderr, /PartialUv/);
  assert.match(request({file: "./assets/.scene_generated/arbitrary.png"}).stderr, /MissingLegacyIdentifier/);
});

test("Tools obtains the legacy RGBA hash headers from SceneLogic in input order", () => {
  const result = runTools("generated-rgba-headers", [[32, 16], [1, 1], [16, 32]]);
  assert.equal(result.status, 0, result.stderr);
  assert.deepEqual(JSON.parse(result.stdout), ["32x16:", "1x1:", "16x32:"]);
  assert.match(runTools("generated-rgba-headers", [[32, 0]]).stderr, /Invalid generated image size/);
});

test("Tools selects only an exact generated source match", () => {
  const key = [[32, 16], "a1".repeat(32)];
  const candidate = (sprite, sha256 = key[1]) => ({
    source: {type: "plist_sprite", plist: "./assets/ui/sheet.plist", sprite, texture: "external"},
    size: key[0], sha256, legacy: null,
  });
  const [exact, other, mismatched] = [candidate("one"), candidate("two"), candidate("wrong", "b2".repeat(32))];
  const check = (candidates, choice = null) => runTools("select-generated-source", {key, candidates, choice});
  for (const [result, expected] of [
    [check([exact, mismatched]), exact.source],
    [check([exact, other], other.source), other.source],
  ]) {
    assert.equal(result.status, 0, result.stderr);
    assert.deepEqual(JSON.parse(result.stdout), expected);
  }
  assert.match(check([exact, other]).stderr, /AmbiguousCandidate/);
  assert.match(check([exact, mismatched], mismatched.source).stderr, /InvalidChoice/);
  assert.match(check([mismatched]).stderr, /NoCandidate/);
  const zero = "0".repeat(32);
  const legacy = candidates => runTools("select-generated-source", {key: [null, zero], candidates});
  assert.match(legacy([exact]).stderr, /NoCandidate/);
  const verifiedLegacy = legacy([exact, {...other, legacy: zero}]);
  assert.equal(verifiedLegacy.status, 0, verifiedLegacy.stderr);
  assert.deepEqual(JSON.parse(verifiedLegacy.stdout), other.source);
  const mixed = runTools("select-generated-sources", [
    {key, candidates: [exact, other]},
    {key, candidates: [exact, other], choice: other.source},
    {key, candidates: [mismatched]},
  ]);
  assert.equal(mixed.status, 0, mixed.stderr);
  assert.deepEqual(JSON.parse(mixed.stdout), [
    {error: "AmbiguousCandidate"}, {source: other.source}, {error: "NoCandidate"},
  ]);
});

test("Tools diagnoses generated references in extension fields and arrays", () => {
  const file = "./assets/.scene_generated/old.png";
  const result = runTools("generated-document-references", {
    "a/b~c": [{file, label: file}, {plist: "assets/scene_generated/old.plist"}],
    file: "assets/scene_generated_backup/valid.png",
  });
  assert.equal(result.status, 0, result.stderr);
  assert.deepEqual(JSON.parse(result.stdout), [
    ["/a~1b~0c/0/file", file],
    ["/a~1b~0c/1/plist", "assets/scene_generated/old.plist"],
  ]);
});

test("Tools rewrites enumerated Scene images and leaves a second migration unchanged", () => {
  const file = "./assets/.scene_generated/01010101010101010101010101010101.png";
  const record = {file};
  const document = {version: 2, assets: {ui: {
    button: {"a/b~c": {
      state: {normal: {...record, repeat: record, edge_layout: {mode: "separate", right: record}}},
      events: [{type: "show", asset: {group: "image", data: record}}],
    }},
    window: {fixed: record},
  }}};
  const result = runTools("generated-image-records", document);
  assert.equal(result.status, 0, result.stderr);
  const base = "/assets/ui/button/a~1b~0c";
  const records = JSON.parse(result.stdout);
  assert.deepEqual(records.map(([pointer, image]) => [pointer, image.file]), [
    [base + "/state/normal", file],
    [base + "/state/normal/repeat", file],
    [base + "/state/normal/edge_layout/right", file],
    [base + "/events/0/asset/data", file],
  ]);
  const source = {type: "plist_sprite", plist: "./assets/ui/atlas.plist", sprite: "tile", texture: "embedded"};
  const {texture: _storage, ...authoredSource} = source;
  const replacements = Object.fromEntries(records.map(([pointer, image]) => [pointer, {file: image.file, source}]));
  const rewrite = (scene, sources) => spawnSync(tools, ["rewrite-generated-sources"], {
    input: JSON.stringify(scene) + "\n" + JSON.stringify(sources),
    encoding: "utf8",
  });
  const blocked = rewrite(document, replacements);
  assert.equal(blocked.status, 1);
  assert.match(blocked.stderr, /\/assets\/ui\/window\/fixed\/file: Unconverted/);

  delete document.assets.ui.window;
  const first = rewrite(document, replacements);
  assert.equal(first.status, 0, first.stderr);
  const converted = JSON.parse(first.stdout);
  const button = converted.assets.ui.button["a/b~c"];
  assert.deepEqual(button.state.normal, {
    source: authoredSource, repeat: {source: authoredSource}, edge_layout: {mode: "separate", right: {source: authoredSource}},
  });
  assert.deepEqual(button.events[0].asset.data, {source: authoredSource});
  const rescan = runTools("generated-document-references", converted);
  assert.equal(rescan.status, 0, rescan.stderr);
  assert.deepEqual(JSON.parse(rescan.stdout), []);
  const second = rewrite(converted, {});
  assert.equal(second.status, 0, second.stderr);
  assert.equal(second.stdout, first.stdout);
});

test("Tools rewrites large Scenes with a separate replacement payload", () => {
  const file = "./assets/.scene_generated/01010101010101010101010101010101.png";
  const source = {type: "plist_sprite", plist: "./assets/ui/atlas.plist", sprite: "tile", texture: "embedded"};
  const {texture: _storage, ...authoredSource} = source;
  const document = {version: 2, assets: {ui: {image: {tile: {file}}}}, extension: "x".repeat(8_000_000)};
  const replacements = {"/assets/ui/image/tile": {file, source}};
  const rewrite = replacementText => spawnSync(tools, ["rewrite-generated-sources"], {
    input: JSON.stringify(document) + "\n" + replacementText,
    encoding: "utf8",
    maxBuffer: 10_000_000,
  });
  const result = rewrite(JSON.stringify(replacements));
  assert.equal(result.status, 0, result.stderr);
  const updated = JSON.parse(result.stdout);
  assert.deepEqual(updated.assets.ui.image.tile, {source: authoredSource});
  assert.equal(updated.extension.length, document.extension.length);
  const duplicate = rewrite('{"same":{},"same":{}}');
  assert.equal(duplicate.status, 1, duplicate.stderr);
  assert.match(duplicate.stderr, /duplicate JSON key/);
});

test("Client and Tools agree on atlas restoration and packed bounds", () => {
  for (const rotated of [false, true]) {
    const frame = {x: 3, y: 7, sw: 4, sh: 8, width: 12, height: 14, ox: 2, oy: 1, rotated};
    const input = {
      texture: [32, 32], original: [12, 14], packed_origin: [3, 7],
      packed_size: [4, 8], rotation: rotated ? "cw" : "none", trim: [2, 1],
    };
    const result = runTools("atlas-restore", input);
    assert.equal(result.status, 0, result.stderr);
    const [size, [left, top, right, bottom], origin, quarterTurns] = JSON.parse(result.stdout);
    assert.equal(quarterTurns, rotated ? 1 : 0);
    const clientPlan = JSON.parse(client.animation("restoreAtlasFrame", JSON.stringify([frame, 32, 32])));
    assert.equal(clientPlan.ok, true);
    const [x, y] = origin;
    assert.deepEqual(clientPlan.value, {
      size, source: [left, top, right - left, bottom - top],
      transform: rotated ? [0, -1, 1, 0, x, y + right - left] : [1, 0, 0, 1, x, y],
    });
    assert.deepEqual([size, origin], [[12, 14], [2, 1]]);

    const rejected = runTools("atlas-restore", {...input, packed_origin: [30, 7]});
    assert.equal(rejected.status, 1);
    assert.match(rejected.stderr, /Invalid packed atlas bounds/);
    const invalidFrame = {...frame, x: 30};
    assert.equal(JSON.parse(client.animation("restoreAtlasFrame", JSON.stringify([invalidFrame, 32, 32]))).ok, false);
    const batch = runTools("atlas-restore-batch", [
      input, {...input, packed_origin: [30, 7]}, {...input, rotation: rotated ? "ccw" : "none"},
    ]);
    assert.equal(batch.status, 0, batch.stderr);
    const plan = JSON.parse(result.stdout);
    assert.deepEqual(JSON.parse(batch.stdout), [
      {plan}, {error: "Invalid packed atlas bounds"}, {plan: [...plan.slice(0, 3), rotated ? -1 : 0]},
    ]);
  }
});

test("Client and Tools agree on embedded atlas bytes and external texture priority", async t => {
  const leaf = (tag, text) => ({tag, text, children: []});
  const dict = fields => ({tag: "dict", children: Object.entries(fields).flatMap(
    ([key, value]) => [leaf("key", key), value],
  )});
  const records = tree => {
    const result = [];
    const visit = node => {
      const index = result.length;
      const row = [node.tag, node.text ?? "", []];
      result.push(row);
      row[2] = node.children.map(visit);
      return index;
    };
    visit({tag: "plist", children: [tree]});
    return result;
  };
  const frame = dict({frameRect: leaf("string", "{2,3,4,8}"),
    rotated: leaf("true", ""), sourceSize: leaf("string", "{12,10}"),
    offset: leaf("string", "{1,-2}")});
  const source = {type: "plist_sprite", plist: "./assets/ui/hero.plist", sprite: "hero"};
  const embedded = dict({
    frames: dict({hero: frame}),
    metadata: dict({textureImageData: leaf("data", "AAEC/w==")}),
  });
  const decoded = runTools("read-xml-atlas", records(embedded));
  assert.equal(decoded.status, 0, decoded.stderr);
  const nativeBytes = Buffer.from(JSON.parse(decoded.stdout).embedded, "hex");
  const strictAtlas = runTools("check-xml-scene-atlas", records(embedded));
  assert.equal(strictAtlas.status, 0, strictAtlas.stderr);
  assert.deepEqual(JSON.parse(strictAtlas.stdout).frame_names, ["hero"]);
  const layout = {
    version:2, scene:"home", asset_order:["ui.image.hero","ui.image.missing"],
    critical:[], prefetch:[],
    assets:{bgm:{},se:{},background:{},animation:{},ui:{
      image:{hero:{source}, missing:{source:{...source,sprite:"absent"}}},
      button:{},window:{},"toggle button":{},
    }},
  };
  const loadChecks = runTools("scene-load-checks", layout);
  assert.equal(loadChecks.status, 0, loadChecks.stderr);
  assert.deepEqual(JSON.parse(loadChecks.stdout).resources, [{
    path:"ui/hero.plist", required:true, references:["ui.image.hero","ui.image.missing"],
    sprites:{absent:["ui.image.missing"],hero:["ui.image.hero"]},
  }]);
  const [embeddedPlan, bytes] = client.read_xml_plist_atlas(JSON.stringify(embedded), JSON.stringify(source));
  const atlas = JSON.parse(embeddedPlan);
  assert.equal(atlas.ok, true, atlas.error);
  assert.deepEqual(atlas.value.extent, [6, 11]);
  assert.deepEqual(JSON.parse(strictAtlas.stdout).extent, atlas.value.extent);
  assert.deepEqual(atlas.value.frames, [["hero", {
    x: 2, y: 3, sw: 4, sh: 8, tw: 8, th: 4, width: 12, height: 10,
    ox: 3, oy: 5, rotated: true,
  }]]);
  const jsonFrames = JSON.parse(client.animation("atlasFrames", JSON.stringify([{
    hero: {frameRect: "{2,3,4,8}", rotated: true, sourceSize: "{12,10}", offset: "{1,-2}"},
  }])));
  assert.deepEqual(jsonFrames, {ok: true, value: atlas.value.frames});
  const nativeFrames = runTools("atlas-frame-geometry", [
    {frame: [2, 3, 8, 4], rotated: true, sourceSize: [12, 10], offset: [1, -2]},
    {frame: [2, 3, 8, 4], sourceSize: [1, 1]},
    {frame: [2, 3, 8, 4], rotated: true, sourceSize: [12, 10], spriteColorRect: [3, 5, 8, 4]},
    {frame: [2, 3, 8, 4], rotated: true, sourceSize: [12, 10], spriteColorRect: [3, 5, 7, 4]},
  ]);
  assert.equal(nativeFrames.status, 0, nativeFrames.stderr);
  assert.deepEqual(JSON.parse(nativeFrames.stdout), [
    {frame: [2, 3, 8, 4, 12, 10, 3, 5, true]}, {error: "Invalid atlas frame geometry"},
    {frame: [2, 3, 8, 4, 12, 10, 3, 5, true]}, {error: "Invalid atlas frame geometry"},
  ]);
  assert.deepEqual([...nativeBytes], [0, 1, 2, 255]);
  assert.deepEqual([...bytes], [...nativeBytes]);
  const particle = dict({emitterType:leaf("integer", "0"), maxParticles:leaf("integer", "1"),
    particleLifespan:leaf("real", "1"),
    textureImageData:{tag:"array", children:[0, 1, 2, 255].map(value => leaf("integer", String(value)))}});
  const particleResult = runTools("read-xml-atlas", records(particle));
  assert.equal(particleResult.status, 0, particleResult.stderr);
  const nativeParticle = JSON.parse(particleResult.stdout);
  assert.equal(nativeParticle.kind, "particle");
  assert.deepEqual(nativeParticle.document.object.textureImageData, {data:"000102ff"});
  const brokenAtlas = dict({frames:dict({panel:dict({frame:leaf("string", "{0,0,0,2}")})})});
  const diagnostic = runTools("check-xml-scene-atlas", records(brokenAtlas));
  assert.equal(diagnostic.status, 1);
  assert.match(diagnostic.stderr, /InvalidFrame\("panel"\)/);
  assert.equal(runTools("read-xml-atlas", records(brokenAtlas)).status, 0);
  const incomplete = runTools("read-xml-atlas", records(dict({maxParticles:leaf("integer", "1")})));
  assert.equal(incomplete.status, 0, incomplete.stderr);
  assert.equal(JSON.parse(incomplete.stdout).kind, "unknown");
  particle.children.at(-1).children[3].text = "256";
  assert.match(runTools("read-xml-atlas", records(particle)).stderr, /Invalid embedded particle image/);
  const [conflict] = client.read_xml_plist_atlas(JSON.stringify(embedded),
    JSON.stringify({...source, texture: "external"}));
  assert.match(JSON.parse(conflict).error, /Invalid plist source/);

  const invalidPreferredTexture = dict({
    frames: dict({hero: frame}),
    metadata: dict({textureImageData: leaf("string", "")}),
    imageData: leaf("data", "AAEC/w=="),
  });
  const [invalidTexturePlan] = client.read_xml_plist_atlas(
    JSON.stringify(invalidPreferredTexture), JSON.stringify(source));
  assert.equal(JSON.parse(invalidTexturePlan).ok, false);
  const strictTexture = runTools("check-xml-scene-atlas", records(invalidPreferredTexture));
  assert.equal(strictTexture.status, 1);
  assert.match(strictTexture.stderr, /Invalid embedded atlas image/);
  const editorTexture = runTools("read-xml-atlas", records(invalidPreferredTexture));
  assert.equal(editorTexture.status, 0, editorTexture.stderr);
  assert.equal(JSON.parse(editorTexture.stdout).embedded, "000102ff");

  const metadata = {realTextureFileName: "real.png", textureFileName: "fallback.png"};
  const external = dict({
    frames: dict({"page.png": dict({hero: frame}), "icon.png": frame}),
    metadata: dict(Object.fromEntries(Object.entries(metadata).map(([key, value]) => [key, leaf("string", value)]))),
  });
  const inspected = runTools("check-xml-scene-atlas", records(external));
  assert.equal(inspected.status, 0, inspected.stderr);
  assert.deepEqual(JSON.parse(inspected.stdout).page_names, ["page.png"]);
  const native = runTools("atlas-texture-candidates", {filename: "ui/hero.plist", metadata, pages: ["page.png"], runtime: true});
  assert.equal(native.status, 0, native.stderr);
  const [externalPlan] = client.read_xml_plist_atlas(JSON.stringify(external), JSON.stringify(source));
  const outcome = JSON.parse(externalPlan);
  assert.equal(outcome.ok, true, outcome.error);
  const tiers = outcome.value.texture.tiers.map(tier => tier.map(path => path.replace(/^\.\/assets\//, "")));
  assert.deepEqual(tiers, JSON.parse(native.stdout));
  assert.deepEqual(tiers, [
    ["ui/real.png"], ["ui/fallback.png"],
    ["ui/hero.png", "ui/hero.jpg"], ["ui/page.png"],
  ]);
  const editorTiers = runTools("atlas-texture-candidates", {filename: "ui/hero.plist", metadata, pages: ["page.png"]});
  assert.equal(editorTiers.status, 0, editorTiers.stderr);
  assert.deepEqual(JSON.parse(editorTiers.stdout)[2], ["ui/hero.png", "ui/hero.webp", "ui/hero.jpg", "ui/hero.jpeg"]);
  const unsafePage = dict({frames: dict({"../escape.png": dict({hero: frame})})});
  const [unsafePlan] = client.read_xml_plist_atlas(JSON.stringify(unsafePage), JSON.stringify(source));
  assert.match(JSON.parse(unsafePlan).error, /Unsafe external atlas page reference/);
  assert.equal(runTools("atlas-texture-candidates", {
    filename: "ui/hero.plist", metadata, pages: ["../escape.png"],
  }).status, 1);
  const root = await mkdtemp(join(tmpdir(), "scene-logic-atlas-"));
  t.after(() => rm(root, {recursive: true}));
  await mkdir(join(root, "ui"));
  for (const file of ["page.png", "hero.png", "hero.jpg", "fallback.png"]) {
    // The lookup tests file availability. The decoder does not run here.
    await writeFile(join(root, "ui", file), "");
  }
  const resolve = (pages = ["page.png"], runtime = false) => {
    const result = runTools("resolve-atlas-texture", {
      root, filename: "ui/hero.plist", metadata, pages, runtime,
    });
    assert.equal(result.status, 0, result.stderr);
    return JSON.parse(result.stdout);
  };
  assert.equal(resolve().path.replaceAll("\\", "/"), tiers[1][0]);
  await rm(join(root, "ui", "fallback.png"));
  assert.deepEqual(resolve(), {ambiguous: true});
  await rm(join(root, "ui", "hero.png"));
  await rm(join(root, "ui", "hero.jpg"));
  assert.deepEqual(resolve([]), {});
  assert.equal(resolve().path.replaceAll("\\", "/"), tiers[3][0]);
  assert.equal(resolve(["page.png", "page.png"]).path.replaceAll("\\", "/"), tiers[3][0]);
  await writeFile(join(root, "ui", "hero.webp"), "");
  assert.equal(resolve().path.replaceAll("\\", "/"), "ui/hero.webp");
  assert.equal(resolve(["page.png"], true).path.replaceAll("\\", "/"), "ui/page.png");
  assert.equal(resolve(["PAGE.PNG"], true).path.replaceAll("\\", "/"), "ui/page.png");
  const particleTexture = runTools("particle-texture-path", {root, plist: "./assets/ui/emitter.plist", name: "PAGE.PNG"});
  assert.equal(particleTexture.status, 0, particleTexture.stderr);
  assert.equal(JSON.parse(particleTexture.stdout).replaceAll("\\", "/"), "ui/page.png");
  const wrongDirectory = runTools("particle-texture-path", {
    root, plist: "./assets/UI/emitter.plist", name: "page.png",
  });
  assert.equal(wrongDirectory.status, 0, wrongDirectory.stderr);
  assert.equal(JSON.parse(wrongDirectory.stdout), null);
  await writeFile(join(root, "ui", "effect.ExportJson"), "");
  const directMaterials = runTools("resolve-scene-material-paths", {
    root, paths: ["ui/PAGE.PNG", "UI/page.png", "ui/missing.png", "ui/EFFECT.exportjson", "fonts/main.ttf", "data/page.png"],
  });
  assert.equal(directMaterials.status, 0, directMaterials.stderr);
  assert.deepEqual(JSON.parse(directMaterials.stdout), [
    {path: "ui/page.png"}, {error: "Scene material file missing"}, {error: "Scene material file missing"},
    {path: "ui/effect.ExportJson"}, {unsupported: true},
    {error: "Reserved Scene material path", authoring_only: true},
  ]);
  assert.deepEqual(resolve([], true), {});
  assert.equal(runTools("resolve-atlas-texture", {root, filename:"ui/hero.plist",
    metadata:{textureFileName:null},pages:[],runtime:true}).status, 1);
  await rm(join(root, "ui", "hero.webp"));
  await writeFile(join(root, "ui", "second.webp"), "");
  assert.deepEqual(resolve(["page.png", "second.webp"]), {ambiguous: true});
  assert.equal(resolve(["PAGE.PNG", "second.webp"], true).path.replaceAll("\\", "/"), "ui/page.png");
  await writeFile(join(root, "ui", "second.jpg"), "");
  assert.deepEqual(resolve(["PAGE.PNG", "SECOND.JPG"], true), {ambiguous: true});
  const [unsafe] = client.read_xml_plist_atlas(JSON.stringify(external),
    JSON.stringify({...source, image: "../outside.png"}));
  assert.match(JSON.parse(unsafe).error, /Unsafe external atlas reference/);
});

test("Client and Tools agree on animation dependency lookup", () => {
  const root = "./assets/materials/unit";
  const base = `${root}/animation/model.ExportJson`;
  const companionResult = runTools("armature-companion-names", {stem: "model"});
  assert.equal(companionResult.status, 0, companionResult.stderr);
  const [atlas, image] = JSON.parse(companionResult.stdout);
  const clientDependencies = JSON.parse(client.animation_assets("dependencies",
    JSON.stringify(["armature", {armature_data: []}, base])));
  assert.deepEqual(clientDependencies.value, {atlases: [atlas], images: []});
  assert.deepEqual([atlas, image], ["model0.plist", "model0.png"]);
  for (const [document, expected] of [
    [{armature_data: []}, [atlas]],
    [{armature_data: [], config_file_path: []}, []],
    [{armature_data: [], config_file_path: ["authored.plist"]}, ["authored.plist"]],
    [{armature_data: [], config_png_path: ["authored.png"]}, [atlas, "authored.png"]],
  ]) {
    const native = spawnSync(tools, ["read-runtime-exportjson-references"], {
      input: JSON.stringify("model.ExportJson") + "\n" + JSON.stringify(document),
      encoding: "utf8",
    });
    assert.equal(native.status, 0, native.stderr);
    const runtime = JSON.parse(client.animation_assets("dependencies", JSON.stringify(["armature", document, base])));
    assert.equal(runtime.ok, true, runtime.error);
    assert.deepEqual(JSON.parse(native.stdout), expected);
    assert.deepEqual([...runtime.value.atlases, ...runtime.value.images], expected);
  }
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
  const webp = `${root}/animation/preview.webp`;
  for (const [runtime, expected] of [[false, webp.slice("./assets/".length)], [true, null]]) {
    const result = runTools("resolve-animation-dependencies", {
      base, runtime, paths: [...paths, webp], references: ["preview.webp", "page.png"],
    });
    assert.equal(result.status, 0, result.stderr);
    assert.deepEqual(JSON.parse(result.stdout), [{path: expected}, outcomes[0]]);
  }
  const workspace = "./assets/workspace/root";
  const runtime = runTools("resolve-animation-dependencies", {
    base: `${workspace}/animation/model.ExportJson`, runtime: true,
    paths: [`${workspace}/data/peer.png`, `${workspace}/textures/peer.png`], references: ["peer.png"],
  });
  assert.equal(runtime.status, 0, runtime.stderr);
  assert.deepEqual(JSON.parse(runtime.stdout), [{path: "workspace/root/textures/peer.png"}]);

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

test("Tools preview validates authored material paths with SceneLogic", () => {
  const path = "./assets/Images/Actor.PNG";
  const valid = runTools("scene-asset-path", {path});
  assert.equal(valid.status, 0, valid.stderr);
  assert.equal(JSON.parse(valid.stdout), "assets/Images/Actor.PNG");
  assert.equal(client.scene_asset_reference(path)[0], "Images/Actor.PNG");
  const reserved = "./assets/data/Actor.PNG";
  assert.equal(runTools("scene-asset-path", {path: reserved}).status, 0);
  const runtime = runTools("scene-asset-path", {path: reserved, runtime: true});
  assert.equal(runtime.status, 1);
  assert.match(runtime.stderr, /Reserved/);
  const batch = runTools("scene-asset-path-errors", [path, "./assets/ui/../actor.png",
    "./assets/ui/.scene_generated/a.png", "./assets/dict/active.json", path]);
  assert.equal(batch.status, 0, batch.stderr);
  assert.deepEqual(JSON.parse(batch.stdout), [null, "InvalidSegment", "Generated", "Reserved", null]);
  for (const [path, diagnostic] of [["assets/ui/../actor.png", /InvalidSegment/],
    ["assets/ui/.scene_generated/a.png", /Generated/], ["assets/dict/active.json", /Reserved/],
    ["out/ui/actor.png", /Prefix/]]) {
    const invalid = runTools("scene-asset-path", {path});
    assert.equal(invalid.status, 1);
    assert.match(invalid.stderr, diagnostic);
  }
});

test("Client and Tools parse and classify the same ExportJson families", () => {
  const nativeRead = (operation, raw) => spawnSync(tools, [operation], {input: raw, encoding: "utf8"});
  for (const [document, expected] of [
    [{armature_data: [{name: "sample", bone_data: []}]}, "armature"],
    [{widgetTree: {}}, "widget"],
    [{armature_data: [], widgetTree: {}}, null],
    [{armature_data: {}, widgetTree: []}, null],
  ]) {
    const raw = "\uFEFF" + JSON.stringify(document);
    const encoded = new TextEncoder().encode(raw);
    const result = JSON.parse(client.parse_export_json(encoded));
    const native = runTools("classify-exportjson", {
      armature: Array.isArray(document.armature_data),
      widget: document.widgetTree !== undefined && !Array.isArray(document.widgetTree),
    });
    assert.equal(result.ok, expected !== null, result.error);
    assert.equal(native.status, expected === null ? 1 : 0, native.stderr);
    const read = nativeRead("read-exportjson", raw);
    assert.equal(read.status, expected === null ? 1 : 0, read.stderr);
    if (expected !== null) {
      assert.equal(result.value.kind, expected);
      assert.equal(JSON.parse(native.stdout), expected === "widget" ? "ui" : expected);
      assert.deepEqual(JSON.parse(read.stdout), result.value.raw);
      const kind = nativeRead("read-exportjson-kind", raw);
      assert.equal(kind.status, 0, kind.stderr);
      assert.equal(JSON.parse(kind.stdout), expected === "widget" ? "ui" : expected);
    }
  }
  const duplicate = '{"widgetTree":{},"animation":{"actionlist":[],"actionlist":[]}}';
  assert.equal(nativeRead("read-exportjson", duplicate).status, 1);
  assert.equal(JSON.parse(client.parse_export_json(new TextEncoder().encode(duplicate))).ok, false);
});

async function loadPreview() {
  const wasm = await readFile(process.env.SCENE_TOOLS_PREVIEW_WASM ?? new URL(
    "../../Tools/target/wasm32-unknown-unknown/release/scene-preview-clock.wasm",
    import.meta.url,
  ));
  const {instance} = await WebAssembly.instantiate(wasm);
  return instance.exports;
}

test("Client and Tools compare normal image geometry, UV editing and background crops", async () => {
  const preview = await loadPreview();
  const readUv = () => Array.from({length: 8}, (_, i) => preview.preview_uv_value(i));
  const size = [10, 8];
  const authored = [0.25, 0.1875, 0.85, 0.8125];
  const native = runTools("uv-convert", {mode: "from_uv", size, values: authored});
  assert.equal(native.status, 0, native.stderr);
  assert.equal(preview.preview_uv_convert(...size, 0, ...authored), 1);
  const [x, y, w, h, ...uv] = readUv();
  assert.deepEqual([x, y, w, h], JSON.parse(native.stdout));
  const fromPixels = runTools("uv-convert", {mode: "from_pixels", size, values: [x, y, w, h]});
  assert.equal(fromPixels.status, 0, fromPixels.stderr);
  assert.deepEqual(uv, JSON.parse(fromPixels.stdout));
  assert.equal(preview.preview_uv_convert(...size, 1, x, y, w, h), 1);
  assert.deepEqual(readUv(), [x, y, w, h, ...uv]);
  assert.equal(preview.preview_uv_convert(...size, 1, x + 0.5, y, w, h), 0);
  assert.equal(preview.preview_uv_convert(...size, 0, 0.01, 0.01, 0.02, 0.02), 0);
  const normalGeometry = edges => {
    const [u0, v0, u1, v1] = edges;
    const result = JSON.parse(client.scene_geometry("imageGeometry", JSON.stringify([
      {width: size[0], height: size[1]}, {uv: {u0, v0, u1, v1}},
    ])));
    assert.equal(result.ok, true, result.error);
    return result.value;
  };
  const assertExtent = (edges, width, height) => {
    const {width: actualWidth, height: actualHeight} = normalGeometry(edges);
    assert.ok(Math.abs(actualWidth - width) < 1e-12);
    assert.ok(Math.abs(actualHeight - height) < 1e-12);
  };
  assertExtent(uv, w, h);
  assertExtent(authored, w, h);
  assert.deepEqual([w, h], [6, 4]);
  const viewport = {scale: 1, cx: 640, cy: 360, left: 0, top: 0, width: 1280, height: 720};
  const origin = {left: 0, top: 0};
  const matrix = [1, 0, 0, 1, 0, 0];
  const clientHit = (geometry, point) => {
    const result = JSON.parse(client.render_geometry("hit", JSON.stringify([{matrix, geometry}, viewport, origin, ...point])));
    assert.equal(result.ok, true, result.error);
    return result.value;
  };
  const clientFractional = normalGeometry(authored);
  const clientInteger = normalGeometry(uv);
  preview.sprite_geometry(0, 0, 1, 1, 0, 0, 1);
  for (const [point, expected] of [
    [[640, 360], true],
    [[640, 357.75], false],
    [[640, 362.25], false],
    [[640, 363], false],
  ]) {
    assert.equal(clientHit(clientFractional, point), expected);
    assert.equal(clientHit(clientInteger, point), expected);
    assert.equal(Boolean(preview.sprite_hit(...point, -w / 2, -h / 2, w / 2, h / 2)), expected);
  }
  preview.preview_uv_projection(10, 8, 100, 40, 20, 32);
  assert.deepEqual([preview.preview_uv_project(5, 3, 0), preview.preview_uv_project(5, 3, 1)], [110, 52]);
  assert.deepEqual([preview.preview_uv_pointer(111, 54, 0), preview.preview_uv_pointer(111, 54, 1)], [6, 4]);
  assert.deepEqual([preview.preview_uv_pointer(90, 100, 0), preview.preview_uv_pointer(90, 100, 1)], [0, 8]);
  for (const [width, height, expected] of [
    [1024, 576, [0, 0, 1024, 576]],
    [1024, 768, [0, 96, 1024, 576]],
    [1536, 432, [384, 0, 768, 432]],
  ]) {
    const result = JSON.parse(client.scene_geometry("backgroundGeometry", JSON.stringify([{width, height}])));
    assert.equal(result.ok, true, result.error);
    const [patch] = result.value.patches;
    assert.deepEqual([patch.width, patch.height], [1280, 720]);
    // Convert the Client UV origin and span to the Tools source pixel rectangle.
    const crop = [patch.u0 * width, patch.v0 * height,
      (patch.u1 - patch.u0) * width, (patch.v1 - patch.v0) * height];
    assert.equal(preview.backdrop_geometry(width, height), 1);
    assert.deepEqual(crop, expected);
    assert.deepEqual(crop, expected.map((_, index) => preview.backdrop_source(index)));
  }
  assert.equal(preview.backdrop_geometry(0, 576), 0);
  assert.equal(JSON.parse(client.scene_geometry("backgroundGeometry", '[{"width":0,"height":576}]')).ok, false);
});

test("Client and Tools project and hit the same transformed image", async () => {
  const preview = await loadPreview();
  const scene = (method, args) => client.scene_geometry(method, JSON.stringify(args));
  const render = (method, args) => client.render_geometry(method, JSON.stringify(args));
  const value = output => {
    const result = JSON.parse(output);
    assert.equal(result.ok, true, result.error);
    return result.value;
  };
  const surface = {width: 1280, height: 720};
  const viewport = value(scene("viewport", [surface.width, surface.height, {}]));
  const geometry = value(scene("imageGeometry", [{width: 100, height: 80}, {}]));
  const origin = {left: 0, top: 0};
  const bounds = [-50, -40, 50, 40];
  const corners = [[-50, 40], [-50, -40], [50, 40], [50, 40], [-50, -40], [50, -40]];
  const project = ([x, y]) => [preview.sprite_project(x, y, 0), preview.sprite_project(x, y, 1)];
  const rasterRect = () => [0, 1, 2, 3].map(index => preview.sprite_raster_value(index));
  preview.sprite_raster_destination(-12, -5, 20, 33);
  assert.deepEqual(rasterRect(), [-12, -33, 32, 38]);

  for (const flip of [0, 1, 2, 3]) {
    const placement = {px: 19, py: -24, sx: 1.75, sy: 0.625, rotate: 0.4,
      flip_x: Boolean(flip & 1), flip_y: Boolean(flip & 2)};
    preview.sprite_geometry(placement.px, placement.py, placement.sx, placement.sy, placement.rotate, flip, 1);
    const node = {matrix: value(scene("transform", [placement])), geometry};
    const [{vertices}] = value(render("draw", [node, viewport, surface, surface])).patches;
    preview.sprite_raster_destination(...bounds);
    const [left, top, width, height] = rasterRect();
    const [a, b, c, d, tx, ty] = Array.from({length: 6}, (_, index) => preview.sprite_matrix(index));
    const rasterCorners = [[left, top], [left, top + height], [left + width, top],
      [left + width, top], [left, top + height], [left + width, top + height]];
    for (const [index, corner] of corners.entries()) {
      const [x, y] = project(corner);
      const [clipX, clipY] = vertices.slice(4 * index, 4 * index + 2);
      // Client clip coordinates map back to Tools canvas pixels.
      assert.ok(Math.abs((clipX + 1) * surface.width / 2 - x) < 1e-9);
      assert.ok(Math.abs((1 - clipY) * surface.height / 2 - y) < 1e-9);
      const [localX, localY] = rasterCorners[index];
      assert.ok(Math.abs(a * localX + c * localY + tx - x) < 1e-9);
      assert.ok(Math.abs(b * localX + d * localY + ty - y) < 1e-9);
    }
    for (const [point, expected] of [[[49, -39], true], [[51, 0], false], [[0, 41], false]]) {
      const screen = project(point);
      assert.equal(Boolean(preview.sprite_hit(...screen, ...bounds)), expected);
      assert.equal(value(render("hit", [node, viewport, origin, ...screen])), expected);
    }
    const inside = [[0, 0], [30, 20]].map(project);
    assert.equal(value(render("hitPath", [node, viewport, origin, inside])), true);
    assert.equal(value(render("hitPath", [node, viewport, origin,
      [inside[0], project([51, 0]), inside[1]]])), false);
    const idleEdge = project([49, -39]);
    const idleCorner = project(corners[0]);
    const center = project([0, 0]);
    for (const factor of [undefined, 0.02, 0.5, 1]) {
      const press = preview.button_press_scale(factor ?? 1);
      assert.equal(press, factor ?? 1);
      preview.sprite_geometry(placement.px, placement.py, placement.sx, placement.sy, placement.rotate, flip, press);
      const corner = project(corners[0]);
      for (const [axis, coordinate] of corner.entries()) {
        assert.ok(Math.abs(coordinate - (center[axis] + (idleCorner[axis] - center[axis]) * press)) < 1e-9);
      }
      assert.equal(Boolean(preview.sprite_hit(...idleEdge, ...bounds)), true);
      assert.equal(value(render("hit", [node, viewport, origin, ...idleEdge])), true);

      const view = new client.SceneViewCore();
      try {
        const call = (method, args) => value(view.call(method, JSON.stringify(args)));
        const reference = "ui.button.preview";
        const state = {file: "./assets/button.png", uv: {u0: 0, v0: 0, u1: 1, v1: 1}};
        const button = {...placement, press_scale: factor, state: {idle: state, "on push": state}};
        call("initialize", [{version: 2, scene: "home", asset_order: [reference], critical: [], prefetch: [],
          assets: {bgm: {}, se: {}, background: {}, animation: {},
            ui: {image: {}, button: {preview: button}, "toggle button": {}, window: {}}}}]);
        const [pressed] = call("spriteNodes", [[[reference, node.matrix]], reference]);
        assert.equal(pressed.sprite.key, factor === undefined ? "on push" : "idle");
        if (preview.button_uses_pressed_image) {
          assert.equal(Boolean(preview.button_uses_pressed_image(Number(factor !== undefined), press)),
            pressed.sprite.key === "on push");
        }
        assert.equal(pressed.node.matrix.length, node.matrix.length);
        pressed.node.matrix.forEach((component, index) =>
          assert.ok(Math.abs(component - node.matrix[index]) < 1e-12));
        const [a, b, c, d, x, y] = pressed.node.drawMatrix ?? pressed.node.matrix;
        const [localX, localY] = corners[0];
        const clientCorner = [surface.width / 2 + a * localX + c * localY + x,
          surface.height / 2 - (b * localX + d * localY + y)];
        clientCorner.forEach((coordinate, axis) => assert.ok(Math.abs(coordinate - corner[axis]) < 1e-9));
      } finally {
        view.free();
      }
    }
  }
  for (const [zoom, panX, panY] of [[1, 0, 0], [2, 37, -21], [0.5, -19, 42]]) {
    preview.editor_camera(zoom, panX, panY);
    const [a, b, c, d, tx, ty] = Array.from({length: 6}, (_, index) => preview.editor_camera_value(index));
    for (const [x, y] of [[0, 0], [640, 360], [1280, 720], [217, 491]]) {
      const screen = [a * x + c * y + tx, b * x + d * y + ty];
      assert.deepEqual(screen, [640 + zoom * (x - 640 + panX), 360 + zoom * (y - 360 + panY)]);
      preview.editor_client_pointer(17 + screen[0] / 2, 43 + screen[1] / 4, 17, 43, 640, 180);
      assert.deepEqual(Array.from({length: 4}, (_, index) => preview.editor_pointer_value(index) + 0),
        [x, y, x - 640, 360 - y]);
    }
  }
  // Editing uses the same rotation-local coordinates as sprite placement.
  const rotation = Math.PI / 2;
  assert.equal(preview.editor_transform_begin(20, -10, 2, 3, rotation, 0, 0), 1);
  assert.equal(preview.editor_transform_scale(-40, 10, 0), 1);
  const scales = () => [preview.editor_transform_scale_value(0), preview.editor_transform_scale_value(1)];
  assert.deepEqual(scales(), [4, 9]);
  assert.equal(preview.editor_transform_scale(-40, 10, 1), 1);
  assert.deepEqual(scales(), [4, 6]);
  assert.equal(preview.editor_transform_scale(20, -10, 0), 1);
  assert.deepEqual(scales(), [0.02, 0.02]);
  assert.equal(preview.editor_transform_begin(0, 0, 1, 1, 0, -10, 1), 1);
  const delta = preview.editor_transform_rotate(-10, -1, 0);
  assert.ok(Math.abs(delta - 2 * Math.atan(0.1)) < 1e-12);
  assert.equal(preview.editor_transform_rotate(-10, -1, 1), Math.PI / 12);
  assert.equal(preview.editor_transform_begin(0, 0, 1, 1, 0, 0, 10), 1);
  assert.equal(preview.editor_transform_scale(1000, 1000, 0), 1);
  assert.deepEqual(scales(), [1,32]);
  assert.equal(preview.editor_transform_begin(NaN, 0, 1, 1, 0, 0, 0), 0);
  assert.equal(preview.editor_transform_scale(1, 1, 0), 0);
  const snapResult = () => Array.from({length:4},(_,index)=>preview.editor_snap_value(index));
  assert.equal(preview.editor_snap(-15,15,10,1,0,0),1);
  assert.deepEqual(snapResult(),[-10,20,NaN,NaN]);
  const extent = [[-10,-5,10,5],[1,1]];
  const peers = [[[100,50],extent],[[200,100],extent]];
  const snapInput = new TextEncoder().encode(JSON.stringify([extent,peers]));
  const snapPtr = preview.preview_layout_buffer(snapInput.length);
  new Uint8Array(preview.memory.buffer,snapPtr,snapInput.length).set(snapInput);
  assert.equal(preview.editor_snap(79,38,1,1,1,0),1);
  assert.deepEqual(snapResult(),[80,40,90,45]);
  assert.equal(preview.editor_snap(147,77,1,1,0,1),1);
  assert.deepEqual(snapResult(),[150,75,150,75]);
  assert.equal(preview.editor_snap(140,65,1,2,0,1),1);
  assert.deepEqual(snapResult(),[140,65,NaN,NaN]);
  assert.equal(preview.editor_snap(0,0,0,1,0,0),0);
  assert.deepEqual(snapResult(),[NaN,NaN,NaN,NaN]);
  const writeGeometryInput = value => {
    const bytes = new TextEncoder().encode(JSON.stringify(value));
    const ptr = preview.preview_layout_buffer(bytes.length);
    assert.notEqual(ptr,0);
    new Uint8Array(preview.memory.buffer,ptr,bytes.length).set(bytes);
  };
  const selectionNodes = [
    [[0,0,1,1,0],[false,false],[-10,-5,10,5],null],
    null,
    [[20,0,1,1,Math.PI/2],[true,false],[-10,-5,10,5],null],
    [[200,0,1,1,0],[false,false],[-10,-5,10,5],null],
  ];
  writeGeometryInput([[655,350],[650,355],selectionNodes]);
  assert.equal(preview.editor_marquee_pick(),2);
  assert.deepEqual([preview.editor_marquee_index(0),preview.editor_marquee_index(1)],[0,2]);
  writeGeometryInput([[650,355],[650,355],selectionNodes]);
  assert.equal(preview.editor_marquee_pick(),1);
  assert.equal(preview.editor_marquee_index(0),0);
  writeGeometryInput([[10,20],[-4,3]]);
  assert.equal(preview.editor_translate_selection(10,20,13,-5),1);
  assert.deepEqual([0,1].map(index=>[preview.editor_translated_value(index,0),preview.editor_translated_value(index,1)]),[[13,-5],[-1,-22]]);
  assert.equal(preview.editor_translate_selection(10,20,NaN,-5),0);
});

test("Tools attached text reflects its offset while keeping glyphs readable", async () => {
  const preview = await loadPreview();
  preview.text_geometry(10, 20, 2, 3, 0, 1, 4, -5, 20, 12, 1);
  assert.deepEqual([0, 1, 2, 3].map(index => preview.text_destination(index)), [-10, -6, 20, 12]);
  assert.deepEqual(Array.from({length: 6}, (_, index) => preview.text_matrix(index) + 0),
    [2, 0, 0, 3, 642, 355]);
  assert.deepEqual(Array.from({length: 4}, (_, i) => [preview.text_corner(i, 0), preview.text_corner(i, 1)]),
    [[622, 337], [662, 337], [662, 373], [622, 373]]);
  assert.equal(preview.text_hit(622, 337), 1);
  assert.equal(preview.text_hit(621, 337), 0);
  preview.text_geometry(10, 20, 2, 3, 0, 1, 4, -5, 20, 12, 0.5);
  assert.deepEqual(Array.from({length: 6}, (_, index) => preview.text_matrix(index) + 0),
    [1, 0, 0, 1.5, 646, 347.5]);
  assert.equal(preview.scroll_geometry(10, 20, 120, 90, 2), 1);
  assert.equal(preview.text_apply_scroll(30, 5), 1);
  assert.deepEqual(Array.from({length: 6}, (_, index) => preview.text_matrix(index) + 0),
    [1, 0, 0, 1.5, 646, 342.5]);
});

test("Tools native and WebView button rendering agree on the selected state", async () => {
  const preview = await loadPreview();
  for (const [active, scale, key] of [
    [false, null, "idle"], [false, 0.5, "idle"], [true, null, "on push"],
    [true, 1, "idle"], [true, 0.02, "idle"],
  ]) {
    const result = runTools("button-state-key", [active, scale]);
    assert.equal(result.status, 0, result.stderr);
    assert.equal(JSON.parse(result.stdout), key);
    assert.equal(active && preview.button_uses_pressed_image(Number(scale !== null), scale) !== 0,
      key === "on push");
  }
});

test("Client and Tools agree on rotated reflected sprite corners and clipped hits", async () => {
  const preview = await loadPreview();
  const viewport = {scale: 1, cx: 640, cy: 360, left: 0, top: 0, width: 1280, height: 720};
  const size = {width: 1280, height: 720};
  const origin = {left: 0, top: 0};
  const transform = [30, -20, 2, 0.5, Math.PI / 2];
  const bounds = [-10, -6, 10, 6];
  const scroll = [[30, -20], [4, 30], [false, false], [0, 0]];
  const node = {
    matrix: [0, -2, -0.5, 0, 30, -20],
    geometry: {width: 20, height: 12,
      patches: [{x: 0, y: 0, width: 20, height: 12, u0: 0, v0: 0, u1: 1, v1: 1}]},
    clip: {x: 28, y: -35, width: 4, height: 30},
  };
  const render = (method, ...args) => {
    const result = JSON.parse(client.render_geometry(method, JSON.stringify(args)));
    assert.equal(result.ok, true, result.error);
    return result.value;
  };
  preview.sprite_geometry(...transform, 1, 1);
  preview.sprite_corners(...bounds, 1);
  assert.equal(preview.sprite_draw_ready(), 1);
  preview.sprite_raster_destination(...bounds);
  const [left, top, width, height] = [0, 1, 2, 3].map(index => preview.sprite_raster_value(index));
  const [a, b, c, d, tx, ty] = Array.from({length: 6}, (_, index) => preview.sprite_matrix(index));
  const rasterCorners = [[left, top], [left + width, top],
    [left + width, top + height], [left, top + height]];
  const plan = render("draw", node, viewport, size, size);
  assert.deepEqual(plan.scissor, [668, 325, 4, 30]);
  const vertices = plan.patches[0].vertices;
  const offsets = [0, 8, 20, 4];
  for (const [index, offset] of offsets.entries()) {
    const [x, y] = rasterCorners[index];
    const canvas = [a * x + c * y + tx, b * x + d * y + ty];
    // Convert Client clip coordinates back to the canvas coordinates used by Tools.
    const actual = [(vertices[offset] + 1) * 640, (1 - vertices[offset + 1]) * 360];
    for (const [axis, coordinate] of actual.entries()) {
      assert.ok(Math.abs(coordinate - preview.sprite_corner(index, axis)) < 1e-9);
      assert.ok(Math.abs(coordinate - canvas[axis]) < 1e-9);
    }
  }
  const points = [[670, 380, true], [667, 380, false], [670, 396, false]];
  const encoder = new TextEncoder();
  for (const [x, y, expected] of points) {
    const input = encoder.encode(JSON.stringify([[[transform, [true, false], bounds, scroll]], [[x, y]]]));
    const buffer = preview.preview_layout_buffer(input.length);
    assert.notEqual(buffer, 0);
    new Uint8Array(preview.memory.buffer, buffer, input.length).set(input);
    assert.equal(preview.preview_sprite_pick_path() === 0, expected);
    assert.equal(render("hit", node, viewport, origin, x, y), expected);
  }
});

test("Client and Tools agree on scroll clip bounds and edge hits", async () => {
  const preview = await loadPreview();
  const viewport = {scale: 1, cx: 640, cy: 360, left: 0, top: 0, width: 1280, height: 720};
  const clip = {x: -100, y: 20, width: 120, height: 90};
  const node = {clip, matrix: [1, 0, 0, 1, 0, 0], geometry: {width: 400, height: 400}};
  const origin = {left: 0, top: 0};
  const render = (method, ...args) => {
    const result = JSON.parse(client.render_geometry(method, JSON.stringify(args)));
    assert.equal(result.ok, true, result.error);
    return result.value;
  };
  assert.equal(preview.scroll_geometry(-40, 65, 120, 90, 3), 1);
  const [x, y, width, height] = [0, 1, 2, 3].map(index => preview.scroll_frame(index));
  assert.deepEqual({x, y, width, height}, {x: 540, y: 250, width: 120, height: 90});
  assert.deepEqual(render("clip", node, viewport), {x, y, width, height});
  assert.equal(preview.scroll_geometry(-630, 65, 120, 90, 3), 1);
  const partial = {...node, clip: {...clip, x: -690}};
  const [left, top, clippedWidth, clippedHeight] = [0, 1, 2, 3].map(index => preview.scroll_clip(index));
  assert.deepEqual({x: left, y: top, width: clippedWidth, height: clippedHeight},
    render("clip", partial, viewport));
  assert.deepEqual([left, top, clippedWidth, clippedHeight], [0, 250, 70, 90]);
  const partialNode = {...partial, matrix: [1, 0, 0, 1, -630, 65]};
  const partialGroup = [true, -630, 65, 120, 90];
  const encodedPartial = new TextEncoder().encode(JSON.stringify([partialGroup]));
  const partialBuffer = preview.preview_layout_buffer(encodedPartial.length);
  assert.notEqual(partialBuffer, 0);
  new Uint8Array(preview.memory.buffer, partialBuffer, encodedPartial.length).set(encodedPartial);
  for (const [px, expected] of [[-1, false], [0, true], [70, true], [71, false]]) {
    assert.equal(preview.scroll_pick(px, 295) === 0, expected);
    assert.equal(render("hit", partialNode, viewport, origin, px, 295), expected);
  }
  assert.equal(preview.scroll_geometry(-800, 65, 120, 90, 3), 1);
  assert.deepEqual([0, 1, 2, 3].map(index => preview.scroll_clip(index)), [0, 0, 0, 0]);
  assert.equal(render("clip", {...partial, clip: {...clip, x: -860}}, viewport), null);
  const groups = new TextEncoder().encode(JSON.stringify([[true, -40, 65, 120, 90]]));
  const groupBuffer = preview.preview_layout_buffer(groups.length);
  assert.notEqual(groupBuffer, 0);
  new Uint8Array(preview.memory.buffer, groupBuffer, groups.length).set(groups);
  for (const [px, py, expected] of [[540, 250, true], [660, 340, true], [539, 250, false], [640, 341, false]]) {
    assert.equal(preview.scroll_pick(px, py) === 0, expected);
    assert.equal(render("hit", node, viewport, origin, px, py), expected);
  }
  const shifted = {clip, matrix: [1, 0, 0, 1, -55, 70], geometry: {width: 20, height: 20}};
  const candidates = [
    [[-55, 70, 1, 1, 0], [false, false], [-10, -10, 10, 10], null],
    [[-80, 50, 1, 1, 0], [false, false], [-10, -10, 10, 10], [[-40, 65], [120, 90], [true, true], [25, 20]]],
    [[-55, 70, 1, 1, 0], [false, false], [-10, -10, 10, 10], [[1000, 65], [120, 90], [true, true], [0, 0]]],
  ];
  const pick = (points, nodes = candidates) => {
    const encoded = new TextEncoder().encode(JSON.stringify([nodes, points]));
    const buffer = preview.preview_layout_buffer(encoded.length);
    assert.notEqual(buffer, 0);
    new Uint8Array(preview.memory.buffer, buffer, encoded.length).set(encoded);
    return preview.preview_sprite_pick_path();
  };
  const scrolledCandidate = candidates[1];
  for (const [px, py] of [[560, 310], [585, 290], [575, 280], [596, 290], [585, 301]]) {
    assert.equal(pick([[px, py]], [scrolledCandidate]) === 0,
      render("hit", shifted, viewport, origin, px, py));
  }
  const hits = render("hits", [{...shifted, clip: null}, shifted, {...shifted, clip: {...clip, x: 940}}],
    viewport, origin, 585, 290);
  assert.deepEqual(hits, [0, 1]);
  assert.equal(pick([[585, 290], [586, 290]]), hits.at(-1));
  for (const [points, expected] of [
    [[[585, 290], [586, 290]], true],
    [[[585, 290], [535, 290], [586, 290]], false],
    [[], false],
  ]) {
    assert.equal(pick(points) >= 0, expected);
    const offset = {left: 40, top: 70};
    assert.equal(render("hitPath", shifted, viewport, offset,
      points.map(([x, y]) => [x + offset.left, y + offset.top])), expected);
  }
  assert.equal(pick([[535, 290]]), -1);
  assert.equal(pick([[585, 290], [535, 290], [586, 290]]), -1);
  candidates.splice(1, 0, [[null, 70, 1, 1, 0], [false, false], [-10, -10, 10, 10], null]);
  assert.equal(pick([[585, 290], [586, 290]]), 2);
  assert.equal(preview.scroll_geometry(-40, 65, 120, 90, 3), 1);
  preview.sprite_geometry(-80, 50, 1, 1, 0, 0, 1);
  assert.equal(preview.sprite_apply_scroll(25, 20), 1);
  assert.deepEqual([preview.sprite_matrix(4), preview.sprite_matrix(5)], [585, 290]);
  assert.equal(preview.scroll_geometry(-40, 65, 120, 90, 2), 1);
  const reference = "ui.image.card";
  const scene = {
    version:2, scene:"scroll_preview", asset_order:[reference], critical:[], prefetch:[],
    assets:{bgm:{},se:{},background:{},animation:{},ui:{button:{},window:{},"toggle button":{},
      image:{card:{file:"./assets/card.png",px:-80,py:50,sx:1,sy:1,rotate:0}}}},
    scroll_groups:{list:{px:-40,py:65,width:120,height:90,
      scroll_x:false,scroll_y:true,members:[reference]}},
  };
  const sceneView = new client.SceneViewCore();
  const call = (method, ...args) => {
    const result = JSON.parse(sceneView.call(method, JSON.stringify(args)));
    assert.equal(result.ok, true, result.error);
    return result.value;
  };
  try {
    call("initialize", scene);
    call("scroll", "list", -25, 20);
    const matrix = [1, 0, 0, 1, -80, 50];
    const resources = {[reference]:{matrix, states:["normal"], ready:true}};
    const [{node:prepared}] = call("frameNodes", resources, null);
    assert.deepEqual(prepared.clip, clip);
    preview.sprite_geometry(-80, 50, 1, 1, 0, 0, 1);
    assert.equal(preview.sprite_apply_scroll(25, 20), 1);
    assert.deepEqual([preview.sprite_matrix(4), preview.sprite_matrix(5)],
      [viewport.cx + prepared.matrix[4], viewport.cy - prepared.matrix[5]]);
    const [x, y, width, height] = [0, 1, 2, 3].map(index => preview.sprite_clip(index));
    assert.deepEqual({x, y, width, height}, render("clip", prepared, viewport));
    const hitNode = {...prepared, geometry:{width:20,height:20}};
    const candidate = [[-80, 50, 1, 1, 0], [false, false], [-10, -10, 10, 10],
      [[-40, 65], [120, 90], [false, true], [25, 20]]];
    for (const [px, py, expected] of [[560,290,true], [570,300,true], [571,290,false], [585,290,false]]) {
      assert.equal(render("hit", hitNode, viewport, origin, px, py), expected);
      assert.equal(pick([[px, py]], [candidate]) === 0, expected);
    }
    scene.scroll_groups.list.scroll_x = true;
    call("initialize", scene);
    call("scroll", "list", -25, 20);
    const [{node:bothAxes}] = call("frameNodes", resources, null);
    assert.deepEqual(bothAxes.matrix, shifted.matrix);
    assert.deepEqual(bothAxes.clip, clip);
    const shiftedHitNode = {...bothAxes, geometry:shifted.geometry};
    const points = [[575, 280, true], [595, 300, true], [596, 290, false], [560, 290, false]];
    for (const [px, py, expected] of points) {
      assert.equal(render("hit", shiftedHitNode, viewport, origin, px, py), expected);
      assert.equal(pick([[px, py]], [scrolledCandidate]) === 0, expected);
    }
  } finally {
    sceneView.free();
  }
  const verticalOnly = [...scrolledCandidate.slice(0, 3), [[-40, 65], [120, 90], [false, true], [25, 20]]];
  const verticalNode = {...shifted, matrix: [1, 0, 0, 1, -80, 70]};
  for (const [px, py, expected] of [[560, 290, true], [585, 290, false]]) {
    assert.equal(pick([[px, py]], [verticalOnly]) === 0, expected);
    assert.equal(render("hit", verticalNode, viewport, origin, px, py), expected);
  }
  const outside = {...node, clip: {...clip, x: 1000}};
  assert.equal(render("clip", outside, viewport), null);
  assert.equal(render("hit", outside, viewport, origin, 640, 360), false);
  assert.deepEqual(render("hits", [outside, node, {...node, visible: false}, node],
    viewport, origin, 640, 295), [1, 3]);
});

test("Tools normalizes wheel input before applying shared scroll bounds", async () => {
  const preview = await loadPreview();
  const wheel = (...args) => {
    const moved = preview.scroll_wheel(...args);
    const offset = [0, 1].map(axis => preview.scroll_wheel_delta(axis));
    assert.equal(Boolean(moved), offset.some(delta => delta !== 0));
    return offset;
  };
  assert.deepEqual(wheel(0, -120, 0, 0, 3), [0, 56]);
  assert.deepEqual(wheel(0, -120, 0, 1, 3), [56, 0]);
  assert.deepEqual(wheel(120, 0, 0, 0, 3), [-56, 0]);
  assert.deepEqual(wheel(0, -15, 1, 0, 1), [112, 0]);
  assert.deepEqual(wheel(0, 1, 2, 0, 2), [0, -168]);
  assert.deepEqual(wheel(0, 120, 0, 0, 0), [0, 0]);
  assert.deepEqual(wheel(NaN, 120, 0, 0, 3), [0, 0]);

  assert.equal(preview.scroll_geometry(0, 0, 100, 100, 2), 1);
  for (const [x, y] of [[590, 440], [640, 360], [690, 290]]) {
    preview.scroll_content_point(x, y);
  }
  assert.deepEqual([preview.scroll_limit(1, 0), preview.scroll_limit(1, 1)], [-20, 30]);
  wheel(0, -120, 0, 0, 2);
  const position = () => [0, 1].map(axis => preview.scroll_wheel_position(axis));
  assert.equal(preview.scroll_apply_wheel(0, -20), 1);
  assert.deepEqual(position(), [0, 30]);
  assert.equal(preview.scroll_apply_wheel(0, 30), 0);
  assert.deepEqual(position(), [0, 30]);
  wheel(0, 120, 0, 0, 2);
  assert.equal(preview.scroll_apply_wheel(0, 30), 1);
  assert.deepEqual(position(), [0, -20]);

  assert.equal(preview.scroll_geometry(0, 0, 100, 100, 1), 1);
  preview.scroll_content_point(540, 360);
  preview.scroll_content_point(740, 360);
  wheel(120, 0, 0, 0, 1);
  assert.equal(preview.scroll_apply_wheel(0, 0), 1);
  assert.deepEqual(position(), [-50, 0]);

  const spriteBounds = [-35, -18, 83, 125];
  const limits = () => [0, 1].flatMap(axis => [0, 1].map(edge => preview.scroll_limit(axis, edge)));
  assert.equal(preview.scroll_geometry(0, 0, 100, 100, 3), 1);
  preview.sprite_geometry(-40, 20, 1.3, 0.9, 0.3, 1, 1);
  for (const x of [spriteBounds[0], spriteBounds[2]]) {
    for (const y of [spriteBounds[1], spriteBounds[3]]) {
      preview.scroll_content_point(preview.sprite_project(x, y, 0), preview.sprite_project(x, y, 1));
    }
  }
  preview.scroll_content_point(720, 430);
  const previousLimits = limits();
  assert.equal(preview.scroll_geometry(0, 0, 100, 100, 3), 1);
  preview.scroll_content_sprite(...spriteBounds);
  preview.scroll_content_point(720, 430);
  limits().forEach((limit, i) => assert.ok(Math.abs(limit - previousLimits[i]) < 1e-9));
});

test("Tools and Client select the last visible scroll group at overlapping viewports", async () => {
  const preview = await loadPreview();
  const a = {px: 0, py: 0, width: 100, height: 80, x: 0, y: 0, scroll_y: true};
  const b = {...a, px: 25};
  const groups = [["a", a], ["b", b], ["edge", {...a, px: -640}]];
  const viewport = {scale: 1, cx: 640, cy: 360, left: 0, top: 0, width: 1280, height: 720};
  const pick = (x, showB) => {
    const visible = {a: true, b: showB, edge: true};
    const bytes = new TextEncoder().encode(JSON.stringify(groups.map(([name, g]) =>
      [visible[name], g.px, g.py, g.width, g.height])));
    const ptr = preview.preview_layout_buffer(bytes.length);
    assert.notEqual(ptr, 0);
    new Uint8Array(preview.memory.buffer, ptr, bytes.length).set(bytes);
    const toolsName = groups[preview.scroll_pick(x, 360)]?.[0] ?? null;
    const result = JSON.parse(client.render_geometry("wheel", JSON.stringify([
      viewport, {left: 0, top: 0}, x, 360, 0, 120, groups, visible, 0, false, [],
    ])));
    assert.equal(result.ok, true, result.error);
    return [toolsName, result.value?.name ?? null];
  };
  assert.deepEqual(pick(600, true), ["a", "a"]);
  assert.deepEqual(pick(640, true), ["b", "b"]);
  assert.deepEqual(pick(640, false), ["a", "a"]);
  assert.deepEqual(pick(716, true), [null, null]);
  assert.deepEqual(pick(0, true), ["edge", "edge"]);
  assert.deepEqual(pick(-1, true), [null, null]);
  const group = {...a, height: 100};
  assert.equal(preview.scroll_geometry(0, 0, 100, 100, 2), 1);
  preview.scroll_content_point(590, 210);
  preview.scroll_content_point(690, 510);
  assert.equal(preview.scroll_wheel(0, 120, 0, 0, 2), 1);
  assert.equal(preview.scroll_apply_wheel(0, 0), 1);
  const result = JSON.parse(client.render_geometry("wheel", JSON.stringify([
    {...viewport, scale: 0.5}, {left: 0, top: 0}, 640, 360, 0, 120,
    [["a", group]], {a: true}, 0, false, [["a", [1,0,0,1,0,0], [100,300]]],
  ])));
  assert.equal(result.ok, true, result.error);
  assert.equal(result.value.y, -56);
  assert.equal(result.value.y, preview.scroll_wheel_position(1));
});

test("Client and Tools apply scroll group commands atomically", async () => {
  const preview = await loadPreview();
  const view = new client.SceneViewCore();
  const group = {px: 0, py: 0, width: 100, height: 80, scroll_x: true, scroll_y: true, members: []};
  const scene = {
    version: 2, scene: "home",
    assets: {ui: {image: {}, button: {}, window: {}, "toggle button": {}},
      animation: {}, background: {}, bgm: {}, se: {}},
    asset_order: [], critical: [], prefetch: [], scroll_groups: {a: group, b: group, c: group},
  };
  const call = (method, args) => JSON.parse(view.call(method, JSON.stringify(args)));
  const submit = (groups, events) => {
    const bytes = new TextEncoder().encode(JSON.stringify([groups, null, events]));
    const ptr = preview.preview_layout_buffer(bytes.length);
    assert.notEqual(ptr, 0);
    new Uint8Array(preview.memory.buffer, ptr, bytes.length).set(bytes);
    return preview.scroll_apply_commands();
  };
  try {
    assert.equal(call("initialize", [scene]).ok, true);
    const before = call("visibility", []).value.groupVisibility;
    const events = [{type: "hide_scroll_group", group: "a"}, {type: "toggle_scroll_group", group: "c"}];
    assert.equal(submit(before, events), 1);
    assert.equal(call("events", [events]).ok, true);
    const after = before.map(([name, open], index) => {
      const override = preview.scroll_group_override(index);
      return [name, override < 0 ? open : Boolean(override)];
    });
    assert.deepEqual(after, [["a", false], ["b", true], ["c", false]]);
    assert.deepEqual(call("visibility", []).value.groupVisibility, after);
    for (const invalid of [
      null,
      {type: "show_scroll_group", group: "a"},
      [{type: "show_scroll_group", group: "a"}, ...events],
      [{type: "show_scroll_group", group: 3}],
      [{type: "show_existing", group: "a"}],
    ]) {
      assert.equal(submit(after, invalid), 0);
      assert.equal(preview.scroll_group_override(0), -1);
      assert.equal(call("events", [invalid]).ok, false);
      assert.deepEqual(call("visibility", []).value.groupVisibility, after);
    }
    for (const events of [null, {type:"show_scroll_group",group:"a"}]) {
      const invalidButton = structuredClone(scene);
      invalidButton.assets.ui.button.scroll = {px:0,py:0,sx:1,sy:1,rotate:0,events};
      invalidButton.asset_order.push("ui.button.scroll");
      assert.match(call("initialize", [invalidButton]).error, /Invalid button scroll event/);
      assert.deepEqual(call("visibility", []).value.groupVisibility, after);
    }
    const save = runTools("scroll-action-issues", [["a", "b", "c"], [
      ["ui.button.valid", null, {events}],
      ["ui.button.invalid", null, {events:null}],
      ["ui.button.duplicate", null, {events: [...events, events[0]]}],
      ["ui.button.self", "a", {events: [{type: "show_scroll_group", group: "a"}]}],
    ]]);
    assert.equal(save.status, 0, save.stderr);
    assert.deepEqual(JSON.parse(save.stdout), [
      ["ui.button.invalid", "Invalid button scroll events"],
      ["ui.button.duplicate", 'DuplicateGroup("a")'],
      ["ui.button.self", 'SelfReveal("a")'],
    ]);
    const invalidGroup = structuredClone(scene);
    invalidGroup.scroll_groups.a = {...group, scroll_x: 1};
    assert.equal(call("initialize", [invalidGroup]).ok, false);
    invalidGroup.scroll_groups.a = {...group, members: ["ui.image.unknown"]};
    assert.equal(call("initialize", [invalidGroup]).ok, false);
    assert.deepEqual(call("visibility", []).value.groupVisibility, after);
  } finally {
    view.free();
  }
});

test("Tools pastes a clipboard subtree as one shared edit", () => {
  const scene = {version:2, scene:"clipboard", assets:{bgm:{}, se:{}, background:{}, animation:{},
    ui:{image:{}, button:{}, "toggle button":{}, window:{}}}, asset_order:[], critical:[], prefetch:[]};
  const snapshot = structuredClone(scene);
  const pose = {px:5, py:11, sx:1, sy:1, rotate:0};
  snapshot.assets.ui.image.panel = pose;
  snapshot.assets.ui["toggle button"].menu = {...pose, group:"tabs", events:[
    {type:"show_existing", target:"ui.image.panel"},
    {type:"show", asset:{group:"image", name:"inner", layer:1, data:pose, critical:false, prefetch:false}},
  ]};
  snapshot.asset_order = ["ui.toggle button.menu", "ui.image.panel"];
  const request = {document:scene, snapshot, roots:snapshot.asset_order,
    names:{"ui.toggle button.menu":"menu_2", "ui.image.panel":"panel_2", "ui.image.inner":"inner_2"},
    offset:[64,-64]};
  const result = runTools("paste-roots", request);
  assert.equal(result.status, 0, result.stderr);
  const pasted = JSON.parse(result.stdout);
  assert.deepEqual(pasted.asset_order, ["ui.toggle button.menu_2", "ui.image.panel_2"]);
  const menu = pasted.assets.ui["toggle button"].menu_2;
  assert.deepEqual([menu.px, menu.py, menu.group], [69,-53,undefined]);
  assert.equal(menu.events[0].target, "ui.image.panel_2");
  assert.deepEqual([menu.events[1].asset.name, menu.events[1].asset.layer], ["inner_2", 1]);
  const collision = runTools("paste-roots", {...request, document:pasted});
  assert.equal(collision.status, 1);
  assert.match(collision.stderr, /NameCollision/);
});

test("Client and Tools merge root order with nested absolute layers", async () => {
  const preview = await loadPreview();
  const view = new client.SceneViewCore();
  const place = {px: 0, py: 0, sx: 1, sy: 1, rotate: 0};
  const show = (group, name, layer, data) => ({
    type: "show", asset: {group, name, layer, data, critical: false, prefetch: false},
  });
  const inner = show("image", "inner", 0, place);
  const child = show("toggle button", "child", 3, {...place, default: "on", events: [inner]});
  const parent = {...place, default: "on", events: [child]};
  const scene = {
    version: 2, scene: "home",
    assets: {
      ui: {image: {base: place}, button: {}, window: {}, "toggle button": {parent}},
      animation: {}, background: {}, bgm: {}, se: {},
    },
    asset_order: ["ui.image.base", "ui.toggle button.parent"],
    critical: [], prefetch: [],
  };
  const references = [...scene.asset_order, "ui.toggle button.child", "ui.image.inner"];
  const toolsLayout = (events = parent.events, childIndex = 0) => {
    const bytes = new TextEncoder().encode(JSON.stringify([null, events],
      ["type", "asset", "group", "name", "data", "events"]));
    const ptr = preview.preview_layout_buffer(bytes.length);
    assert.notEqual(ptr, 0);
    new Uint8Array(preview.memory.buffer, ptr, bytes.length).set(bytes);
    const length = preview.preview_event_registry();
    assert.ok(length > 0);
    const children = JSON.parse(new TextDecoder().decode(new Uint8Array(preview.memory.buffer, preview.preview_event_registry_bytes(), length)));
    assert.deepEqual(children, [[1,childIndex,references[2]],[2,0,`ui.image.${inner.asset.name}`]]);
    const rows = [[references[0], null, null], [references[1], null, null],
      [children[0][2], children[0][0], child.asset.layer], [children[1][2], children[1][0], inner.asset.layer]];
    const input = new TextEncoder().encode(JSON.stringify(rows));
    const buffer = preview.preview_layout_buffer(input.length);
    assert.notEqual(buffer, 0);
    new Uint8Array(preview.memory.buffer, buffer, input.length).set(input);
    return preview.preview_named_layout_run() === 1
      ? references.map((_, index) => references[preview.preview_layout_at(index)])
      : null;
  };
  const initialize = () => JSON.parse(view.call("initialize", JSON.stringify([scene])));
  try {
    const result = initialize();
    assert.equal(result.ok, true, result.error);
    assert.deepEqual(result.value.order, [references[3], references[0], references[1], references[2]]);
    const saved = runTools("preview-scene-document", scene);
    assert.equal(saved.status, 0, saved.stderr);
    assert.deepEqual(JSON.parse(saved.stdout).layers, result.value.order);
    const withBackdrop = {...scene, assets: {...scene.assets,
      background: {main: {file: "./assets/ui/backdrop.png"}}}};
    const clientBackdrop = JSON.parse(view.call("initialize", JSON.stringify([withBackdrop])));
    assert.equal(clientBackdrop.ok, true, clientBackdrop.error);
    const toolsBackdrop = runTools("preview-scene-document", withBackdrop);
    assert.equal(toolsBackdrop.status, 0, toolsBackdrop.stderr);
    assert.deepEqual(clientBackdrop.value.order, ["background.main", ...result.value.order]);
    assert.deepEqual(JSON.parse(toolsBackdrop.stdout).layers, clientBackdrop.value.order);
    const reserved = {...scene, scene: "scene_index"};
    assert.match(runTools("preview-scene-document", reserved).stderr, /scene version or name mismatch/);
    assert.match(JSON.parse(client.validate_scene(JSON.stringify(reserved), reserved.scene)).error,
      /scene version or name mismatch/);
    const duplicate = JSON.stringify(scene).replace('"base":{', '"base":{ "px":5,');
    assert.match(JSON.parse(client.validate_scene(duplicate, scene.scene)).error, /duplicate JSON key/);
    const duplicatePreview = spawnSync(tools, ["preview-scene-document"], {input: duplicate, encoding: "utf8"});
    assert.equal(duplicatePreview.status, 1);
    assert.match(duplicatePreview.stderr, /duplicate JSON key/);
    assert.deepEqual(toolsLayout(), result.value.order);
    assert.deepEqual(toolsLayout([{type: "hide"}, ...parent.events], 1), result.value.order);

    inner.asset.layer = child.asset.layer;
    assert.equal(initialize().ok, false);
    assert.equal(toolsLayout(), null);
    const draft = references.map((_, index) => references[preview.preview_layout_at(index)]);
    assert.deepEqual(draft, [references[0], references[1], references[3], references[2]]);
    inner.asset.layer = 0;
    inner.asset.name = "base";
    assert.equal(initialize().ok, false);
    assert.equal(toolsLayout(), null);
  } finally {
    view.free();
  }
});

test("Client and Tools agree on single-hit pointer ownership and activation", async () => {
  const preview = await loadPreview();
  const input = new client.SceneInputCore();
  const runtime = new client.SceneRuntimeCore();
  const classify = reference => JSON.parse(runtime.call("activationControl", JSON.stringify([reference])));
  const revision = 7;
  const call = (method, args) => {
    const result = JSON.parse(input.call(method, JSON.stringify(args)));
    assert.equal(result.ok, true, result.error);
    return result.value;
  };
  const previewReference = reference => {
    const bytes = new TextEncoder().encode(reference);
    const ptr = preview.preview_layout_buffer(bytes.length);
    assert.notEqual(ptr, 0);
    new Uint8Array(preview.memory.buffer, ptr, bytes.length).set(bytes);
  };
  let capturedReference = "";
  const pressedKey = currentRevision => {
    const length = preview.preview_pressed_key_len(currentRevision);
    return length ? new TextDecoder().decode(new Uint8Array(
      preview.memory.buffer, preview.preview_pressed_key_data(currentRevision), length)) : null;
  };
  const press = (id, {busy = false, button = 0, toggle = false} = {}) => {
    const reference = toggle ? "ui.toggle button.switch" : "ui.button.play";
    const key = toggle ? "toggle button/switch" : "button/play";
    const accepted = call("available", [busy, button]) && call("press", [id, [reference], false]);
    previewReference(JSON.stringify([key, reference]));
    const captured = preview.preview_input_press(id, button, Number(busy), revision, 0);
    assert.equal(accepted, Boolean(captured), "press acceptance");
    if (captured) capturedReference = key;
    return accepted;
  };
  const release = (id, {busy = false, current = true, inside = true} = {}) => {
    const valid = call("release", [id, busy, current, inside])?.valid ?? false;
    const nextRevision = current ? revision : revision + 1;
    previewReference(inside ? capturedReference : "ui.button.other");
    const activated = preview.preview_input_release(id, nextRevision, Number(busy));
    assert.equal(valid, Boolean(activated), "release activation");
    return valid;
  };

  try {
    for (const kind of ["button", "toggle button"]) {
      assert.deepEqual(classify(`ui.${kind}.main.play`), {ok: true, value: {kind, name: "main.play"}});
    }
    for (const reference of ["ui.image.play", "ui.button.", "ui.toggle button.bad\nname"]) {
      assert.equal(classify(reference).ok, false);
      assert.equal(JSON.parse(input.call("press", JSON.stringify([1, [reference], false]))).ok, false);
      previewReference(JSON.stringify(["button/play", reference]));
      assert.equal(preview.preview_input_press(1, 0, 0, revision, 1), 0);
    }
    previewReference(JSON.stringify(["", ""]));
    assert.equal(preview.preview_input_press(1, 0, 0, revision, 0), 0);
    assert.equal(preview.preview_input_press(1, 0, 0, revision, 1), 1);
    previewReference("");
    assert.equal(preview.preview_input_release(1, revision, 0), 1);
    assert.equal(press(1, {busy: true}), false);
    assert.equal(press(1, {button: 2}), false);
    assert.equal(press(1), true);
    assert.equal(press(2), false);
    assert.equal(pressedKey(revision), "button/play");
    assert.equal(pressedKey(revision + 1), null);
    assert.deepEqual(call("pointer", []), {id:1, ref:"ui.button.play"});
    assert.equal(call("referenceFor", [1]), "ui.button.play");
    assert.equal(call("referenceFor", [2]), null);
    assert.equal(release(2), false);
    assert.equal(release(1), true);
    assert.equal(pressedKey(revision), null);
    assert.equal(call("pointer", []), null);
    assert.equal(release(1), false);

    for (const condition of [{busy: true}, {current: false}, {inside: false}]) {
      assert.equal(press(1, {toggle: true}), true);
      assert.equal(release(1, condition), false);
      assert.equal(release(1), false);
    }

    assert.equal(press(1), true);
    call("cancel", []);
    preview.preview_input_cancel();
    assert.equal(release(1), false);
    assert.equal(press(1, {toggle: true}), true);
    assert.equal(release(1), true);
    assert.equal(press(1), true);
    previewReference("ui.button.other");
    assert.equal(preview.preview_input_move(1, revision), 1);
    assert.equal(pressedKey(revision), null);
    call("move", [1, true, false]);
    assert.equal(release(1), false);

    const child = "toggle button/owner:show:0";
    previewReference(JSON.stringify([child, "ui.button.play"]));
    assert.equal(preview.preview_input_press(1, 0, 0, revision, 0), 1);
    previewReference("button/play");
    assert.equal(preview.preview_input_release(1, revision, 0), 0);

    const animation = "animation/spark";
    previewReference(JSON.stringify([animation, "animation.spark"]));
    assert.equal(preview.preview_input_press(1, 0, 0, revision, 0), 1);
    previewReference(animation);
    assert.equal(preview.preview_input_release(1, revision, 0), 1);
  } finally {
    runtime.free();
    input.free();
  }
});

test("Client and Tools exclude background time from animation playback", async () => {
  const preview = await loadPreview();
  const view = new client.SceneViewCore();
  const reference = "animation.preview";
  const call = (method, args) => {
    const result = JSON.parse(view.call(method, JSON.stringify(args)));
    assert.equal(result.ok, true, result.error);
    return result.value;
  };
  const foreground = (active, now) => {
    call("animationForeground", [active, now]);
    preview.preview_foreground(now, Number(active));
  };
  const check = (now, seconds, frame, first = false) => {
    const sample = first ? {first, seconds, effect: "se.start"} : {first, seconds};
    assert.deepEqual(call("animationTime", [reference, now]), sample);
    // The Tools display frame is elapsed seconds × 60 Hz, rounded down.
    assert.equal(preview.preview_frame(now), frame);
  };
  try {
    call("initialize", [{
      version: 2, scene: "title",
      assets: {
        animation: {preview: {file: "./assets/preview.ExportJson", key: "idle",
          px: 0, py: 0, sx: 1, sy: 1, rotate: 0, se: "start"}},
        se: {start: {file: "./assets/start.hca"}}, bgm: {}, background: {},
        ui: {image: {}, button: {}, "toggle button": {}, window: {}},
      },
      asset_order: [reference], critical: [], prefetch: [],
    }]);
    assert.equal(call("effectReference", [reference]), "se.start");
    assert.equal(call("effectReference", ["start_game"]), null);
    preview.preview_seek(1000, 0);
    check(1000, 0, 0, true);
    check(1249, 0.249, 14);
    foreground(false, 1250);
    check(1500, 0.25, 15);
    foreground(false, 1750);
    foreground(true, 3500);
    check(3500, 0.25, 15);
    foreground(true, 3625);
    check(3750, 0.5, 30);
    preview.preview_seek(4000, 12.5);
    assert.equal(preview.preview_frame(4016), 12.5);
    assert.equal(preview.preview_frame(4017), 13.5);
  } finally {
    view.free();
  }
});

test("Client pose sampling and Tools clip selection agree at loop and hold boundaries", async () => {
  const preview = await loadPreview();
  for (const [frame, duration, start, count] of [
    [0, 1, 0, 1], [1, 30, 1, 11], [11, 30, 1, 11], [12, 30, 12, 11], [23, 30, 23, 7],
  ]) {
    const sheetStart = preview.preview_sheet_start(frame) >>> 0;
    assert.equal(sheetStart, start);
    assert.equal(preview.preview_sheet_count(sheetStart, duration), count);
  }
  const document = {
    armature_data: [{name: "body", bone_data: [{name: "root", display_data: [{name: "root.png"}]}]}],
    animation_data: [{name: "body", mov_data: [{
      name: "move", dr: 8, mov_bone_data: [{name: "root", frame_data: [
        {fi: 0, x: 0, twE: 4, z: 2, color: {r: 0}},
        {fi: 8, x: 8, z: 3, color: {r: 128}},
      ]}],
    }]}],
  };
  const parsed = JSON.parse(client.parse_export_json(new TextEncoder().encode(JSON.stringify(document))));
  assert.equal(parsed.ok, true, parsed.error);
  const [body] = parsed.value.armatures;
  const armature = {ordered: body.bones, order: ["root"]};
  for (const looping of [false, true]) {
    assert.equal(preview.next_clip_index(6, 8, Number(looping)), 7);
    assert.equal(preview.next_clip_index(7, 8, Number(looping)), looping ? 0 : NaN);
    const movement = {...body.movements[0], loop: looping, timelines: Object.fromEntries(body.movements[0].timelines)};
    for (const ticks of [0, 7.25, 8.25, 16.25]) {
      const expected = looping ? Math.floor(ticks) % 8 : Math.min(Math.floor(ticks), 7);
      assert.equal(preview.clip_index(Math.floor(ticks), 8, Number(looping)), expected);
      assert.equal(preview.clip_frame(ticks, 60, 8, Number(looping)), expected);
      const pose = JSON.parse(client.animation("pose", JSON.stringify([armature, movement, ticks / 60])));
      assert.equal(pose.ok, true, pose.error);
      assert.equal(pose.value.draw[0].matrix[4], expected ** 2 / 8);
      assert.equal(pose.value.draw[0].tint[0], (2 * expected ** 2) / 255);
      assert.equal(pose.value.draw[0].z, 2);
      assert.equal(pose.value.finished, !looping && ticks >= 8);
      assert.equal(pose.value.loopCompleted, looping && ticks >= 8);
    }
  }
  const late = 2 ** 32;
  const long = {...body.movements[0], duration: late + 2, loop: false,
    timelines: Object.fromEntries(body.movements[0].timelines)};
  const pose = JSON.parse(client.animation("pose", JSON.stringify([armature, long, (late + 0.25) / 60])));
  assert.equal(pose.ok, true, pose.error);
  assert.equal(pose.value.draw[0].matrix[4], 8);
  assert.equal(pose.value.draw[0].z, 3);
  assert.equal(pose.value.finished, false);

  const fractional = {...long, duration: 7.5, loop: true};
  const wrapped = JSON.parse(client.animation("pose", JSON.stringify([armature, fractional, 10.25 / 60])));
  assert.equal(wrapped.ok, true, wrapped.error);
  assert.equal(wrapped.value.draw[0].matrix[4], 2.5 ** 2 / 8);
  assert.equal(wrapped.value.draw[0].tint[0], (2 * 2.5 ** 2) / 255);
  assert.equal(wrapped.value.draw[0].z, 2);
  assert.equal(wrapped.value.loopCompleted, true);
  const keys = fractional.timelines.root.frames;
  const sample = JSON.parse(client.animation("sample", JSON.stringify([keys, 2.5])));
  assert.equal(sample.ok, true, sample.error);
  assert.deepEqual(sample.value, {
    ...keys[0], x: wrapped.value.draw[0].matrix[4],
    color: [2 * 2.5 ** 2, ...keys[0].color.slice(1)],
  });
});

test("Client imports Armature bones with the shared parent-first order", () => {
  const document = {armature_data: [{name: "actor", bone_data: [
    {name: "child", parent: "parent"},
    {name: "other", dI: 2 ** 32},
    {name: "parent"},
  ]}]};
  const parse = () => JSON.parse(client.parse_export_json(
    new TextEncoder().encode(JSON.stringify(document)),
  ));
  const result = parse();
  assert.equal(result.ok, true, result.error);
  const armature = result.value.armatures[0];
  assert.deepEqual(armature.bones.map(bone => bone.name), ["child", "other", "parent"]);
  assert.deepEqual(armature.order, [2, 0, 1]);
  assert.equal(armature.bones[1].dI, 2 ** 32);
  const frames = [{fi:5.75,x:57},{fi:1,x:10},{fi:3,x:30}];
  document.animation_data = [{name:"actor", mov_data:[{name:"walk", dr:0,
    mov_bone_data:[{name:"child", frame_data:frames}]}]}];
  const movement = parse().value.armatures[0].movements[0];
  const native = runTools("animation-movement-layouts", [[0,[frames.map(frame => frame.fi)]]]);
  assert.equal(native.status, 0, native.stderr);
  const [[duration, [order]]] = JSON.parse(native.stdout);
  assert.equal(movement.duration, duration);
  assert.deepEqual(movement.timelines[0][1].frames.map(({fi,x}) => [fi,x]),
    order.map(index => [frames[index].fi,frames[index].x]));
  document.armature_data[0].bone_data[0].parent = "missing";
  assert.match(parse().error, /Unknown bone parent/);
});

test("Client animation geometry applies the shared pivot and visible UV extent", () => {
  const inputs = [0, 0.25, 1].map(fraction => [[2, 0, 0, -1, 10, 20], 20, 10, 0.25, 0.75, fraction]);
  const result = JSON.parse(client.animation_assets("geometryBatch", JSON.stringify([inputs])));
  assert.equal(result.ok, true, result.error);
  assert.deepEqual(result.value, [0, 0.25, 1].map(u1 => ({
    matrix: [2, 0, 0, -1, 20, 22.5],
    geometry: {width: 20, height: 10, patches: [
      {x: 0, y: 0, width: 20, height: 10, u0: 0, v0: 0, u1, v1: 1},
    ]},
  })));
  const native = runTools("animation-sprite-bounds", [
    [[2, 0, 0, -1, 10, 20], [20, 10], [0.25, 0.75]],
    [[1, 0, 0, 1, 34, 29], [4, 6], [0.5, 0.5]],
  ]);
  assert.equal(native.status, 0, native.stderr);
  assert.deepEqual(JSON.parse(native.stdout), [0, 17.5, 40, 32]);
});

test("Client Widget imports use shared node bindings without changing authored node indices", () => {
  const root = {
    designWidth: 300, designHeight: 100,
    widgetTree: {classname: "Panel", children: [
      {classname: "ImageView", options: {name: "first", texture: "first.png", ZOrder: 2}},
      {classname: "LoadingBar", options: {name: "second", actiontag: 12, texture: "second.png", ZOrder: 1, percent: 25}},
    ]},
    animation: {actionlist: [{name: "fill", loop: "True", unittime: 0.125, actionnodelist: [
      {ActionTag: 12, actionframelist: [{frameid: 2, positionx: 5}, {frameid: 0, visible: "False"}]},
      {name: "first", actionframelist: [
        {frameid: 1, tweenType: 7, positiony: 4, visible: "1", scaley: 1.25, rotation: -12.5, opacity: 63},
      ]},
    ]}]},
  };
  const result = JSON.parse(client.animation("parseWidgets", JSON.stringify([root])));
  assert.equal(result.ok, true, result.error);
  const {nodes, actions, width, height} = result.value;
  assert.deepEqual([width, height], [300, 100]);
  assert.deepEqual(nodes[0].children, [2, 1]);
  assert.deepEqual(nodes.slice(1).map(({image}) => image), ["first.png", "second.png"]);
  assert.equal(nodes[2].percent, 25);
  assert.deepEqual(actions, [["fill", {duration: 3, unit: 0.125, loop: true, tracks: [[2, [
    {frameid: 0, tweenType: 0, visible: false}, {frameid: 2, tweenType: 0, positionx: 5},
  ]], [1, [{frameid: 1, tweenType: 7, positiony: 4, visible: true, scaley: 1.25, rotation: -12.5, opacity: 63}]]]}]]);
  root.animation.actionlist[0].actionnodelist[0].actionframelist.push({frameid: 2});
  const invalid = JSON.parse(client.animation("parseWidgets", JSON.stringify([root])));
  assert.equal(invalid.ok, false);
  assert.match(invalid.error, /Invalid widget keyframe/);
});

test("Tools resolves only exact registered attached sound names", async () => {
  const preview = await loadPreview();
  const encoder = new TextEncoder();
  for (const [entry, expected] of [[{}, -1], [{se: "tap"}, 1], [{se: "Tap"}, -2], [{se: null}, -2]]) {
    const input = encoder.encode(JSON.stringify([entry, ["confirm", "tap"]]));
    const buffer = preview.preview_layout_buffer(input.length);
    assert.notEqual(buffer, 0);
    new Uint8Array(preview.memory.buffer, buffer, input.length).set(input);
    assert.equal(preview.preview_attached_effect(), expected);
  }
});

test("Client and Tools agree on SE gain and reservation capacity", async () => {
  const preview = await loadPreview();
  const mixer = new client.AudioMixerCore();
  const call = (method, ...args) => {
    const result = JSON.parse(mixer.call(method, JSON.stringify(args)));
    assert.equal(result.ok, true, result.error);
    return result.value;
  };
  try {
    for (const [percent, gain] of [[0, 0], [37, 0.37], [100, 1]]) {
      assert.equal(call("volumePercent", "se", percent), gain);
      assert.equal(preview.audio_gain(percent), gain);
    }
    const reserve = (index, expected) => {
      const name = `効果音-${index}`;
      const request = call("begin", "se", name, true);
      const bytes = new TextEncoder().encode(name);
      const ptr = preview.preview_layout_buffer(bytes.length);
      assert.notEqual(ptr, 0);
      new Uint8Array(preview.memory.buffer, ptr, bytes.length).set(bytes);
      const slot = preview.reserve_effect();
      assert.equal(request.id !== undefined, expected);
      assert.equal(slot !== 0, expected);
      if (expected) assert.equal(request.volume, 1);
      else assert.equal(request.dropped, true);
      return [request.id, slot];
    };
    const slots = Array.from({length: 5}, (_, index) => reserve(index, true));
    reserve(5, false);
    assert.equal(call("effectReady", slots[0][0]), true);
    assert.equal(call("effectReady", slots[0][0]), false);
    assert.equal(preview.start_effect(slots[0][1]), 1);
    assert.equal(preview.start_effect(slots[0][1]), 0);

    const [id, slot] = slots[2];
    call("stop", id);
    preview.release_effect(slot);
    assert.equal(call("effectReady", id), false);
    assert.equal(preview.start_effect(slot), 0);
    reserve(6, true);
    // A delayed duplicate completion cannot release the replacement slot.
    call("stop", id);
    preview.release_effect(slot);
    reserve(7, false);
    call("transition", null, false);
    assert.equal(call("effectReady", slots[1][0]), false);
    preview.clear_effects();
    assert.equal(preview.start_effect(slots[0][1]), 0);
    reserve(8, true);
  } finally {
    preview.clear_effects();
    mixer.free();
  }
});

test("Client and Tools agree on BGM selection and track retention", async () => {
  const preview = await loadPreview();
  for (const [names, requested, expected] of [
    [[], null, null], [["theme"], null, "theme"], [["menu", "theme"], null, null],
    [["menu", "theme"], "theme", "theme"], [["menu"], "unknown", undefined],
  ]) {
    const registry = Object.fromEntries(names.map(name => [name, {}]));
    const result = JSON.parse(client.select_scene_bgm(JSON.stringify(registry), requested ?? undefined));
    const native = runTools("select-bgm", {names, name: requested});
    const bytes = new TextEncoder().encode(JSON.stringify([names, requested]));
    const ptr = preview.preview_layout_buffer(bytes.length);
    assert.notEqual(ptr, 0);
    new Uint8Array(preview.memory.buffer, ptr, bytes.length).set(bytes);
    const selected = preview.preview_bgm_select();
    if (expected === undefined) {
      assert.equal(result.ok, false);
      assert.equal(native.status, 1);
      assert.equal(selected, -2);
    } else {
      assert.equal(result.ok, true, result.error);
      assert.equal(native.status, 0, native.stderr);
      assert.equal(result.value, expected === null ? null : `bgm.${expected}`);
      const index = expected === null ? null : names.indexOf(expected);
      assert.equal(JSON.parse(native.stdout), index);
      assert.equal(selected, index ?? -1);
    }
  }
  const playing = "ab".repeat(32);
  const preparePreview = (hash, reset = false) => {
    const bytes = new TextEncoder().encode(hash);
    const ptr = preview.preview_layout_buffer(bytes.length);
    assert.notEqual(ptr, 0);
    new Uint8Array(preview.memory.buffer, ptr, bytes.length).set(bytes);
    return preview.prepare_preview_bgm(Number(reset));
  };
  assert.equal(preview.finish_preview_bgm(preparePreview(playing)), 2);
  const cancelled = preparePreview("cd".repeat(32));
  preview.cancel_preview_bgm(cancelled);
  assert.equal(preview.finish_preview_bgm(cancelled), 0);
  const retained = preparePreview(playing.toUpperCase());
  assert.equal(preview.retain_preview_bgm(retained), 1);
  assert.equal(preview.finish_preview_bgm(retained), 0);
  const restart = preparePreview(playing, true);
  assert.equal(preview.retain_preview_bgm(restart), 0);
  assert.equal(preview.finish_preview_bgm(restart), 2);
  const stale = preparePreview("cd".repeat(32));
  const current = preparePreview("ef".repeat(32));
  preview.cancel_preview_bgm(stale);
  assert.equal(preview.retain_preview_bgm(stale), 0);
  assert.equal(preview.retain_preview_bgm(current), 0);
  assert.equal(preview.finish_preview_bgm(stale), 0);
  assert.equal(preview.finish_preview_bgm(current), 2);
  preview.stop_preview_bgm();
  assert.equal(preview.finish_preview_bgm(preparePreview("ef".repeat(32))), 2);
  const uppercase = runTools("retain-bgm", {playing, candidate: playing.toUpperCase()});
  assert.equal(uppercase.status, 0, uppercase.stderr);
  assert.equal(JSON.parse(uppercase.stdout), true);
  for (const [candidate, retained] of [[playing, true], ["cd".repeat(32), false]]) {
    const native = runTools("retain-bgm", {playing, candidate});
    assert.equal(native.status, 0, native.stderr);
    assert.equal(JSON.parse(native.stdout), retained);
    const mixer = new client.AudioMixerCore();
    const call = (method, ...args) => {
      const result = JSON.parse(mixer.call(method, JSON.stringify(args)));
      assert.equal(result.ok, true, result.error);
      return result.value;
    };
    try {
      const {id} = call("begin", "bgm", playing, true);
      call("volumePercent", "bgm", 25);
      assert.deepEqual(call("transition", candidate, false), retained ? [] : [id]);
      assert.equal(call("begin", "bgm", candidate, true).duplicate === true, retained);
    } finally {
      mixer.free();
    }
  }
});

test("Client and Tools agree on attached text field validation", async () => {
  const preview = await loadPreview();
  const label = {
    text: "日本語\n😀", offset_x: -12, offset_y: 10, font: "./assets/font/ui.TTC",
    font_size: 24, color: "#ff9933aa",
  };
  const image = {px: 0, py: 0, sx: 1, sy: 1, rotate: 0, texts: [label]};
  const scene = {
    version: 2, scene: "home",
    assets: {ui: {image: {base: image}, button: {}, window: {}, "toggle button": {}},
      animation: {}, background: {}, bgm: {}, se: {}},
    asset_order: ["ui.image.base"], critical: [], prefetch: [],
  };
  const cases = [[{}, 0], [{extra: true}, 1], [{color: undefined}, 1], [{text: "   "}, 2],
    [{offset_x: 1_000_001}, 3], [{font_size: 513}, 4],
    [{font: "./assets/../ui.ttf"}, 5], [{font: "./assets/.scene_generated/ui.ttf"}, 5],
    [{font: "./assets/font/ui%20.ttf"}, 5], [{color: "#ffffff"}, 6]];
  const native = runTools("validate-text-labels", cases.map(([fields]) => ({...label, ...fields})));
  assert.equal(native.status, 0, native.stderr);
  const styles = JSON.parse(native.stdout).map(({raster_key: rasterKey, ...style}) => {
    if (rasterKey !== undefined) {
      assert.equal(style.code, 0);
      assert.deepEqual(rasterKey, [label.text, label.font, label.font_size, [255, 153, 51, 170]]);
    }
    return style;
  });
  assert.deepEqual(styles, cases.map(([, code]) =>
    code === 0 ? {code, spacing: 4, rgba: [255, 153, 51, 170], font_path: "assets/font/ui.TTC",
      font_face: 0, font_max_bytes: 32 * 1024 * 1024} : {code}));
  for (const [fields, code] of cases) {
    const text = {...label, ...fields};
    image.texts = [text];
    const result = JSON.parse(client.validate_scene(JSON.stringify(scene), scene.scene));
    assert.equal(result.ok, code === 0, JSON.stringify(fields) + ": " + (result.error ?? ""));
    const bytes = new TextEncoder().encode(JSON.stringify(text));
    const ptr = preview.preview_layout_buffer(bytes.length);
    assert.notEqual(ptr, 0);
    new Uint8Array(preview.memory.buffer, ptr, bytes.length).set(bytes);
    assert.equal(preview.preview_text_validate(), code);
  }
});

test("Tools reports Client-incompatible Scene routes in validation and preview", async () => {
  const preview = await loadPreview();
  const state = {file: "./assets/ui/button.png", uv: {u0: 0, v0: 0, u1: 1, v1: 1}};
  const button = {px: 0, py: 0, sx: 1, sy: 1, rotate: 0, state: {idle: state, "on push": state}};
  const scene = {
    version: 2, scene: "home",
    assets: {ui: {image: {}, button: {start: button}, window: {}, "toggle button": {}},
      animation: {}, background: {}, bgm: {}, se: {}},
    asset_order: ["ui.button.start"], critical: [], prefetch: [],
  };
  const verify = (transition, expected, previewCode) => {
    button.transition = transition;
    const result = runTools("scene-load-checks", scene);
    assert.equal(result.status, 0, result.stderr);
    const {resources, transition_issue: issue} = JSON.parse(result.stdout);
    assert.ok(resources.some(resource => resource.path === "ui/button.png"));
    assert.deepEqual(issue, expected);
    const authored = runTools("validate-transition-bindings", [transition]);
    assert.equal(authored.status, 0, authored.stderr);
    assert.equal(JSON.parse(authored.stdout)[0] === null, expected === null);
    if (!expected) {
      const saved = runTools("preview-scene-document", scene);
      assert.equal(saved.status, 0, saved.stderr);
      assert.deepEqual(JSON.parse(saved.stdout).diagnostics, {Ok: JSON.parse(result.stdout)});
    }
    const validation = JSON.parse(client.validate_scene(JSON.stringify(scene), scene.scene));
    assert.equal(validation.ok, expected === null, validation.error);
    const resolution = JSON.parse(client.resolve_transition(JSON.stringify(transition), '{"Available":true}'));
    assert.equal(resolution.ok, expected === null, resolution.error);
    if (resolution.ok) assert.equal(resolution.value, "another_scene");
    const bytes = new TextEncoder().encode(JSON.stringify(transition));
    const ptr = preview.preview_layout_buffer(bytes.length);
    assert.notEqual(ptr, 0);
    new Uint8Array(preview.memory.buffer, ptr, bytes.length).set(bytes);
    assert.equal(preview.preview_transition_validate(), previewCode);
    const request = new TextEncoder().encode(JSON.stringify([transition, "Available"]));
    const requestPtr = preview.preview_layout_buffer(request.length);
    assert.notEqual(requestPtr, 0);
    new Uint8Array(preview.memory.buffer, requestPtr, request.length).set(request);
    const length = preview.preview_transition_resolve();
    if (previewCode !== 0) {
      assert.equal(length, -previewCode);
    } else {
      assert.ok(length > 0);
      const destination = preview.preview_transition_destination();
      assert.equal(new TextDecoder().decode(new Uint8Array(preview.memory.buffer, destination, length)),
        resolution.value);
    }
  };
  verify({mode: "normal", scene: "another_scene"}, null, 0);
  verify({mode: "normal", scene: "another_scene", extra: true}, {
    reference: "ui.button.start", reason: "Shape",
  }, 1);
  verify({mode: "normal", scene: "a".repeat(121)}, {reference: "ui.button.start", reason: "Scene"}, 2);
  const route = {scene: "another_scene", condition: "Available"};
  const ordered = {mode: "conditional", routes: [route, {scene: "later_scene", condition: "Later"}]};
  verify(ordered, null, 0);
  for (const [answers, expected] of [[[true], "another_scene"], [[false, true], "later_scene"], [[false, false], null]]) {
    const evaluation = new client.SceneRouteEvaluation(JSON.stringify(ordered));
    try {
      assert.equal(evaluation.submit(route.condition, true), false);
      for (const [index, answer] of answers.entries()) {
        const {condition} = ordered.routes[index];
        assert.deepEqual(JSON.parse(evaluation.step()).value, {condition});
        assert.equal(evaluation.submit(index === 0 ? "Later" : "Available", !answer), false);
        assert.deepEqual(JSON.parse(evaluation.step()).value, {condition});
        assert.equal(evaluation.submit(condition, answer), true);
        assert.equal(evaluation.submit(condition, !answer), false);
      }
      assert.equal(JSON.parse(evaluation.step()).value, expected);
      assert.equal(evaluation.submit("Later", true), false);
      assert.equal(JSON.parse(evaluation.step()).value, expected);
    } finally {
      evaluation.free();
    }
  }
  verify({mode: "conditional", routes: [route, route]}, {
    reference: "ui.button.start", reason: 'Routes(DuplicateCondition("Available"))',
  }, 3);
  const conditional = JSON.stringify({mode: "conditional", routes: [route]});
  assert.equal(JSON.parse(client.resolve_transition(conditional, '{"Available":false}')).value, null);
  assert.match(JSON.parse(client.resolve_transition(conditional, '{}')).error, /unbound condition: Available/);
  const duplicateRoute = '{"mode":"normal","scene":"a","scene":"b"}';
  assert.equal(JSON.parse(client.resolve_transition(duplicateRoute, '{}')).ok, false);
  const writePreviewJson = raw => {
    const bytes = new TextEncoder().encode(raw);
    const ptr = preview.preview_layout_buffer(bytes.length);
    assert.notEqual(ptr, 0);
    new Uint8Array(preview.memory.buffer, ptr, bytes.length).set(bytes);
  };
  writePreviewJson(duplicateRoute);
  assert.equal(preview.preview_transition_validate(), 1);
  writePreviewJson(`[${duplicateRoute},null]`);
  assert.equal(preview.preview_transition_resolve(), -1);
  for (const [name, valid] of [["test_2", true], ["a".repeat(120), true],
    ["a".repeat(121), false], ["scene_index", false], ["Scene", false], ["scene\n", false]]) {
    writePreviewJson(name);
    assert.equal(Boolean(preview.preview_scene_name_valid()), valid);
    const routeForName = JSON.stringify({mode: "normal", scene: name});
    assert.equal(JSON.parse(client.resolve_transition(routeForName, "{}")).ok, valid);
  }
  const runtime = new client.SceneRuntimeCore();
  try {
    const validateEditor = routes => {
      writePreviewJson(JSON.stringify({mode:"conditional",routes}));
      return [preview.preview_transition_validate(), preview.preview_transition_issue_row()];
    };
    for (const [name, valid] of [["Ready_", true], ["A".repeat(128), true],
      ["A".repeat(129), false], ["Ready2", false], ["", false], ["Bad\nName", false]]) {
      const binding = JSON.parse(runtime.call("condition", JSON.stringify([name, true])));
      assert.equal(binding.ok, valid);
      assert.deepEqual(validateEditor([{scene:"another_scene",condition:name}]), valid ? [0,0] : [3,1]);
      button.transition = {mode: "conditional", routes: [{scene: "another_scene", condition: name}]};
      const result = runTools("scene-load-checks", scene);
      assert.equal(result.status, 0, result.stderr);
      assert.equal(JSON.parse(result.stdout).transition_issue === null, valid);
    }
    assert.deepEqual(validateEditor(["Ready", "Later", "Ready"].map(condition=>({scene:"another_scene",condition}))), [3,-3]);
    assert.deepEqual(validateEditor([{scene:"another_scene",condition:"Ready"},{scene:"Scene",condition:"Later"}]), [2,2]);
    assert.deepEqual(validateEditor([]), [4,0]);
    assert.deepEqual(validateEditor(Array.from({length:65},()=>({scene:"another_scene",condition:"Ready"}))), [4,0]);
    assert.deepEqual(validateEditor([{scene:"another_scene",condition:"Ready"}]), [0,0]);
    assert.equal(JSON.parse(runtime.call("condition", '["Ready_",false]')).ok, false);
  } finally {
    runtime.free();
  }
});

test("Tools resource checks preserve Client critical and prefetch priorities", () => {
  const place = {px: 0, py: 0, sx: 1, sy: 1, rotate: 0};
  const image = file => ({...place, file: `./assets/ui/${file}.png`});
  const state = {...image("toggle"), uv: {u0: 0, v0: 0, u1: 1, v1: 1}};
  const show = (name, layer, file, prefetch) => ({
    type: "show", asset: {group: "image", name, layer, data: image(file), critical: false, prefetch},
  });
  const scene = {
    version: 2, scene: "home",
    assets: {
      ui: {image: {base: image("shared")}, button: {}, window: {}, "toggle button": {
        owner: {...place, default: "off", state: {off: state, on: state}, events: [
          show("shared", 2, "shared", true), show("warm", 3, "ahead_of_required", true),
          show("deferred", 4, "deferred", false),
        ]},
      }},
      animation: {}, background: {}, bgm: {}, se: {},
    },
    asset_order: ["ui.image.base", "ui.toggle button.owner"], critical: ["ui.image.base"], prefetch: [],
  };
  const view = new client.SceneViewCore();
  const call = (method, args) => {
    const result = JSON.parse(view.call(method, JSON.stringify(args)));
    assert.equal(result.ok, true, result.error);
    return result.value;
  };
  try {
    call("initialize", [scene]);
    const entry = call("loadPlan", [scene, null, false, false]);
    const visible = call("loadPlan", [scene, null, false, true]);
    assert.deepEqual(entry.required, ["ui.image.base"]);
    assert.deepEqual(entry.models, ["ui.image.base", "ui.image.shared", "ui.image.warm"]);
    assert.deepEqual(visible.required, scene.asset_order);

    const native = runTools("scene-load-checks", scene);
    assert.equal(native.status, 0, native.stderr);
    const {resources} = JSON.parse(native.stdout);
    assert.deepEqual(resources, [
      {path: "ui/shared.png", required: true, references: ["ui.image.base", "ui.image.shared"],
        prefetch_references: ["ui.image.shared"]},
      {path: "ui/toggle.png", required: true, references: ["ui.toggle button.owner"]},
      {path: "ui/ahead_of_required.png", required: false, references: ["ui.image.warm"]},
    ]);
    const readiness = visible.required.map(reference => [reference, resources
      .filter(resource => resource.required && resource.references.includes(reference))
      .map(resource => `./assets/${resource.path}`)]);
    assert.deepEqual(call("loadPlan", [scene, null, false, true, readiness.slice(0, 1)]),
      {ready: false, missing: "ui.toggle button.owner"});
    assert.deepEqual(call("loadPlan", [scene, null, false, true, readiness]),
      {ready: true, missing: null});
    const invalidReadiness = [[visible.required[0], ["./assets/ui/shared.txt"]], ...readiness.slice(1)];
    const invalid = JSON.parse(view.call("loadPlan", JSON.stringify([scene, null, false, true, invalidReadiness])));
    assert.deepEqual(invalid, {ok:false, error:"Invalid Scene readiness file"});
  } finally {
    view.free();
  }
});

test("Tools plans the automatically selected BGM without suppressing visual checks", () => {
  const scene = {
    version: 2, scene: "home",
    assets: {
      ui: {image: {panel: {file: "./assets/panel.png"}}, button: {}, window: {}, "toggle button": {}},
      animation: {}, background: {}, bgm: {main: {file: "./assets/main.hca"}}, se: {},
    },
    asset_order: ["ui.image.panel"], critical: ["ui.image.panel"], prefetch: [],
  };
  const resources = () => {
    const native = runTools("scene-load-checks", scene);
    assert.equal(native.status, 0, native.stderr);
    const diagnostics = JSON.parse(native.stdout);
    assert.deepEqual(diagnostics.dependency_issues, []);
    return diagnostics.resources.map(({path, required}) => [path, required]);
  };
  assert.deepEqual(resources(), [["main.hca", true], ["panel.png", true]]);
  scene.assets.bgm.alternate = {file: "./assets/alternate.hca"};
  assert.deepEqual(resources(), [["panel.png", true]]);
});

test("Tools reports discovered required dependencies and pending prefetch files", () => {
  const place = {px: 0, py: 0, sx: 1, sy: 1, rotate: 0};
  const atlas = {...place, source: {type: "plist_sprite", plist: "./assets/ui/panel.plist", sprite: "main"}};
  const scene = {
    version: 2, scene: "home",
    assets: {animation: {}, background: {}, bgm: {}, se: {}, ui: {
      image: {panel: atlas}, button: {}, window: {}, "toggle button": {
        menu: {...place, default: "off", state: {off: atlas, on: atlas}, events: [{type: "show", asset: {
          name: "preview", group: "image", layer: 2, prefetch: true, critical: false,
          data: {...place, file: "./assets/ui/preview.png"},
        }}]},
      },
    }},
    asset_order: ["ui.image.panel", "ui.toggle button.menu"], critical: ["ui.image.panel"], prefetch: [],
  };
  function inspect(texture) {
    const files = {
      "ui/panel.plist": {ready: true, dependencies: ["ui/panel.png"]},
      "ui/panel.png": {ready: texture, dependencies: []},
    };
    const result = runTools("scene-load-results", {document: scene, files});
    assert.equal(result.status, 0, result.stderr);
    return JSON.parse(result.stdout);
  }
  assert.deepEqual(inspect(false), {critical_ready: false, resources: [
    {path: "ui/panel.plist", required: true, readiness: "ready"},
    {path: "ui/panel.png", required: true, readiness: "failed"},
    {path: "ui/preview.png", required: false, readiness: "pending"},
  ]});
  assert.equal(inspect(true).critical_ready, true);
});

test("Client and Tools agree on exclusive toggle state and dependent visibility", async () => {
  const preview = await loadPreview();
  const view = new client.SceneViewCore();
  const place = {px: 0, py: 0, sx: 1, sy: 1, rotate: 0};
  const [a, b, panel, child, mask] = [
    "ui.toggle button.a", "ui.toggle button.b", "ui.image.panel", "ui.image.child", "ui.toggle button.mask",
  ];
  const references = [a, b, panel, child, mask];
  const scene = {
    version: 2, scene: "home",
    assets: {
      ui: {image: {panel: place}, button: {}, window: {}, "toggle button": {
        a: {...place, default: "on", group: "choice", events: [{type: "show_existing", target: panel}]},
        b: {...place, default: "off", group: "choice", events: [
          {type: "show", asset: {group: "image", name: "child", layer: 3,
            data: place, critical: false, prefetch: false}},
        ]},
        mask: {...place, default: "off", events: [{type: "hide", target: panel}]},
      }},
      animation: {}, background: {}, bgm: {}, se: {},
    },
    asset_order: [a, b, panel, mask], critical: [], prefetch: [],
    scroll_groups: {
      list: {px: 0, py: 0, width: 100, height: 80, scroll_x: true, scroll_y: true, members: [child]},
    },
  };
  const call = (method, args) => {
    const result = JSON.parse(view.call(method, JSON.stringify(args)));
    assert.equal(result.ok, true, result.error);
    return result.value;
  };
  try {
    call("initialize", [scene]);
    preview.toggle_start();
    preview.toggle_member(1);
    preview.toggle_member(0);
    const events = new Map([[a, [{type:"show_existing", target:panel}]], [mask, [{type:"hide", target:panel}]]]);
    let masked = false;
    for (const [selected, expected] of [[null, panel], [4, null], [4, panel], [1, child], [1, child], [0, panel]]) {
      if (selected === 4) {
        call("toggle", [mask]);
        masked = !masked;
      } else if (selected !== null) {
        call("toggle", [references[selected]]);
        assert.equal(preview.toggle_propose(selected, 1), 1);
      }
      const on = [0, 1].map(index => preview.toggle_value(index));
      assert.deepEqual(on.map(Boolean), [a, b].map(ref => call("sprite", [ref, null]).key === "on"));
      const entries = references.map((reference, index) => [reference, index === 3 ? 1 : null,
        index < 2 || reference === mask, false, reference === mask ? masked : Boolean(on[index]),
        events.get(reference) ?? []]);
      const groups = [["list", null, [child]]];
      const bytes = new TextEncoder().encode(JSON.stringify([entries, groups]));
      const ptr = preview.preview_layout_buffer(bytes.length);
      assert.notEqual(ptr, 0);
      new Uint8Array(preview.memory.buffer, ptr, bytes.length).set(bytes);
      assert.equal(preview.reach_run(), 1);
      const clientVisible = new Map(call("visibility", []).visible);
      const visible = references.filter(ref => clientVisible.get(ref));
      assert.deepEqual(visible, expected === null ? [a, b, mask] : [a, b, expected, mask]);
      assert.deepEqual(Array.from({length:preview.reach_draw_count()},
        (_, index) => references[preview.reach_draw_at(index)]), visible);
      const clientModels = new Map(call("snapshot", []).models);
      assert.deepEqual(references.map((reference, index) => groups[preview.reach_group(index)]?.[0]),
        references.map(reference => clientModels.get(reference).group));
    }
    const draft = new TextEncoder().encode(JSON.stringify([
      references.map(reference => [reference, null, false, false, false, []]),
      [["first", null, [child]], ["second", null, [child]]],
    ]));
    const draftPtr = preview.preview_layout_buffer(draft.length);
    assert.notEqual(draftPtr, 0);
    new Uint8Array(preview.memory.buffer, draftPtr, draft.length).set(draft);
    assert.equal(preview.reach_run(), 1);
    assert.equal(preview.reach_group(3), 0);
    preview.toggle_start();
    preview.toggle_member(0);
    assert.equal(preview.toggle_propose(0, 1), 1);
    assert.equal(preview.toggle_value(0), 1);
    assert.equal(preview.toggle_propose(-1, 1), 1);
    assert.equal(preview.toggle_value(0), 0);
  } finally {
    view.free();
  }
});

test("confirmed button visibility overrides an on and off toggle in both consumers", async () => {
  const preview = await loadPreview();
  const view = new client.SceneViewCore();
  const [panel, owner, hide, show] = ["ui.image.panel", "ui.toggle button.owner",
    "ui.button.hide", "ui.button.show"];
  const names = [panel, owner, hide, show];
  const commands = type => [{type, group:"list"}];
  const showCommands = commands("show_scroll_group");
  const hideCommands = commands("hide_scroll_group");
  const placement = {px:0,py:0,sx:1,sy:1,rotate:0};
  const image = {file:"./assets/ui/panel.png",uv:{u0:0,v0:0,u1:1,v1:1}};
  const button = {...placement,state:{idle:image,"on push":image}};
  const scene = {version:2, scene:"home", asset_order:names, critical:[], prefetch:[],
    assets:{bgm:{}, se:{}, background:{}, animation:{}, ui:{image:{panel:{...placement,...image}}, window:{},
      button:{hide:{...button,events:hideCommands}, show:{...button,events:showCommands}},
      "toggle button":{owner:{...placement,default:"on",state:{off:image,on:image},events:showCommands}}}},
    scroll_groups:{list:{px:0,py:0,width:100,height:80,scroll_x:true,scroll_y:false,members:[panel]}}};
  const call = (method, args) => {
    const result = JSON.parse(view.call(method, JSON.stringify(args)));
    assert.equal(result.ok, true, result.error);
    return result.value;
  };
  const write = value => {
    const input = new TextEncoder().encode(JSON.stringify(value));
    const ptr = preview.preview_layout_buffer(input.length);
    assert.notEqual(ptr, 0);
    new Uint8Array(preview.memory.buffer, ptr, input.length).set(input);
  };
  let latched = null;
  let on = true;
  let open = true;
  try {
    call("initialize", [scene]);
    for (const [action, expected] of [[null,true], [hide,false], [owner,false], [owner,false],
      [show,true], [owner,true]]) {
      if (action === owner) {
        call("toggle", [owner]);
        on = !on;
      } else if (action !== null) {
        call("buttonEvents", [action]);
        write([[["list", open]], null, action === show ? showCommands : hideCommands]);
        assert.equal(preview.scroll_apply_commands(), 1);
        latched = Boolean(preview.scroll_group_override(0));
      }
      write([[[panel,null,false,false,false,[]], [owner,null,true,false,on,showCommands],
        [hide,null,false,true,false,hideCommands], [show,null,false,true,false,showCommands]],
        [["list",latched,[panel]]]]);
      assert.equal(preview.reach_run(), 1);
      const clientVisibility = call("visibility", []);
      open = Boolean(preview.reach_open(0));
      assert.equal(open, expected);
      const drawOrder = Array.from({length:preview.reach_draw_count()},
        (_, index) => preview.reach_draw_at(index));
      assert.equal(drawOrder.includes(0), expected);
      assert.equal(new Map(clientVisibility.groupVisibility).get("list"), expected);
      assert.equal(new Map(clientVisibility.visible).get(panel), expected);
    }
    scene.assets.ui["toggle button"].owner.events = [];
    scene.assets.ui.image.panel.file = "./assets/ui/gated-panel.png";
    const initialDiagnostics = runTools("scene-load-checks", scene);
    assert.equal(initialDiagnostics.status, 0, initialDiagnostics.stderr);
    assert.ok(!JSON.parse(initialDiagnostics.stdout).resources.some(resource =>
      resource.path === "ui/gated-panel.png"));
    call("initialize", [scene]);
    for (const opened of [false, true]) {
      if (opened) call("buttonEvents", [show]);
      write([[[panel,null,false,false,false,[]], [owner,null,true,false,true,[]],
        [hide,null,false,true,false,hideCommands], [show,null,false,true,false,showCommands]],
        [["list",opened ? true : null,[panel]]]]);
      assert.equal(preview.reach_run(), 1);
      assert.equal(Boolean(preview.reach_open(0)), opened);
      assert.equal(new Map(call("visibility", []).groupVisibility).get("list"), opened);
      assert.equal(call("loadPlan", [scene, null, false, true]).required.includes(panel), opened);
    }
    const toggleCommands = commands("toggle_scroll_group");
    scene.assets.ui.button.show.events = toggleCommands;
    call("initialize", [scene]);
    for (const [latched, expected] of [[null, false], [true, true], [false, false]]) {
      if (latched !== null) call("buttonEvents", [show]);
      write([[[panel,null,false,false,false,[]], [owner,null,true,false,true,[]],
        [hide,null,false,true,false,hideCommands], [show,null,false,true,false,toggleCommands]],
        [["list",latched,[panel]]]]);
      assert.equal(preview.reach_run(), 1);
      assert.equal(Boolean(preview.reach_open(0)), expected);
      assert.equal(new Map(call("visibility", []).groupVisibility).get("list"), expected);
    }
  } finally {
    view.free();
  }
});

test("Tools validates original images and rejects retired atlas storage through the shared source parser", () => {
  const atlas = {type: "plist_sprite", plist: "./assets/ui/ui.plist", sprite: "label"};
  const result = runTools("scene-image-source-errors", [
    {file: "./assets/ui/editor.webp"}, {source: atlas},
    {source: atlas, file: "./assets/ui/image.png"},
    {source: {...atlas, texture: null}},
    {file: "./assets/ui/image.png", uv: {u0: 0.5, v0: 0, u1: 0.5, v1: 1}},
  ]);
  assert.equal(result.status, 0, result.stderr);
  assert.deepEqual(JSON.parse(result.stdout), [
    null, null, "MixedSource", 'Field("source.texture")', 'Field("uv")',
  ]);
});

test("Tools validates nested button image sources through the shared appearance parser", () => {
  const part = {file: "./assets/ui/cap.png", repeat: {file: "./assets/ui/repeat.png"},
    edge_layout: {mode: "separate", right: {source: {type: "plist_sprite",
      plist: "./assets/ui/atlas.plist", sprite: "right"}}}};
  const valid = {repeat_width: 64, state: {idle: part, "on push": part}};
  const extraState = {...valid, state: {...valid.state, extra: part}};
  const invalidRight = structuredClone(valid);
  invalidRight.state.idle.edge_layout.right.source.plist = "./assets/ui/../atlas.plist";
  const result = runTools("button-appearance-issues", [
    ["valid", valid], ["extra", extraState], ["invalidRight", invalidRight],
  ]);
  assert.equal(result.status, 0, result.stderr);
  assert.deepEqual(JSON.parse(result.stdout), [
    ["extra", 'Field("state")'], ["invalidRight", "Path(InvalidSegment)"],
  ]);
});

test("Client and Tools agree on repeat-button caps, source crops and center spans", () => {
  const textures = [[12, 8], [4, 8], [7, 8]];
  const parts = textures.map(([width, height]) => ({width, height}));
  for (const layout of [{mode: "left"}, {mode: "right"},
    {mode: "both", left: 5, right: 7}, {mode: "separate"}]) {
    const width = 35;
    const native = runTools("button-geometry", {
      ...layout, width, edge: textures[0], repeat: textures[1], right_texture: textures[2],
    });
    assert.equal(native.status, 0, native.stderr);
    const result = JSON.parse(client.scene_geometry("buttonGeometry", JSON.stringify([parts, width, layout])));
    assert.equal(result.ok, true, result.error);
    const {layers} = result.value;
    assert.deepEqual(JSON.parse(native.stdout), layers.map(([role, patch]) => {
      const [w, h] = textures[role];
      const left = Math.round(Math.min(patch.u0, patch.u1) * w);
      const right = Math.round(Math.max(patch.u0, patch.u1) * w);
      assert.equal(patch.repeatX, role === 1 ? patch.width / (right - left) : 1);
      return [role, patch.x, patch.width, [left, 0, right, h], patch.u0 > patch.u1];
    }));
  }
  const uvs = [[0.125, 0.25, 0.875, 0.75], [0.25, 0.375, 0.75, 0.875], [0, 0.125, 1, 0.625]];
  const width = 34;
  const layout = {mode:"separate"};
  const nativeCropped = runTools("button-geometry", {...layout, width, edge:textures[0],
    repeat:textures[1], right_texture:textures[2], uvs});
  assert.equal(nativeCropped.status, 0, nativeCropped.stderr);
  const croppedParts = parts.map((part, index) => ({...part,
    uv:Object.fromEntries(["u0", "v0", "u1", "v1"].map((key, axis) => [key, uvs[index][axis]]))}));
  const clientCropped = JSON.parse(client.scene_geometry("buttonGeometry",
    JSON.stringify([croppedParts, width, layout])));
  assert.equal(clientCropped.ok, true, clientCropped.error);
  const nativeLayers = JSON.parse(nativeCropped.stdout);
  const clientLayers = clientCropped.value.layers;
  const pixel = (role, x, y) => [role * 60, x * 11, y * 17, 255];
  for (let y = 0; y < clientCropped.value.height; y++) {
    for (let x = 0; x < width; x++) {
      const [role, left, span, crop, flip] = nativeLayers.find(([, start, size]) => x >= start && x < start + size);
      const tileX = (x - left) % (crop[2] - crop[0]);
      const nativePixel = pixel(role, flip ? crop[2] - 1 - tileX : crop[0] + tileX, crop[1] + y);
      const [source, patch] = clientLayers.find(([, p]) => x >= p.x && x < p.x + p.width);
      const [w, h] = textures[source];
      const t = (x - patch.x + 0.5) / patch.width * patch.repeatX;
      const u = patch.u0 + (patch.u1 - patch.u0) * (patch.tiled ? t % 1 : t);
      const v = patch.v0 + (patch.v1 - patch.v0) * (y + 0.5) / patch.height;
      assert.deepEqual(pixel(source, Math.floor(u * w), Math.floor(v * h)), nativePixel);
    }
  }
  const source = {type: "plist_sprite", plist: "./assets/ui/atlas.plist", sprite: "cap"};
  for (const [spriteSource, valid] of [[source, true], [{...source, texture: "external"}, false]]) {
    const part = {file: "./assets/ui/cap.png", repeat: {file: "./assets/ui/tile.png"},
      edge_layout: {mode: "separate", right: {source: spriteSource}}};
    const button = {px: 0, py: 0, sx: 1, sy: 1, rotate: 0, repeat_width: 35, state: {idle: part, "on push": part}};
    const scene = {version: 2, scene: "home", assets: {ui: {image: {}, button: {start: button}, window: {}, "toggle button": {}},
      animation: {}, background: {}, bgm: {}, se: {}}, asset_order: ["ui.button.start"], critical: [], prefetch: []};
    const checked = runTools("scene-load-checks", scene);
    if (checked.status === 0) {
      const diagnostics = JSON.parse(checked.stdout);
      assert.equal((diagnostics.dependency_issues ?? []).length === 0, valid);
      if (!valid) assert.match(diagnostics.dependency_issues[0], /ui.button.start/);
      else {
        const atlas = diagnostics.resources.find(resource => resource.path === "ui/atlas.plist");
        assert.deepEqual(atlas.sprites, {cap: ["ui.button.start"]});
        assert.equal(atlas.texture_storage, undefined);
        const view = new client.SceneViewCore();
        try {
          const result = JSON.parse(view.call("criticalBindings",
            JSON.stringify([{...scene, critical: ["ui.button.start"]}])));
          assert.equal(result.ok, true, result.error);
          const paths = new Set(result.value[0].sources.map(source =>
            (source.source?.plist ?? source.file).slice("./assets/".length)));
          assert.deepEqual(paths, new Set(diagnostics.resources.map(resource => resource.path)));
        } finally {
          view.free();
        }
      }
    } else {
      assert.equal(checked.status, 1, checked.stderr);
      assert.equal(valid, false, checked.stderr);
      assert.match(checked.stderr, /ui.button.start/);
    }
    const loaded = JSON.parse(client.validate_scene(JSON.stringify(scene), scene.scene));
    assert.equal(loaded.ok, valid, loaded.error);
  }
});

test("Tools native crops preserve numeric UV at a pixel half-tie", () => {
  const uv = [0.19499999999999998, 0, 0.85, 1];
  const source = [100, 5];
  const crop = runTools("uv-convert", {mode: "from_uv", size: source, values: uv});
  const window = runTools("window-geometry", {
    source, uv, size: [200, 5], scale: [1, 1], edges: [1, 1, 0, 0],
    mode: "horizontal", fill: "stretch", max_side: 8192, max_pixels: 16_777_216,
  });
  const button = runTools("button-geometry", {
    edge: source, repeat: [3, 5], width: 200, mode: "left", uvs: [uv, null, null],
  });
  for (const result of [crop, window, button]) assert.equal(result.status, 0, result.stderr);
  assert.equal(JSON.parse(crop.stdout)[0], 19);
  assert.equal(JSON.parse(window.stdout)[1][0][2][0], 19);
  assert.equal(JSON.parse(button.stdout)[0][3][0], 19);
});

test("Client and both Tools adapters agree on scaled slice patches and repeat axes", async () => {
  const preview = await loadPreview();
  assert.equal(preview.window_scaled_dimension(5, 0.5), 2);
  assert.equal(preview.window_scaled_dimension(7, 0.5), 4);
  const source = [100, 80];
  const uv = [0.105, 0.125, 0.905, 0.875];
  // The outermost crop edges are resolved once, including nearest-even X ties.
  const cropOrigin = [10, 10];
  const cropped = [80, 60];
  const size = [200, 160];
  const scale = [1.25, 0.75];
  const fractional = runTools("window-geometry", {
    source, uv, size: [200.5, 160], scale, edges: [10, 10, 20, 20],
    mode: "nine", fill: "repeat", max_side: 8192, max_pixels: 16_777_216,
  });
  assert.equal(fractional.status, 1, fractional.stderr);
  assert.match(fractional.stderr, /InvalidWindowPixels/);
  for (const [mode, edges] of [["nine", [10, 10, 20, 20]],
    ["horizontal", [10, 10, 0, 0]], ["vertical", [0, 0, 20, 20]]]) {
    const [left, right, top, bottom] = edges;
    for (const fill of ["repeat", "stretch"]) {
      const native = runTools("window-geometry", {
        source, uv, size, scale, edges, mode, fill, max_side: 8192, max_pixels: 16_777_216,
      });
      assert.equal(native.status, 0, native.stderr);
      const record = {
        file: "./assets/window/panel.png", px: 0, py: 0, rotate: 0,
        size: {width: size[0], height: size[1]}, slice: {left, right, top, bottom},
        sx: scale[0], sy: scale[1], slice_mode: mode, fill, alpha: "source",
        uv:Object.fromEntries(["u0", "v0", "u1", "v1"].map((key, index) => [key, uv[index]])),
      };
      const result = JSON.parse(client.scene_geometry("windowGeometry",
        JSON.stringify([{width: source[0], height: source[1]}, record])));
      assert.equal(result.ok, true, result.error);
      const {width, height, patches} = result.value;
      const [extent, plan] = JSON.parse(native.stdout);
      assert.deepEqual(extent, [width, height]);
      assert.equal(plan.length, patches.length);
      const modeIndex = ["nine", "horizontal", "vertical"].indexOf(mode);
      const limits = [8192, 16_777_216];
      const prepare = (texture, outputLimits = limits) => preview.window_patches(
        ...size, ...scale, ...edges, modeIndex, Number(fill === "repeat"), ...texture, ...outputLimits,
      );
      const previewExtent = () => [preview.window_output_extent(0), preview.window_output_extent(1)];
      assert.equal(prepare([0, 0]), 1);
      assert.deepEqual(previewExtent(), extent);
      assert.equal(preview.window_patch_count(), 0);
      assert.equal(prepare(cropped), plan.length);
      assert.deepEqual(previewExtent(), extent);
      assert.equal(preview.window_patch_count(), plan.length);
      for (const [index, [[x, y], [w, h], bounds, repeatX, repeatY]] of plan.entries()) {
        const patch = patches[index];
        const [left, top, right, bottom] = bounds;
        const sw = right - left, sh = bottom - top;
        assert.deepEqual([patch.x, patch.y, patch.width, patch.height], [x, y, w, h]);
        assert.deepEqual([patch.u0, patch.v0, patch.u1, patch.v1]
          .map((edge, i) => Math.round(edge * source[i % 2])), bounds);
        assert.equal(patch.repeatX, repeatX ? w / (bounds[2] - bounds[0]) : 1);
        assert.equal(patch.repeatY, repeatY ? h / (bounds[3] - bounds[1]) : 1);
        const previewPatch = Array.from({length: 10}, (_, field) => preview.window_patch_value(index, field));
        assert.deepEqual(previewPatch, [left - cropOrigin[0], top - cropOrigin[1], sw, sh,
          x, y, w, h, repeatX ? sw : w, repeatY ? sh : h]);
      }
      assert.equal(prepare([1, 1]), 0);
      assert.equal(preview.window_patch_count(), 0);
      assert.deepEqual(previewExtent(), [0, 0]);
      assert.equal(prepare([0, 0], [8192, width * height - 1]), 0);
    }
  }
  const narrow = runTools("window-geometry", {source, uv:[0.55, 0, 0.65, 1], size, scale,
    edges:[5,5,0,0], mode:"horizontal", fill:"repeat", max_side:8192, max_pixels:16_777_216});
  assert.equal(narrow.status, 1);
  assert.match(narrow.stderr, /InvalidCrop/);
  const large = {source, size:[8192,8192], scale:[32,32], edges:[10,10,20,20],
    mode:"nine", fill:"repeat"};
  const nativeLarge = runTools("window-geometry", large);
  assert.equal(nativeLarge.status, 0, nativeLarge.stderr);
  const [largeExtent, largePatches] = JSON.parse(nativeLarge.stdout);
  const clientLarge = JSON.parse(client.scene_geometry("windowGeometry", JSON.stringify([
    {width:source[0], height:source[1]},
    {file:"./assets/window/panel.png", px:0, py:0, rotate:0, sx:32, sy:32,
     size:{width:8192,height:8192}, slice:{left:10,right:10,top:20,bottom:20}, fill:"repeat", alpha:"source"},
  ])));
  assert.equal(clientLarge.ok, true, clientLarge.error);
  assert.deepEqual(largeExtent, [clientLarge.value.width,clientLarge.value.height]);
  assert.deepEqual(largeExtent, [262144,262144]);
  assert.equal(preview.window_patches(...large.size,...large.scale,...large.edges,0,1,...source,0,0), largePatches.length);
  assert.deepEqual([preview.window_output_extent(0),preview.window_output_extent(1)], largeExtent);
  assert.equal(preview.window_patches(...large.size,...large.scale,...large.edges,0,1,...source,8192,16777216),0);
});

test("Tools isometric adapters agree and Client renders authored positions", async () => {
  const preview = await loadPreview();
  const tile = [128, 64];
  assert.deepEqual(tile, [preview.iso_default_tile(0), preview.iso_default_tile(1)]);
  for (const request of [
    {grid: [-2.5, 7.75, 2], tile, snap: false},
    {grid: [-2.5, 7.5, 2], tile, snap: true},
    {grid: [0, 0, 2], tile, snap: true, world: [-640, -32]},
    {grid: [0, 0, 2], tile, snap: false, world: [31.2, -27.6]},
  ]) {
    const native = runTools("isometric-project", request);
    assert.equal(native.status, 0, native.stderr);
    const {grid, world} = JSON.parse(native.stdout);
    assert.equal(preview.iso_calculate(...request.grid, ...request.tile, Number(request.snap),
      Number(Boolean(request.world)), ...(request.world ?? [0, 0])), 1);
    assert.deepEqual([...grid, ...world], [...Array(5)].map((_, index) => preview.iso_value(index)));
  }
  const invalid = {grid: [0, 0, 0], tile: [0, 64], snap: false};
  assert.match(runTools("isometric-project", invalid).stderr, /TileSize/);
  assert.equal(preview.iso_calculate(...invalid.grid, ...invalid.tile, 0, 0, 0, 0), 0);
  const item = {px: 19, py: -24, sx: 1, sy: 1, rotate: 0,
    isometric: {x: 2, y: -3, z: 0.5, tile_width: 128, tile_height: 64, snap: true}};
  const placement = JSON.parse(client.scene_geometry("transform", JSON.stringify([item])));
  assert.equal(placement.ok, true, placement.error);
  assert.deepEqual(placement.value.slice(4), [19, -24]);
});

test("Client browser buffers preserve the shared structure fingerprint bytes", () => {
  const labels = ["構造", "texture"];
  const parts = [Uint8Array.of(0, 255, 128, 1).subarray(1, 3), new Uint8Array(0)];
  const adapter = "アトラス";
  const buffered = client.structure_model_digest_input(adapter, labels, parts);
  assert.deepEqual(buffered, client.structure_model_preimage(adapter, labels, parts));
  assert.notDeepEqual(buffered, client.structure_model_digest_input(adapter,
    [...labels].reverse(), [...parts].reverse()));
  for (const name of ["structure_model_digest_input", "structure_model_preimage"]) {
    assert.throws(() => client[name](adapter, ["duplicate", "duplicate"], parts));
    assert.throws(() => client[name](adapter, labels.slice(1), parts));
    assert.throws(() => client[name]("", labels, parts));
  }
});
