// dynb simulation core. Plain JS (no QML imports) so the same file runs in the
// wallpaper and in node unit tests (tests/sim.test.mjs).
// World units: x and y are fractions of the scene size (0..1), speeds are
// fractions per second, time is seconds. Renderers multiply by width/height.

function makeRng(seed) {
    var s = (seed >>> 0) || 1;
    return function () {
        // mulberry32
        s = (s + 0x6D2B79F5) >>> 0;
        var t = s;
        t = Math.imul(t ^ (t >>> 15), t | 1);
        t ^= t + Math.imul(t ^ (t >>> 7), t | 61);
        return ((t ^ (t >>> 14)) >>> 0) / 4294967296;
    };
}

function clamp(v, a, b) { return v < a ? a : (v > b ? b : v); }

// ------------------------------------------------------------------ flocks
// Classic boids (separation, alignment, cohesion) plus a migration heading,
// soft vertical bounds and an aspect ratio so steering is isotropic on screen.
// A flock flies across the screen; once every bird is off screen it waits
// `respawn` seconds and re-enters from a random side.

function createFlock(o) {
    var rng = makeRng(o.seed || 1);
    var f = {
        rng: rng,
        n: o.n || 16,
        aspect: o.aspect || 16 / 9,       // width / height, for isotropic steering
        yMin: o.yMin === undefined ? 0.1 : o.yMin,
        yMax: o.yMax === undefined ? 0.6 : o.yMax,
        speed: o.speed || 0.045,          // cruise speed, scene widths per second
        view: o.view || 0.06,             // neighbour radius (scene widths)
        sep: o.sep || 0.012,              // separation radius (scene widths)
        wSep: o.wSep || 1.6, wAli: o.wAli || 0.9, wCoh: o.wCoh || 0.6,
        wMig: o.wMig || 0.5, wBound: o.wBound || 2.0,
        respawnMin: o.respawnMin || 4, respawnMax: o.respawnMax || 14,
        birds: [], wait: 0, dir: 1, active: false, crossings: 0
    };
    if (o.startActive === false) { f.wait = f.respawnMin + rng() * (f.respawnMax - f.respawnMin); }
    else { spawnFlock(f, o.startInside !== false); }
    return f;
}

function spawnFlock(f, inside) {
    var r = f.rng;
    f.dir = r() < 0.5 ? -1 : 1;
    var cx = inside ? 0.15 + r() * 0.7 : (f.dir > 0 ? -0.12 : 1.12);
    var cy = f.yMin + (0.2 + r() * 0.6) * (f.yMax - f.yMin);
    f.birds = [];
    for (var i = 0; i < f.n; i++) {
        var a = (r() - 0.5) * 0.6;
        f.birds.push({
            x: cx + (r() - 0.5) * 0.08,
            y: cy + (r() - 0.5) * 0.06,
            vx: f.dir * f.speed * Math.cos(a),
            vy: f.speed * Math.sin(a) * f.aspect,
            phase: r() * Math.PI * 2,
            flap: 7 + r() * 4,          // wing beats, radians per second
            size: 0.7 + r() * 0.6
        });
    }
    f.active = true;
}

function stepFlock(f, dt) {
    if (!f.active) {
        f.wait -= dt;
        if (f.wait <= 0) spawnFlock(f, false);
        return;
    }
    var b = f.birds, n = b.length, A = f.aspect;
    var view2 = f.view * f.view, sep2 = f.sep * f.sep;
    var allOut = true;
    for (var i = 0; i < n; i++) {
        var p = b[i];
        // work in isotropic units: y scaled by 1/aspect (so 1 unit = 1 width)
        var py = p.y / A, pvy = p.vy / A;
        var ax = 0, ay = 0, cx = 0, cy = 0, avx = 0, avy = 0, sx = 0, sy = 0, cnt = 0;
        for (var j = 0; j < n; j++) {
            if (j === i) continue;
            var q = b[j];
            var dx = q.x - p.x, dy = q.y / A - py;
            var d2 = dx * dx + dy * dy;
            if (d2 < view2) {
                cnt++; cx += dx; cy += dy; avx += q.vx; avy += q.vy / A;
                if (d2 < sep2 && d2 > 1e-12) { var inv = 1 / d2; sx -= dx * inv; sy -= dy * inv; }
            }
        }
        if (cnt > 0) {
            ax += f.wCoh * (cx / cnt) * 4;
            ay += f.wCoh * (cy / cnt) * 4;
            ax += f.wAli * (avx / cnt - p.vx);
            ay += f.wAli * (avy / cnt - pvy);
            ax += f.wSep * sx * 2e-4;
            ay += f.wSep * sy * 2e-4;
        }
        // migration heading + gentle undulation
        ax += f.wMig * (f.dir * f.speed - p.vx);
        ay += 0.02 * Math.sin(p.phase * 0.07 + i) * f.speed;
        // soft vertical bounds (in screen fractions)
        if (p.y < f.yMin) ay += f.wBound * (f.yMin - p.y) / A;
        else if (p.y > f.yMax) ay -= f.wBound * (p.y - f.yMax) / A;
        // integrate (isotropic), then clamp speed
        var nvx = p.vx + ax * dt, nvy = pvy + ay * dt;
        var sp = Math.sqrt(nvx * nvx + nvy * nvy);
        var smax = f.speed * 1.6, smin = f.speed * 0.55;
        if (sp > smax) { nvx *= smax / sp; nvy *= smax / sp; }
        else if (sp < smin && sp > 0) { nvx *= smin / sp; nvy *= smin / sp; }
        p.vx = nvx; p.vy = nvy * A;
        p.x += p.vx * dt; p.y += p.vy * dt;
        p.phase += p.flap * dt;
        if (p.x > -0.15 && p.x < 1.15) allOut = false;
    }
    if (allOut) {
        f.active = false; f.crossings++;
        f.wait = f.respawnMin + f.rng() * (f.respawnMax - f.respawnMin);
    }
}

// ------------------------------------------------------------------ crowd
// People walk along a promenade (x in 0..1, lane 0 = back near railing,
// 1 = front). They stop at the vending machine and buy a drink, lean on the
// railing to look at the city, stop to chat when two meet, or just pass.
// Cyclists ride through. Off-screen agents respawn after a delay.

var WALK = "walk", TO_VEND = "toVend", BUY = "buy", LEAN = "lean", CHAT = "chat", OFF = "off",
    WATCH = "watch", PHOTO = "photo";

function createCrowd(o) {
    var rng = makeRng(o.seed || 2);
    var c = {
        rng: rng,
        vendX: o.vendX === undefined ? 0.82 : o.vendX,
        vendBusy: -1,
        pVend: o.pVend === undefined ? 0.5 : o.pVend,     // chance a walker near the machine buys
        pLean: o.pLean === undefined ? 0.035 : o.pLean,   // per-second chance to lean
        pChat: o.pChat === undefined ? 0.5 : o.pChat,     // chance two meeting walkers chat
        pPhoto: o.pPhoto === undefined ? 0.01 : o.pPhoto, // per-second chance to stop for a photo
        pWatch: o.pWatch === undefined ? 0.012 : o.pWatch,// per-second chance to check the watch (then run)
        pSip: o.pSip === undefined ? 0.08 : o.pSip,       // per-second chance to sip a drink
        pDog: o.pDog === undefined ? 0.2 : o.pDog,        // chance a walker has a dog
        cyclists: o.cyclists === undefined ? 1 : o.cyclists,
        agents: [], events: [], t: 0
    };
    var n = o.n || 6;
    for (var i = 0; i < n; i++) c.agents.push(newAgent(c, i, i >= n - c.cyclists, true));
    return c;
}

function newAgent(c, id, cyclist, inside) {
    var r = c.rng;
    var a = { id: id, cyclist: cyclist, dir: r() < 0.5 ? -1 : 1, lane: cyclist ? 0.85 + r() * 0.15 : r(),
              speed: cyclist ? 0.06 + r() * 0.02 : 0.011 + r() * 0.007, x: 0, state: WALK,
              timer: 0, drink: false, decided: false, chatCd: 0, leanCd: 3 + r() * 8,
              phase: r() * 6.28, face: 0, look: 0, tint: Math.floor(r() * 5), style: Math.floor(r() * 1e9),
              run: false, dog: false, act: "", actT: 0, st: 0, ps: WALK, flash: 0 };
    a.face = a.dir;
    if (!cyclist) {
        a.dog = r() < c.pDog;
        if (!a.dog && r() < 0.1) { a.run = true; a.speed *= 2.4; }   // late commuter
    }
    a.x = inside ? 0.05 + r() * 0.9 : (a.dir > 0 ? -0.04 : 1.04);
    return a;
}

function stepCrowd(c, dt) {
    c.t += dt;
    c.events = [];
    var A = c.agents, r = c.rng, i, a;
    for (i = 0; i < A.length; i++) {
        a = A[i];
        if (a.chatCd > 0) a.chatCd -= dt;
        if (a.leanCd > 0) a.leanCd -= dt;
        if (a.state !== a.ps) { a.ps = a.state; a.st = 0; } else a.st += dt;
        if (a.actT > 0) { a.actT -= dt; if (a.actT <= 0) a.act = ""; }
        a.flash = Math.max(0, a.flash - dt * 4);
        switch (a.state) {
        case OFF:
            a.timer -= dt;
            if (a.timer <= 0) {
                var fresh = newAgent(c, a.id, a.cyclist, false);
                for (var k in fresh) a[k] = fresh[k];
                c.events.push({ type: "enter", id: a.id });
            }
            continue;
        case WALK:
            a.x += a.dir * a.speed * dt;
            a.phase += dt * (a.cyclist ? 9 : 6.5 * Math.sqrt(a.speed / 0.0145));
            a.face = a.dir;
            if (!a.cyclist && !a.run) {
                if (a.drink && !a.act && r() < c.pSip * dt) { a.act = "sip"; a.actT = 2.2; }
                if (!a.dog && r() < c.pWatch * dt) { a.state = WATCH; a.timer = 1.4; break; }
                if (r() < c.pPhoto * dt && a.x > 0.1 && a.x < 0.9) {
                    a.state = PHOTO; a.timer = 3 + r() * 2; a.shot = a.timer * (0.3 + 0.3 * r()); a.face = r() < 0.5 ? -1 : 1; break;
                }
                // vending: decide once when approaching the machine
                var ahead = (c.vendX - a.x) * a.dir;
                if (!a.decided && !a.drink && ahead > 0 && ahead < 0.12) {
                    a.decided = true;
                    if (c.vendBusy < 0 && !a.dog && r() < c.pVend) { a.state = TO_VEND; c.vendBusy = a.id; }
                }
                // lean on railing
                if (a.state === WALK && !a.dog && a.leanCd <= 0 && r() < c.pLean * dt && a.x > 0.05 && a.x < 0.95) {
                    a.state = LEAN; a.timer = 5 + r() * 10; a.look = -1;
                }
            }
            if (a.x < -0.06 || a.x > 1.06) {
                if (c.vendBusy === a.id) c.vendBusy = -1;
                a.state = OFF; a.timer = 2 + r() * 10;
                c.events.push({ type: "exit", id: a.id });
            }
            break;
        case TO_VEND:
            var tx = c.vendX - 0.004, dx = tx - a.x;
            a.face = dx >= 0 ? 1 : -1;
            var stepX = a.speed * dt;
            if (Math.abs(dx) <= stepX) { a.x = tx; a.state = BUY; a.timer = 2.5 + r() * 2.5; a.face = 1; a.look = 0; }
            else { a.x += (dx > 0 ? 1 : -1) * stepX; a.phase += dt * 6.5; }
            // drift to the back lane, where the machine stands
            a.lane = Math.max(0, a.lane - dt * 0.6);
            break;
        case WATCH:
            a.timer -= dt;
            if (a.timer <= 0) { a.state = WALK; a.run = true; a.speed *= 2.4; c.events.push({ type: "late", id: a.id }); }
            break;
        case PHOTO:
            a.timer -= dt;
            if (a.shot > 0 && a.timer <= a.shot) { a.shot = 0; a.flash = 1; c.events.push({ type: "photo", id: a.id }); }
            if (a.timer <= 0) { a.state = WALK; a.face = a.dir; }
            break;
        case BUY:
            a.timer -= dt;
            if (a.timer <= 0) {
                a.drink = true; a.state = WALK; c.vendBusy = -1;
                c.events.push({ type: "vend", id: a.id });
            }
            break;
        case LEAN:
            a.timer -= dt;
            if (a.timer <= 0) { a.state = WALK; a.look = 0; a.leanCd = 15 + r() * 20; }
            break;
        case CHAT:
            a.timer -= dt;
            if (a.timer <= 0) { a.state = WALK; a.chatCd = 25 + r() * 20; }
            break;
        }
    }
    // chats: two walkers meeting head-on, both free
    for (i = 0; i < A.length; i++) {
        a = A[i];
        if (a.state !== WALK || a.cyclist || a.run || a.chatCd > 0) continue;
        for (var j = i + 1; j < A.length; j++) {
            var b = A[j];
            if (b.state !== WALK || b.cyclist || b.run || b.chatCd > 0 || a.dir === b.dir) continue;
            var gap = (b.x - a.x) * a.dir;
            if (gap > 0 && gap < 0.03 && Math.abs(a.lane - b.lane) < 0.35) {
                if (r() < c.pChat) {
                    var t = 4 + r() * 6;
                    a.state = b.state = CHAT; a.timer = b.timer = t;
                    a.face = a.dir; b.face = b.dir;
                    c.events.push({ type: "chat", id: a.id, other: b.id });
                } else {                                   // just a wave in passing
                    a.chatCd = b.chatCd = 10;
                    if (r() < 0.6) { a.act = b.act = "wave"; a.actT = b.actT = 1.3; c.events.push({ type: "wave", id: a.id, other: b.id }); }
                }
                break;
            }
        }
    }
    return c.events;
}

// ------------------------------------------------------------------ flicker
// Lights with a steady base and random brief dips; value in 0..1.
function createFlicker(o) {
    return { rng: makeRng(o.seed || 3), rate: o.rate || 0.05, depth: o.depth || 0.7,
             base: o.base || 1, t: 0, dip: 0, value: o.base || 1,
             outRate: o.outRate || 0, phase: 0, pt: 0, outs: 0 };
}
// Brief dips at `rate`/s; with `outRate`, sometimes a full failure:
// stutter (phase 1) -> dark (2) -> stutter back on (3).
function stepFlicker(f, dt) {
    var r = f.rng;
    if (f.phase > 0) {
        f.pt -= dt;
        if (f.phase === 2) f.value = f.base * 0.03;
        else f.value = r() < 0.45 ? f.base * 0.06 : f.base * (0.7 + 0.3 * r());
        if (f.pt <= 0) {
            if (f.phase === 1) { f.phase = 2; f.pt = 1.2 + r() * 4; }
            else if (f.phase === 2) { f.phase = 3; f.pt = 0.4 + r() * 0.9; }
            else { f.phase = 0; f.value = f.base; }
        }
        return f.value;
    }
    if (f.outRate > 0 && r() < f.outRate * dt) { f.phase = 1; f.pt = 0.3 + r() * 0.6; f.outs++; return f.value; }
    if (f.dip > 0) {
        f.dip -= dt;
        f.value = f.base * (1 - f.depth * (0.5 + 0.5 * r()));
        if (f.dip <= 0) f.value = f.base;
    } else if (r() < f.rate * dt) {
        f.dip = 0.05 + r() * 0.4;
    } else {
        f.value = f.base * (0.96 + 0.04 * r());
    }
    return f.value;
}

// ------------------------------------------------------------------ skyway traffic
// Two lanes on the elevated skyway; lane 0 goes right, lane 1 goes left.
// Cars wrap around off screen with a fresh speed and colour.
function createTraffic(o) {
    var r = makeRng(o.seed || 21), n = o.n || 14, cars = [];
    for (var i = 0; i < n; i++) {
        var lane = i % 2;
        cars.push({ lane: lane, x: r() * 1.2 - 0.1, v: 0.05 + r() * 0.05, len: 0.012 + r() * 0.01, col: Math.floor(r() * 4) });
    }
    return { rng: r, cars: cars, wraps: 0 };
}
function stepTraffic(T, dt) {
    var r = T.rng;
    for (var i = 0; i < T.cars.length; i++) {
        var c = T.cars[i], d = c.lane === 0 ? 1 : -1;
        // follow: slow down behind the car ahead in the same lane
        var gap = 9;
        for (var j = 0; j < T.cars.length; j++) {
            var o = T.cars[j];
            if (j === i || o.lane !== c.lane) continue;
            var g = (o.x - c.x) * d;
            if (g > 0 && g < gap) gap = g;
        }
        var v = gap < 0.035 ? Math.min(c.v, gap * 1.2) : c.v;
        c.x += d * v * dt;
        if (c.x > 1.12 || c.x < -0.12) {
            c.x = d > 0 ? -0.1 - r() * 0.05 : 1.1 + r() * 0.05;
            c.v = 0.05 + r() * 0.05; c.len = 0.012 + r() * 0.01; c.col = Math.floor(r() * 4);
            T.wraps++;
        }
    }
}

// ------------------------------------------------------------------ hover cars
function createHover(o) {
    var r = makeRng(o.seed || 31), n = o.n || 3, cars = [];
    for (var i = 0; i < n; i++) cars.push({ on: false, wait: 2 + r() * 10, x: 0, y: 0, v: 0, dir: 1, ph: r() * 6 });
    return { rng: r, cars: cars, yMin: o.yMin || 0.52, yMax: o.yMax || 0.68, passes: 0 };
}
function stepHover(H, dt) {
    var r = H.rng;
    for (var i = 0; i < H.cars.length; i++) {
        var c = H.cars[i];
        c.ph += dt;
        if (!c.on) {
            c.wait -= dt;
            if (c.wait <= 0) {
                c.on = true; c.dir = r() < 0.5 ? 1 : -1; c.x = c.dir > 0 ? -0.06 : 1.06;
                c.y = H.yMin + r() * (H.yMax - H.yMin); c.v = 0.03 + r() * 0.035;
            }
            continue;
        }
        c.x += c.dir * c.v * dt;
        if (c.x < -0.08 || c.x > 1.08) { c.on = false; c.wait = 4 + r() * 14; H.passes++; }
    }
}

// ------------------------------------------------------------------ delivery drones
// Fly in from a screen edge to a rooftop pad, hover, lower the parcel, fly off.
// roofs: [{x, y}] in scene fractions.
function createDrones(o) {
    var r = makeRng(o.seed || 41), n = o.n || 4, d = [];
    for (var i = 0; i < n; i++) d.push({ st: "wait", t: 1 + r() * 8, x: -1, y: -1, x0: 0, y0: 0, x1: 0, y1: 0, dur: 1, p: 0, pkg: 0, hasPkg: true, ph: r() * 6 });
    return { rng: r, drones: d, roofs: o.roofs || [], delivered: 0 };
}
function droneGo(D, a, x1, y1) {
    a.x0 = a.x; a.y0 = a.y; a.x1 = x1; a.y1 = y1; a.p = 0;
    a.dur = 3 + Math.abs(x1 - a.x) * 18;
}
function stepDrones(D, dt) {
    var r = D.rng;
    for (var i = 0; i < D.drones.length; i++) {
        var a = D.drones[i];
        a.ph += dt;
        if (a.st === "wait") {
            a.t -= dt;
            if (a.t <= 0 && D.roofs.length) {
                var roof = D.roofs[Math.floor(r() * D.roofs.length)];
                a.x = r() < 0.5 ? -0.04 : 1.04; a.y = 0.3 + r() * 0.2;
                a.hasPkg = true; a.pkg = 0;
                droneGo(D, a, roof.x, roof.y - 0.045); a.st = "fly";
            }
            continue;
        }
        if (a.st === "fly" || a.st === "leave") {
            a.p = Math.min(1, a.p + dt / a.dur);
            var e = a.p * a.p * (3 - 2 * a.p);
            a.x = a.x0 + (a.x1 - a.x0) * e;
            a.y = a.y0 + (a.y1 - a.y0) * e - Math.sin(Math.PI * a.p) * 0.05;
            if (a.p >= 1) {
                if (a.st === "fly") { a.st = "hover"; a.t = 1 + r(); }
                else { a.st = "wait"; a.t = 3 + r() * 9; a.x = -1; }
            }
        } else if (a.st === "hover") {
            a.t -= dt;
            if (a.t <= 0) { a.st = "drop"; a.t = 0; }
        } else if (a.st === "drop") {
            a.t += dt;
            a.pkg = Math.min(1, a.t / 1.6);           // parcel lowered on its line
            if (a.t > 2.2) {
                a.hasPkg = false; a.pkg = 0; D.delivered++;
                droneGo(D, a, r() < 0.5 ? -0.06 : 1.06, 0.25 + r() * 0.2); a.st = "leave";
            }
        }
    }
}

// Window lights: slowly toggle a set of windows on/off.
function stepWindows(lit, rng, dt, rate) {
    var changed = -1;
    if (rng() < rate * dt) { changed = Math.floor(rng() * lit.length); lit[changed] = !lit[changed]; }
    return changed;
}


// ------------------------------------------------------------------ satellites
// A "Starlink-style" train: n satellites in a line crossing the upper sky.
// Now and then a message starts at one end and hops satellite to satellite,
// lighting each laser link; links fade out afterwards.
function createSatTrain(o) {
    var r = makeRng(o.seed || 4);
    var t = { rng: r, n: o.n || 14, spacing: o.spacing || 0.028, speed: o.speed || 0.012,
              yMin: o.yMin || 0.06, yMax: o.yMax || 0.3, waitMin: o.waitMin || 20, waitMax: o.waitMax || 60,
              hopEvery: o.hopEvery || 0.12, msgRate: o.msgRate || 0.25,
              sats: [], links: [], active: false, wait: o.startActive === false ? 5 : 0,
              head: 0, y0: 0, slope: 0, dir: 1, msg: null, passes: 0, colorIdx: 0 };
    for (var i = 0; i < t.n; i++) t.sats.push({ x: -1, y: -1, glint: 0 });
    for (i = 0; i < t.n - 1; i++) t.links.push({ on: 0, color: 0 });
    if (o.startActive !== false) startSatPass(t, true);
    return t;
}
function startSatPass(t, inside) {
    var r = t.rng;
    t.dir = r() < 0.5 ? -1 : 1;
    t.y0 = t.yMin + r() * (t.yMax - t.yMin);
    t.slope = (r() - 0.5) * 0.25;
    var len = t.spacing * (t.n - 1);
    t.head = inside ? 0.3 + r() * 0.5 : -0.05;     // distance travelled by the lead satellite
    t.active = true; t.msg = null;
    for (var i = 0; i < t.links.length; i++) t.links[i].on = 0;
    t.len = len;
}
function stepSatTrain(t, dt) {
    var i;
    if (!t.active) {
        t.wait -= dt;
        if (t.wait <= 0) startSatPass(t, false);
        for (i = 0; i < t.n; i++) t.sats[i].x = -1;
        return;
    }
    t.head += t.speed * dt;
    for (i = 0; i < t.n; i++) {
        var d = t.head - i * t.spacing;                 // along-track distance from the entry edge
        var x = t.dir > 0 ? d : 1 - d;
        t.sats[i].x = x;
        t.sats[i].y = t.y0 + t.slope * d;
        t.sats[i].glint = Math.max(0, t.sats[i].glint - dt * 1.5);
    }
    // messages hop along the chain
    if (!t.msg && t.rng() < t.msgRate * dt) {
        var fwd = t.rng() < 0.5;
        t.msg = { at: fwd ? 0 : t.n - 1, step: fwd ? 1 : -1, clock: 0 };
        t.colorIdx = 1 - t.colorIdx;
        t.sats[t.msg.at].glint = 1;
    }
    if (t.msg) {
        t.msg.clock += dt;
        while (t.msg && t.msg.clock >= t.hopEvery) {
            t.msg.clock -= t.hopEvery;
            var a = t.msg.at, b = a + t.msg.step;
            if (b < 0 || b >= t.n) { t.msg = null; break; }
            var li = Math.min(a, b);
            t.links[li].on = 1; t.links[li].color = t.colorIdx;
            t.sats[b].glint = 1;
            t.msg.at = b;
        }
    }
    for (i = 0; i < t.links.length; i++) t.links[i].on = Math.max(0, t.links[i].on - dt * 0.8);
    var tail = t.head - t.len;
    if (tail > 1.08) { t.active = false; t.passes++; t.wait = t.waitMin + t.rng() * (t.waitMax - t.waitMin); }
}


// ------------------------------------------------------------------ satellite mesh
// A constellation drifting along the top edge. Each satellite keeps laser links
// to its nearest neighbours (the mesh), and messages are routed hop by hop
// across it (BFS), sometimes from a ground station uplink.
function createSatMesh(o) {
    var r = makeRng(o.seed || 9);
    var m = { rng: r, n: o.n || 26, yMin: o.yMin || 0.015, yMax: o.yMax || 0.17,
              range: o.range || 0.22, k: o.k || 3, aspect: o.aspect || 16 / 9,
              hopEvery: o.hopEvery || 0.09, msgRate: o.msgRate || 0.8, maxMsgs: o.maxMsgs || 4,
              ground: o.ground || null, uplinkP: o.uplinkP === undefined ? 0.3 : o.uplinkP,
              sats: [], slots: [], edges: {}, msgs: [], colorIdx: 0, delivered: 0, dropped: 0, noPath: 0,
              uplink: { on: 0, sat: -1, color: 0 } };
    for (var i = 0; i < m.n; i++) {
        var shell = i % 2;                     // two orbital shells crossing at a small angle
        m.sats.push({ x: -0.05 + 1.1 * (i + 0.2 + 0.6 * r()) / m.n, y: m.yMin + r() * (m.yMax - m.yMin),
                      vx: (0.005 + r() * 0.0006) * (shell ? 1 : 0.9),
                      vy: (shell ? 1 : -1) * (0.0006 + r() * 0.0004), glint: 0 });
    }
    m.maxLinks = Math.ceil(m.n * m.k * 1.6);
    for (i = 0; i < m.maxLinks; i++) m.slots.push({ a: -1, b: -1, on: 0, hot: 0, color: 0, alive: false });
    meshRelink(m);
    for (i = 0; i < m.maxLinks; i++) if (m.slots[i].alive) m.slots[i].on = 1;
    return m;
}
function meshDist(m, a, b) {
    var dx = (a.x - b.x) * m.aspect, dy = a.y - b.y;   // in screen-height units
    return Math.sqrt(dx * dx + dy * dy) / m.aspect;    // back to width units
}
function meshRelink(m) {
    var n = m.n, s = m.sats, want = {}, i, j, key;
    for (i = 0; i < n; i++) {
        if (s[i].x < -0.04 || s[i].x > 1.04) continue;
        var near = [];
        for (j = 0; j < n; j++) {
            if (j === i || s[j].x < -0.04 || s[j].x > 1.04) continue;
            var d = meshDist(m, s[i], s[j]);
            if (d < m.range) near.push([d, j]);
        }
        near.sort(function (p, q) { return p[0] - q[0]; });
        for (j = 0; j < Math.min(m.k, near.length); j++) {
            var a = Math.min(i, near[j][1]), b = Math.max(i, near[j][1]);
            want[a + "-" + b] = true;
        }
    }
    for (key in m.edges) {                      // links that broke (with hysteresis): fade out
        var e = m.slots[m.edges[key]];
        if (!want[key] && meshDist(m, s[e.a], s[e.b]) < m.range * 1.25 && s[e.a].x > -0.04 && s[e.a].x < 1.04 && s[e.b].x > -0.04 && s[e.b].x < 1.04) continue;
        if (!want[key]) { m.slots[m.edges[key]].alive = false; delete m.edges[key]; }
    }
    for (key in want) {                         // new links: take a free slot
        if (m.edges[key] !== undefined) continue;
        for (i = 0; i < m.maxLinks; i++) {
            var sl = m.slots[i];
            if (!sl.alive && sl.on <= 0.01 && sl.hot <= 0.01) {
                var ab = key.split("-");
                sl.a = +ab[0]; sl.b = +ab[1]; sl.alive = true; sl.on = 0; sl.hot = 0;
                m.edges[key] = i; break;
            }
        }
    }
}
function meshPath(m, src, dst) {
    var adj = [], i, key;
    for (i = 0; i < m.n; i++) adj.push([]);
    for (key in m.edges) { var sl = m.slots[m.edges[key]]; adj[sl.a].push(sl.b); adj[sl.b].push(sl.a); }
    var prev = {}, q = [src], last = src; prev[src] = -1;
    while (q.length) {
        var u = q.shift(); last = u;
        if (u === dst) break;
        for (i = 0; i < adj[u].length; i++) { var v = adj[u][i]; if (prev[v] === undefined) { prev[v] = u; q.push(v); } }
    }
    if (prev[dst] === undefined) dst = last;        // unreachable: go as far as the mesh allows
    if (dst === src) return null;
    var path = [];
    for (var c = dst; c !== -1; c = prev[c]) path.unshift(c);
    return path;
}
function stepSatMesh(m, dt) {
    var s = m.sats, i, r = m.rng;
    for (i = 0; i < m.n; i++) {
        var p = s[i];
        p.x += p.vx * dt; p.y += p.vy * dt;
        if (p.y < m.yMin || p.y > m.yMax) { p.vy = -p.vy; p.y = Math.max(m.yMin, Math.min(m.yMax, p.y)); }
        if (p.x > 1.06) { p.x = -0.06; p.y = m.yMin + r() * (m.yMax - m.yMin); }
        p.glint = Math.max(0, p.glint - dt * 1.6);
    }
    m.relinkClock = (m.relinkClock || 0) + dt;
    if (m.relinkClock > 0.25) { m.relinkClock = 0; meshRelink(m); }
    for (i = 0; i < m.maxLinks; i++) {
        var sl = m.slots[i];
        sl.on = sl.alive ? Math.min(1, sl.on + dt * 0.7) : Math.max(0, sl.on - dt * 1.2);
        sl.hot = Math.max(0, sl.hot - dt * 0.6);
        if (!sl.alive && sl.on <= 0.01 && sl.hot <= 0.01) sl.a = -1;
    }
    m.uplink.on = Math.max(0, m.uplink.on - dt * 0.9);
    // start a message: left side -> right side, or a ground uplink -> far sat
    if (m.msgs.length < m.maxMsgs && r() < m.msgRate * dt) {
        var vis = [];
        for (i = 0; i < m.n; i++) if (s[i].x > 0.02 && s[i].x < 0.98) vis.push(i);
        if (vis.length > 3) {
            vis.sort(function (a, b) { return s[a].x - s[b].x; });
            m.colorIdx = 1 - m.colorIdx;
            var src, dst, up = false;
            if (m.ground && r() < m.uplinkP) {
                var best = -1, bd = 1e9;
                for (i = 0; i < vis.length; i++) {
                    var dd = Math.abs(s[vis[i]].x - m.ground.x);
                    if (dd < bd) { bd = dd; best = vis[i]; }
                }
                src = best; up = true;
                dst = s[best].x > 0.5 ? vis[Math.floor(r() * 3)] : vis[vis.length - 1 - Math.floor(r() * 3)];
            } else {
                var fwd = r() < 0.5, lo = vis.slice(0, 3), hi = vis.slice(-3);
                src = (fwd ? lo : hi)[Math.floor(r() * 3)];
                dst = (fwd ? hi : lo)[Math.floor(r() * 3)];
            }
            var path = meshPath(m, src, dst);
            if (!path) m.noPath++;
            if (path && path.length > 1) {
                m.msgs.push({ path: path, at: 0, clock: up ? -0.35 : 0, color: m.colorIdx });
                if (up) { m.uplink.on = 1; m.uplink.sat = src; m.uplink.color = m.colorIdx; }
                else s[src].glint = 1;
            }
        }
    }
    for (var k = m.msgs.length - 1; k >= 0; k--) {
        var msg = m.msgs[k];
        msg.clock += dt;
        if (msg.clock >= 0 && msg.at === 0 && s[msg.path[0]].glint < 0.5) s[msg.path[0]].glint = 1;
        while (msg.clock >= m.hopEvery && msg.at < msg.path.length - 1) {
            msg.clock -= m.hopEvery;
            var a = msg.path[msg.at], b = msg.path[msg.at + 1];
            var key = Math.min(a, b) + "-" + Math.max(a, b);
            if (m.edges[key] === undefined) { msg.at = msg.path.length; break; }   // link broke: drop
            var slt = m.slots[m.edges[key]];
            slt.hot = 1; slt.color = msg.color;
            s[b].glint = 1;
            msg.at++;
        }
        if (msg.at >= msg.path.length - 1) {
            if (msg.at === msg.path.length - 1) m.delivered++; else m.dropped++;
            m.msgs.splice(k, 1);
        }
    }
}


// ------------------------------------------------------------------ wind
// Slow breeze plus random gusts; value ~0.1..1.6, positive = blowing right.
function createWind(o) {
    var r = makeRng(o.seed || 12);
    return { rng: r, t: 0, gust: 0, target: 0, gustT: 0, next: o.firstGust || 6 + r() * 8, value: 0.25, gusts: 0 };
}
function stepWind(w, dt) {
    var ev = false;
    w.t += dt; w.next -= dt;
    if (w.next <= 0) {
        // gentle puffs only (user: no violent wind)
        w.target = 0.06 + w.rng() * 0.08; w.gustT = 2 + w.rng() * 3;
        w.next = 10 + w.rng() * 20; w.gusts++; ev = true;
    }
    if (w.gustT > 0) { w.gustT -= dt; w.gust += (w.target - w.gust) * Math.min(1, dt * 2.5); }
    else w.gust += -w.gust * Math.min(1, dt * 0.8);
    w.value = 0.22 + 0.06 * Math.sin(w.t * 0.21) + 0.03 * Math.sin(w.t * 0.77 + 1) + w.gust;
    return ev;
}

// ------------------------------------------------------------------ pigeons
// Pigeons pecking around a spot (the bin); they flee when someone walks close
// and come back later.
function createPigeons(o) {
    var r = makeRng(o.seed || 13), P = { rng: r, home: o.homeX || 0.4, railHy: o.railHy || 0.063, birds: [], scares: 0, perches: 0 };
    var nG = o.n === undefined ? 2 : o.n, nR = o.rail === undefined ? 2 : o.rail, nT = o.tree || 0;
    P.treeSpots = [];
    for (var i = 0; i < nG + nR + nT; i++) {
        var rail = i >= nG && i < nG + nR, tree = i >= nG + nR;
        var b = { rail: rail, home: rail ? 0.12 + r() * 0.76 : P.home, x: 0, hy: rail ? P.railHy : 0,
                  baseHy: rail ? P.railHy : 0, state: "peck", timer: r() * 2, face: r() < 0.5 ? -1 : 1,
                  peck: 0, flap: 0, vx: 0, vy: 0, tx: 0, hop: 0 };
        b.x = b.home + (r() - 0.5) * 0.04;
        if (rail && r() < 0.5) { b.state = "away"; b.timer = 3 + r() * 10; }
        if (tree) { b.tree = true; b.spot = i - nG - nR; b.state = "away"; b.timer = 2 + r() * 12; b.stay = 0; }
        P.birds.push(b);
    }
    return P;
}
// Small birds that fly in and sit on the tree branches (P.treeSpots is set by
// the scene each tick: live branch points, x fraction of width, hy above ground).
function stepTreeBird(P, p, dt) {
    var r = P.rng, S = P.treeSpots, sp = S.length ? S[p.spot % S.length] : null;
    if (sp) { p.baseHy = sp.hy; }
    switch (p.state) {
    case "peck":
        if (!sp) { p.state = "away"; p.timer = 5; break; }
        p.x = sp.x; p.hy = sp.hy;
        p.stay -= dt; p.timer -= dt;
        if (p.timer <= 0) {
            var q = r();
            if (q < 0.4) p.peck = 1; else if (q < 0.7) p.face = -p.face;
            p.timer = 0.6 + r() * 1.6;
        }
        if (p.stay <= 0) {
            p.state = "fly"; p.face = r() < 0.5 ? -1 : 1;
            p.vx = p.face * (0.08 + r() * 0.05); p.vy = 0.08 + r() * 0.05;
        }
        break;
    case "fly":
        p.flap += dt * 28;
        p.x += p.vx * dt; p.hy += p.vy * dt; p.vy += 0.03 * dt;
        if (p.x < -0.05 || p.x > 1.05 || p.hy > 0.7) { p.state = "away"; p.timer = 10 + r() * 25; }
        break;
    case "away":
        p.timer -= dt;
        if (p.timer <= 0 && sp) {
            var taken = {};
            for (var j = 0; j < P.birds.length; j++) if (P.birds[j] !== p && P.birds[j].tree && P.birds[j].state !== "away") taken[P.birds[j].spot % S.length] = 1;
            var tries = 0;
            do { p.spot = Math.floor(r() * S.length); } while (taken[p.spot] && ++tries < 6);
            sp = S[p.spot];
            p.state = "land"; p.x = sp.x + 0.3 + r() * 0.15; p.hy = sp.hy + 0.25;
        }
        break;
    case "land":
        p.flap += dt * 22;
        var k = Math.min(1, dt * 1.1);
        p.x += (sp.x - p.x) * k; p.hy += (sp.hy - p.hy) * k * 1.2;
        p.face = sp.x > p.x ? 1 : -1;
        if (Math.abs(sp.x - p.x) < 0.004 && Math.abs(sp.hy - p.hy) < 0.004) {
            p.x = sp.x; p.hy = sp.hy; p.state = "peck"; p.timer = 0.5; p.stay = 12 + r() * 30; P.perches++;
        }
        break;
    }
}
function stepPigeons(P, dt, agents) {
    var r = P.rng;
    for (var i = 0; i < P.birds.length; i++) {
        var p = P.birds[i];
        p.peck = Math.max(0, p.peck - dt * 3);
        if (p.tree) { stepTreeBird(P, p, dt); continue; }
        if (p.state === "peck" || p.state === "hop") {
            for (var j = 0; agents && j < agents.length; j++) {
                var a = agents[j];
                if (a.state === "off" || a.lane > 0.75) continue;
                var close = (a.cyclist ? 0.08 : 0.045) * (p.rail ? (a.lane < 0.35 ? 0.8 : 0) : 1);
                if (Math.abs(a.x - p.x) < close) {
                    p.state = "fly"; p.vx = (p.x < a.x ? -1 : 1) * (0.1 + r() * 0.05); p.vy = 0.1 + r() * 0.05;
                    p.face = p.vx > 0 ? 1 : -1; P.scares++; break;
                }
            }
        }
        switch (p.state) {
        case "peck":
            p.timer -= dt;
            if (p.timer <= 0) {
                var q = r();
                if (q < (p.rail ? 0.3 : 0.5)) { p.peck = 1; p.timer = 0.4 + r() * 0.9; }      // on the rail: preen
                else if (q < (p.rail ? 0.5 : 0.85)) { p.state = "hop"; p.tx = p.home + (r() - 0.5) * (p.rail ? 0.03 : 0.07); p.face = p.tx > p.x ? 1 : -1; }
                else { p.face = -p.face; p.timer = 0.5 + r(); }
            }
            break;
        case "hop":
            p.hop += dt * 14;
            p.hy = p.baseHy + 0.004 * Math.abs(Math.sin(p.hop));
            var d = p.tx - p.x, stp = 0.025 * dt;
            if (Math.abs(d) <= stp) { p.x = p.tx; p.hy = p.baseHy; p.state = "peck"; p.timer = 0.3 + r(); }
            else p.x += d > 0 ? stp : -stp;
            break;
        case "fly":
            p.flap += dt * 28;
            p.x += p.vx * dt; p.hy += p.vy * dt; p.vy += 0.04 * dt;
            if (p.x < -0.05 || p.x > 1.05 || p.hy > 0.6) { p.state = "away"; p.timer = 12 + r() * 15; }
            break;
        case "away":
            p.timer -= dt;
            if (p.timer <= 0) {
                var side = r() < 0.5 ? -1 : 1;
                if (p.rail) p.home = 0.12 + r() * 0.76;
                p.state = "land"; p.x = p.home + side * 0.35; p.hy = 0.3;
                p.tx = p.home + (r() - 0.5) * (p.rail ? 0.01 : 0.05); p.face = p.tx > p.x ? 1 : -1;
            }
            break;
        case "land":
            p.flap += dt * 22;
            var k = Math.min(1, dt * 0.9);
            p.x += (p.tx - p.x) * k; p.hy += (p.baseHy - p.hy) * k * 1.2;
            if (Math.abs(p.tx - p.x) < 0.004 && Math.abs(p.hy - p.baseHy) < 0.003) {
                p.hy = p.baseHy; p.state = "peck"; p.timer = 1; if (p.rail) P.perches++;
            }
            break;
        }
    }
}

// ------------------------------------------------------------------ plane
// One airliner crossing now and then, slight climb, leaves a contrail.
function createPlane(o) {
    var r = makeRng(o.seed || 5);
    var p = { rng: r, yMin: o.yMin || 0.14, yMax: o.yMax || 0.32, speed: o.speed || 0.022,
              waitMin: o.waitMin || 25, waitMax: o.waitMax || 80, x: -1, y: 0, x0: 0, dir: 1,
              climb: 0, active: false, wait: o.startActive === false ? 8 : 0, trailFade: 0, crossings: 0, t: 0 };
    if (o.startActive !== false) startPlane(p, true);
    return p;
}
function startPlane(p, inside) {
    var r = p.rng;
    p.dir = r() < 0.5 ? -1 : 1;
    p.x0 = p.dir > 0 ? -0.04 : 1.04;
    p.x = inside ? 0.2 + r() * 0.4 : p.x0;
    if (inside && p.dir < 0) p.x = 1 - p.x;
    p.y = p.yMin + r() * (p.yMax - p.yMin);
    p.y0 = p.y;
    p.climb = -(0.002 + r() * 0.004);
    p.active = true; p.trailFade = 1;
    if (inside) p.y0 = p.y - p.climb * Math.abs(p.x - p.x0) / p.speed;
}
function stepPlane(p, dt) {
    p.t += dt;
    if (!p.active) {
        p.trailFade = Math.max(0, p.trailFade - dt / 12);
        p.wait -= dt;
        if (p.wait <= 0) startPlane(p, false);
        return;
    }
    p.x += p.dir * p.speed * dt;
    p.y += p.climb * dt;
    if (p.x < -0.06 || p.x > 1.06) {
        p.active = false; p.crossings++;
        p.wait = p.waitMin + p.rng() * (p.waitMax - p.waitMin);
    }
}

// ------------------------------------------------------------------ train
// Commuter train crossing on the viaduct.
function createTrain(o) {
    var r = makeRng(o.seed || 6);
    var t = { rng: r, cars: o.cars || 6, carLen: o.carLen || 0.075, speed: o.speed || 0.16,
              waitMin: o.waitMin || 18, waitMax: o.waitMax || 50, x: -10, dir: 1, active: false,
              wait: o.firstWait === undefined ? 6 : o.firstWait, passes: 0 };
    return t;
}
function stepTrain(t, dt) {
    if (!t.active) {
        t.wait -= dt;
        if (t.wait <= 0) {
            t.dir = t.rng() < 0.5 ? -1 : 1;
            var L = t.cars * t.carLen;
            t.x = t.dir > 0 ? -L - 0.02 : 1.02;          // x = left edge of the train
            t.active = true;
        }
        return;
    }
    t.x += t.dir * t.speed * dt;
    var L2 = t.cars * t.carLen;
    if ((t.dir > 0 && t.x > 1.02) || (t.dir < 0 && t.x < -L2 - 0.02)) {
        t.active = false; t.passes++;
        t.wait = t.waitMin + t.rng() * (t.waitMax - t.waitMin);
    }
}

if (typeof module !== "undefined") {
    module.exports = { makeRng: makeRng, clamp: clamp, createFlock: createFlock, stepFlock: stepFlock,
                       spawnFlock: spawnFlock, createCrowd: createCrowd, stepCrowd: stepCrowd,
                       createFlicker: createFlicker, stepFlicker: stepFlicker,
                       createTraffic: createTraffic, stepTraffic: stepTraffic, createHover: createHover, stepHover: stepHover,
                       createDrones: createDrones, stepDrones: stepDrones, stepWindows: stepWindows,
                       createSatTrain: createSatTrain, stepSatTrain: stepSatTrain, createSatMesh: createSatMesh, stepSatMesh: stepSatMesh, createPlane: createPlane,
                       stepPlane: stepPlane, createWind: createWind, stepWind: stepWind, createPigeons: createPigeons, stepPigeons: stepPigeons, createTrain: createTrain, stepTrain: stepTrain,
                       STATES: { WALK: WALK, TO_VEND: TO_VEND, BUY: BUY, LEAN: LEAN, CHAT: CHAT, OFF: OFF, WATCH: WATCH, PHOTO: PHOTO } };
}
