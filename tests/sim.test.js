// Pure-JS sim tests. Run: node --test tests/sim.test.js  (no dependencies)
const test = require("node:test");
const assert = require("node:assert");
const fs = require("fs");
const path = require("path");
const vm = require("vm");

const src = fs.readFileSync(path.join(__dirname, "../package/contents/ui/common/sim.js"), "utf8");
const ctx = { module: { exports: {} }, console };
vm.runInContext(src, vm.createContext(ctx));
const S = ctx.module.exports;

const DT = 1 / 30, MINUTES = 10, TICKS = MINUTES * 60 * 30;
const ROOFS = [{ x: 0.2, y: 0.6 }, { x: 0.5, y: 0.55 }, { x: 0.8, y: 0.62 }];

// Walk a state object; fail on NaN/Infinity anywhere, optionally check x/y ranges.
function scan(o, where, lim, depth) {
    depth = depth || 0;
    if (depth > 6 || o === null) return;
    if (typeof o === "number") { assert.ok(Number.isFinite(o), "non-finite at " + where); return; }
    if (typeof o !== "object") return;
    for (const k of Object.keys(o)) {
        const v = o[k];
        if (typeof v === "number" && lim && (k === "x" || k === "y") && o !== lim.skip) {
            assert.ok(v >= lim.lo && v <= lim.hi, where + "." + k + " out of range: " + v);
        }
        scan(v, where + "." + k, lim, depth + 1);
    }
}
function snapshot(o) {
    return JSON.stringify(o, (k, v) => (typeof v === "function" ? undefined : v));
}
const LIM = { lo: -3, hi: 4 };

// name -> { make(seed), step(state, dt), check(state) }
const SIMS = {
    flock:   { make: s => S.createFlock({ seed: s, n: 16 }), step: S.stepFlock,
               check: f => assert.ok(f.crossings > 0, "flock never crossed") },
    crowd:   { make: s => S.createCrowd({ seed: s, n: 8, cyclists: 1 }), step: S.stepCrowd,
               check: c => assert.ok(c.agents.length >= 8) },
    pigeons: { make: s => S.createPigeons({ seed: s, homeX: 0.4, n: 2, rail: 3 }),
               step: (P, dt) => S.stepPigeons(P, dt, crowdFor(P)) },
    wind:    { make: s => S.createWind({ seed: s }), step: S.stepWind,
               check: w => assert.ok(w.gusts > 5, "few gusts") },
    flicker: { make: s => S.createFlicker({ seed: s, rate: 0.35, depth: 0.9, outRate: 0.03 }), step: S.stepFlicker,
               check: f => assert.ok(f.outs > 0, "no outages happened") },
    traffic: { make: s => S.createTraffic({ seed: s, n: 14 }), step: S.stepTraffic },
    hover:   { make: s => S.createHover({ seed: s, n: 3 }), step: S.stepHover,
               check: H => assert.ok(H.passes > 0) },
    drones:  { make: s => S.createDrones({ seed: s, n: 4, roofs: ROOFS }), step: S.stepDrones,
               check: D => assert.ok(D.delivered > 0, "drones delivered nothing") },
    satTrain:{ make: s => S.createSatTrain({ seed: s }), step: S.stepSatTrain,
               check: t => assert.ok(t.passes > 0) },
    satMesh: { make: s => S.createSatMesh({ seed: s }), step: S.stepSatMesh,
               check: m => assert.ok(m.delivered > 0, "satMesh delivered no messages") },
    plane:   { make: s => S.createPlane({ seed: s }), step: S.stepPlane,
               check: p => assert.ok(p.crossings > 0) },
    train:   { make: s => S.createTrain({ seed: s }), step: S.stepTrain,
               check: t => assert.ok(t.passes > 0) },
};
// pigeons need agents; give them a deterministic dummy crowd per pigeon state
const crowds = new WeakMap();
function crowdFor(P) {
    if (!crowds.has(P)) crowds.set(P, S.createCrowd({ seed: 77, n: 6 }));
    const c = crowds.get(P);
    S.stepCrowd(c, DT);
    return c.agents;
}

for (const [name, d] of Object.entries(SIMS)) {
    test(name + ": deterministic", () => {
        const a = d.make(42), b = d.make(42), c = d.make(43);
        for (let i = 0; i < 3000; i++) { d.step(a, DT); d.step(b, DT); d.step(c, DT); }
        assert.strictEqual(snapshot(a), snapshot(b));
        if (name !== "wind" && name !== "traffic") assert.notStrictEqual(snapshot(a), snapshot(c), "seed ignored");
    });
    test(name + ": 10 simulated minutes stay finite and in range", () => {
        const st = d.make(7);
        const noRange = name === "satMesh" || name === "satTrain" || name === "train" ? null : LIM;
        for (let i = 0; i < TICKS; i++) {
            d.step(st, DT);
            if (i % 150 === 0) scan(st, name, noRange);
        }
        scan(st, name, noRange);
        if (d.check) d.check(st);
    });
}

test("flicker: value stays within [0, base]", () => {
    const f = S.createFlicker({ seed: 3, rate: 0.35, depth: 0.9, outRate: 0.03 });
    for (let i = 0; i < TICKS; i++) { const v = S.stepFlicker(f, DT); assert.ok(v >= 0 && v <= 1.0001, "v=" + v); }
});
test("crowd: agents x bounded, states known", () => {
    const c = S.createCrowd({ seed: 5, n: 8, cyclists: 2 });
    const known = new Set(Object.values(S.STATES));
    for (let i = 0; i < TICKS; i++) {
        S.stepCrowd(c, DT);
        if (i % 30 === 0) for (const a of c.agents) {
            assert.ok(a.x > -0.5 && a.x < 1.5, "agent x " + a.x);
            assert.ok(known.has(a.state), "state " + a.state);
        }
    }
});
test("satMesh: counters sane, link slots bounded", () => {
    const m = S.createSatMesh({ seed: 9 });
    for (let i = 0; i < TICKS; i++) S.stepSatMesh(m, DT);
    assert.ok(m.msgs.length <= m.maxMsgs);
    for (const s of m.slots) assert.ok(s.on >= 0 && s.on <= 1.0001 && s.hot >= 0);
    for (const p of m.sats) assert.ok(p.y >= m.yMin - 1e-9 && p.y <= m.yMax + 1e-9);
});
test("large dt (frame hitch) does not blow up", () => {
    for (const [name, d] of Object.entries(SIMS)) {
        const st = d.make(11);
        for (let i = 0; i < 200; i++) d.step(st, 0.25);
        scan(st, name + "(dt=0.25)", null);
    }
});

// ------------------------------------------------------------------ cost budgets
const BUDGET_MS_PER_TICK = { single: 0.15, bundle: 0.5 };
function timePerTick(step, st, n) {
    for (let i = 0; i < 2000; i++) step(st, DT);          // warmup (JIT)
    const t0 = process.hrtime.bigint();
    for (let i = 0; i < n; i++) step(st, DT);
    return Number(process.hrtime.bigint() - t0) / 1e6 / n;
}
test("cost: each sim under per-tick budget", () => {
    const rows = [];
    for (const [name, d] of Object.entries(SIMS)) {
        const ms = timePerTick(d.step, d.make(1), 20000);
        rows.push(name.padEnd(8) + ms.toFixed(4) + " ms/tick");
        assert.ok(ms < BUDGET_MS_PER_TICK.single, name + " " + ms.toFixed(4) + " ms/tick");
    }
    console.log("  " + rows.join("\n  "));
});
test("cost: whole scene bundle under budget", () => {
    // roughly the scene's population: 2 flocks, crowd, pigeons, wind, 6 flickers, traffic,
    // hover, drones, sat train, sat mesh, plane, train
    const mk = [];
    const add = (c, s) => mk.push([c, s]);
    add(S.createFlock({ seed: 1, n: 16 }), S.stepFlock);
    add(S.createFlock({ seed: 2, n: 12 }), S.stepFlock);
    const crowd = S.createCrowd({ seed: 3, n: 8, cyclists: 1 });
    add(crowd, S.stepCrowd);
    add(S.createPigeons({ seed: 4, n: 2, rail: 3 }), (P, dt) => S.stepPigeons(P, dt, crowd.agents));
    add(S.createWind({ seed: 5 }), S.stepWind);
    for (let i = 0; i < 6; i++) add(S.createFlicker({ seed: 10 + i, outRate: 0.01 }), S.stepFlicker);
    add(S.createTraffic({ seed: 6, n: 14 }), S.stepTraffic);
    add(S.createHover({ seed: 7 }), S.stepHover);
    add(S.createDrones({ seed: 8, roofs: ROOFS }), S.stepDrones);
    add(S.createSatTrain({ seed: 9 }), S.stepSatTrain);
    add(S.createSatMesh({ seed: 10 }), S.stepSatMesh);
    add(S.createPlane({ seed: 11 }), S.stepPlane);
    add(S.createTrain({ seed: 12 }), S.stepTrain);
    const tick = () => { for (const [c, s] of mk) s(c, DT); };
    for (let i = 0; i < 2000; i++) tick();
    const N = 20000, t0 = process.hrtime.bigint();
    for (let i = 0; i < N; i++) tick();
    const ms = Number(process.hrtime.bigint() - t0) / 1e6 / N;
    console.log("  bundle " + ms.toFixed(4) + " ms/tick (budget " + BUDGET_MS_PER_TICK.bundle + ")");
    assert.ok(ms < BUDGET_MS_PER_TICK.bundle, "bundle " + ms.toFixed(4) + " ms/tick");
});

test("tree birds land on live branch spots and stay on them while perched", () => {
    const P = S.createPigeons({ seed: 21, n: 0, rail: 0, tree: 3 });
    let perchedOnSpot = 0, perched = 0;
    for (let i = 0; i < 6000; i++) {
        const sway = 0.01 * Math.sin(i / 40);
        P.treeSpots = [{ x: 0.08 + sway, hy: 0.3 }, { x: 0.12 + sway, hy: 0.35 }, { x: 0.15 + sway, hy: 0.28 }];
        S.stepPigeons(P, 1 / 30, []);
        for (const b of P.birds) {
            if (b.state !== "peck") continue;
            perched++;
            const sp = P.treeSpots[b.spot % 3];
            if (Math.abs(b.x - sp.x) < 1e-9 && Math.abs(b.hy - sp.hy) < 1e-9) perchedOnSpot++;
        }
    }
    assert.ok(P.perches >= 3, "landings " + P.perches);
    assert.ok(perched > 0 && perchedOnSpot === perched, "perched birds follow the branch");
});
