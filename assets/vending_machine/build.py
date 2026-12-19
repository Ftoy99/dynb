"""Dynamic wallpaper: vending machine asset, style matched to the user's wallpaper (~/bg/bg.jpg):
anime dusk, navy body, glowing front, pink rim light.
Run: flatpak run --filesystem=<this dir> org.blender.Blender -b --python build.py -- <this dir>
Outputs: vending_machine.glb, vending_machine.png (3/4 sprite), vending_machine_front.png (straight-on, like the wallpaper), vending_machine_pixel.png, vending_machine.blend
"""
import bpy, sys, math, random
import numpy as np

OUT = sys.argv[sys.argv.index("--") + 1]
random.seed(7)

bpy.ops.wm.read_factory_settings(use_empty=True)
sc = bpy.context.scene

def lin(h):
    h = h.lstrip("#")
    c = [int(h[i:i + 2], 16) / 255 for i in (0, 2, 4)]
    return tuple(((x + 0.055) / 1.055) ** 2.4 if x > 0.04045 else x / 12.92 for x in c) + (1.0,)

# ---------- materials ----------
def toon(name, base, shadow, rim=None):
    m = bpy.data.materials.new(name); m.use_nodes = True
    nt = m.node_tree; n = nt.nodes; l = nt.links; n.clear()
    out = n.new("ShaderNodeOutputMaterial")
    bsdf = n.new("ShaderNodeBsdfDiffuse")
    s2r = n.new("ShaderNodeShaderToRGB")
    ramp = n.new("ShaderNodeValToRGB")
    ramp.color_ramp.interpolation = "CONSTANT"
    e = ramp.color_ramp.elements
    e[0].position, e[0].color = 0.0, lin(shadow)
    e[1].position, e[1].color = 0.08, lin(base)
    if rim:
        r = e.new(0.55); r.color = lin(rim)
    em = n.new("ShaderNodeEmission")
    l.new(bsdf.outputs[0], s2r.inputs[0]); l.new(s2r.outputs[0], ramp.inputs[0])
    l.new(ramp.outputs[0], em.inputs[0]); l.new(em.outputs[0], out.inputs[0])
    return m

def glow(name, col, strength=2.0):
    m = bpy.data.materials.new(name); m.use_nodes = True
    n = m.node_tree.nodes; n.clear()
    out = n.new("ShaderNodeOutputMaterial"); em = n.new("ShaderNodeEmission")
    em.inputs[0].default_value = lin(col); em.inputs[1].default_value = strength
    m.node_tree.links.new(em.outputs[0], out.inputs[0])
    return m

M_BODY = toon("body", "#2a3266", "#161a3c", "#e86fb0")
M_TRIM = toon("trim", "#1b2048", "#0e1128", "#c45aa0")
M_HOLE = toon("hole", "#0b0d1e", "#05060f")
M_PANEL = toon("panel", "#3a447e", "#232a58", "#f08cc4")
M_BACK = glow("backlight", "#cfe6ff", 1.6)
M_HEAD = glow("header", "#ff8cc6", 1.6)
M_BTN = glow("button", "#7ff0ff", 3.0)
M_BTN2 = glow("button_red", "#ff5a8a", 3.0)
M_SHELF = toon("shelf", "#9aa8d8", "#6a76b0")
BOTTLE_COLS = ["#ff4f8b", "#4fb3ff", "#ffffff", "#3fe0c5", "#ff8a3d", "#c86bff", "#ffd84f", "#e8344e"]
M_BOTTLES = [toon(f"bottle{i}", c, "#" + "".join(f"{int(int(c[j:j+2],16)*0.6):02x}" for j in (1, 3, 5)))
             for i, c in enumerate(BOTTLE_COLS)]
M_CAP = toon("cap", "#eef2ff", "#9aa3c8")
M_GLASS = bpy.data.materials.new("glass"); M_GLASS.use_nodes = True
gn = M_GLASS.node_tree.nodes; gn.clear()
go = gn.new("ShaderNodeOutputMaterial"); gm = gn.new("ShaderNodeMixShader")
gt = gn.new("ShaderNodeBsdfTransparent"); ge = gn.new("ShaderNodeEmission")
ge.inputs[0].default_value = lin("#bfe0ff"); gm.inputs[0].default_value = 0.12
M_GLASS.node_tree.links.new(gt.outputs[0], gm.inputs[1]); M_GLASS.node_tree.links.new(ge.outputs[0], gm.inputs[2])
M_GLASS.node_tree.links.new(gm.outputs[0], go.inputs[0])
if hasattr(M_GLASS, "surface_render_method"): M_GLASS.surface_render_method = "BLENDED"
else: M_GLASS.blend_method = "BLEND"

# ---------- geometry helpers ----------
def box(name, size, loc, mat, bevel=0.0):
    bpy.ops.mesh.primitive_cube_add(location=loc)
    o = bpy.context.object; o.name = name
    o.scale = (size[0] / 2, size[1] / 2, size[2] / 2)
    bpy.ops.object.transform_apply(scale=True)
    if bevel:
        b = o.modifiers.new("bev", "BEVEL"); b.width = bevel; b.segments = 2
    o.data.materials.append(mat)
    return o

def cyl(name, r, h, loc, mat, verts=12):
    bpy.ops.mesh.primitive_cylinder_add(radius=r, depth=h, location=loc, vertices=verts)
    o = bpy.context.object; o.name = name; o.data.materials.append(mat)
    bpy.ops.object.shade_smooth()
    return o

# Dimensions (m). Front faces -Y.
W, D, H = 0.95, 0.75, 1.85
parts = []
parts.append(box("body", (W, D, H), (0, 0, H / 2), M_BODY, 0.02))
parts.append(box("base", (W + 0.04, D + 0.04, 0.08), (0, 0, 0.04), M_TRIM, 0.01))
parts.append(box("roof", (W + 0.03, D + 0.03, 0.05), (0, 0, H + 0.025), M_TRIM, 0.01))
fy = -D / 2
# header light strip
parts.append(box("header", (W - 0.12, 0.02, 0.12), (0, fy - 0.005, H - 0.12), M_HEAD))
# display window: recess + backlight + glass
WX0, WX1, WZ0, WZ1 = -W / 2 + 0.06, W / 2 - 0.26, 0.78, H - 0.22
ww, wh = WX1 - WX0, WZ1 - WZ0; wcx, wcz = (WX0 + WX1) / 2, (WZ0 + WZ1) / 2
cut = box("cut", (ww, 0.3, wh), (wcx, fy + 0.13, wcz), M_HOLE)
bod = bpy.data.objects["body"]
bm = bod.modifiers.new("win", "BOOLEAN"); bm.object = cut; bm.operation = "DIFFERENCE"
bpy.context.view_layer.objects.active = bod; bpy.ops.object.modifier_move_to_index(modifier="win", index=0)
bpy.ops.object.modifier_apply(modifier="win"); bpy.data.objects.remove(cut)
for nm, sz, lc in (("fr_t", (ww + 0.06, 0.03, 0.03), (wcx, fy - 0.006, WZ1 + 0.015)),
                   ("fr_b", (ww + 0.06, 0.03, 0.03), (wcx, fy - 0.006, WZ0 - 0.015)),
                   ("fr_l", (0.03, 0.03, wh), (WX0 - 0.015, fy - 0.006, wcz)),
                   ("fr_r", (0.03, 0.03, wh), (WX1 + 0.015, fy - 0.006, wcz))):
    parts.append(box(nm, sz, lc, M_TRIM))
parts.append(box("window_back", (ww, 0.01, wh), (wcx, fy + 0.25, wcz), M_BACK))
# cut window by putting a hole box (visually) - simple: inner sides
parts.append(box("win_top", (ww, 0.26, 0.01), (wcx, fy + 0.13, WZ1 - 0.005), M_BACK))
# shelves + bottles
ROWS, COLS = 4, 6
for r in range(ROWS):
    z0 = WZ0 + 0.03 + r * (wh / ROWS)
    parts.append(box(f"shelf{r}", (ww, 0.24, 0.015), (wcx, fy + 0.12, z0), M_SHELF))
    parts.append(box(f"price{r}", (ww, 0.005, 0.03), (wcx, fy - 0.0, z0 - 0.005), M_BTN))
    for c in range(COLS):
        x = WX0 + (c + 0.5) * ww / COLS
        mat = random.choice(M_BOTTLES)
        hgt = random.choice([0.18, 0.2, 0.22, 0.14])
        rad = 0.032 if hgt > 0.15 else 0.04
        parts.append(cyl(f"b{r}{c}", rad, hgt, (x, fy + 0.09, z0 + hgt / 2 + 0.01), mat))
        parts.append(cyl(f"cap{r}{c}", rad * 0.55, 0.03, (x, fy + 0.09, z0 + hgt + 0.025), M_CAP, 8))
# glass covering the window cavity
bpy.ops.mesh.primitive_plane_add(size=1, location=(wcx, fy - 0.012, wcz), rotation=(math.pi / 2, 0, 0))
g = bpy.context.object; g.name = "glass"; g.scale = (ww, wh, 1); bpy.ops.object.transform_apply(scale=True)
g.data.materials.append(M_GLASS); parts.append(g)
# hide body front inside window: body front is solid; push window recess by covering with dark plate behind bottles -> body interior ok
# right control column
cx = W / 2 - 0.13
parts.append(box("ctrl_panel", (0.2, 0.02, 0.9), (cx, fy - 0.005, 1.15), M_PANEL, 0.005))
parts.append(box("coin_slot", (0.05, 0.02, 0.12), (cx, fy - 0.017, 1.35), M_HOLE))
parts.append(box("bill_slot", (0.12, 0.02, 0.025), (cx, fy - 0.017, 1.2), M_HOLE))
parts.append(box("screen", (0.14, 0.02, 0.07), (cx, fy - 0.017, 1.48), M_BTN))
for i in range(3):
    parts.append(box(f"keypad{i}", (0.03, 0.02, 0.03), (cx - 0.04 + i * 0.04, fy - 0.017, 1.05), M_BTN2 if i == 2 else M_BTN))
parts.append(box("coin_return", (0.08, 0.03, 0.06), (cx, fy - 0.02, 0.85), M_HOLE))
# select buttons row under window
for c in range(COLS):
    x = WX0 + (c + 0.5) * ww / COLS
    parts.append(box(f"sel{c}", (0.05, 0.02, 0.025), (x, fy - 0.01, WZ0 - 0.07), M_BTN2 if c % 3 == 0 else M_BTN))
# dispense bay
parts.append(box("bay_frame", (W - 0.3, 0.02, 0.26), (-0.1, fy - 0.005, 0.32), M_TRIM, 0.01))
parts.append(box("bay", (W - 0.36, 0.03, 0.18), (-0.1, fy - 0.012, 0.32), M_HOLE))
parts.append(box("bay_flap", (W - 0.36, 0.01, 0.05), (-0.1, fy - 0.03, 0.39), M_PANEL))
# side stickers/vents
for i in range(5):
    parts.append(box(f"vent{i}", (0.005, 0.35, 0.015), (W / 2 + 0.002, 0.1, 0.3 + i * 0.04), M_TRIM))
parts.append(box("side_logo", (0.006, 0.45, 0.5), (W / 2 + 0.003, 0.0, 1.25), M_PANEL))

# ---------- lights / world ----------
world = bpy.data.worlds.new("w"); sc.world = world; world.use_nodes = True
world.node_tree.nodes["Background"].inputs[0].default_value = lin("#5a4f9a")
world.node_tree.nodes["Background"].inputs[1].default_value = 0.15
def light(kind, loc, rot, energy, col, size=1.0):
    d = bpy.data.lights.new(kind, kind); d.energy = energy; d.color = lin(col)[:3]
    if kind == "AREA": d.size = size
    o = bpy.data.objects.new(kind, d); sc.collection.objects.link(o)
    o.location = loc; o.rotation_euler = rot
    return o
light("SUN", (0, 0, 5), (math.radians(55), 0, math.radians(-35)), 0.35, "#b8c8ff")
rim = light("AREA", (-1.6, 1.4, 2.0), (0, 0, 0), 600, "#ff6fb5", 1.5)  # pink rim from back-left
_t = bpy.data.objects.new("rim_tgt", None); sc.collection.objects.link(_t); _t.location = (0, 0, 1.0)
_c = rim.constraints.new("TRACK_TO"); _c.target = _t; _c.track_axis = "TRACK_NEGATIVE_Z"; _c.up_axis = "UP_Y"  # pink rim from back-left
light("POINT", (wcx, fy - 0.7, wcz), (0, 0, 0), 6, "#cfe6ff")  # glow spill on front

# ---------- export glb (geometry only) ----------
bpy.ops.export_scene.gltf(filepath=f"{OUT}/vending_machine.glb", export_lights=False, export_cameras=False)

# ---------- camera: orthographic 3/4 for 2.5D sprite ----------
cam_d = bpy.data.cameras.new("cam"); cam_d.type = "ORTHO"; cam_d.ortho_scale = 2.35
cam = bpy.data.objects.new("cam", cam_d); sc.collection.objects.link(cam); sc.camera = cam
cam.location = (2.4, -4.2, 2.35)
tgt = bpy.data.objects.new("tgt", None); sc.collection.objects.link(tgt); tgt.location = (0, 0, 0.95)
c = cam.constraints.new("TRACK_TO"); c.target = tgt; c.track_axis = "TRACK_NEGATIVE_Z"; c.up_axis = "UP_Y"

engines = bpy.types.RenderSettings.bl_rna.properties["engine"].enum_items.keys()
sc.render.engine = "BLENDER_EEVEE_NEXT" if "BLENDER_EEVEE_NEXT" in engines else "BLENDER_EEVEE"
ee = sc.eevee
for attr, val in (("use_bloom", True), ("use_gtao", True)):
    if hasattr(ee, attr): setattr(ee, attr, val)
sc.render.film_transparent = True
sc.view_settings.view_transform = "Standard"
sc.render.image_settings.file_format = "PNG"; sc.render.image_settings.color_mode = "RGBA"
# outlines (Freestyle) for the anime silhouette look
sc.render.use_freestyle = True; sc.render.line_thickness_mode = "ABSOLUTE"; sc.render.line_thickness = 2.0
fs = bpy.context.view_layer.freestyle_settings
lset = fs.linesets[0] if len(fs.linesets) else fs.linesets.new("outline")
if lset.linestyle is None: lset.linestyle = bpy.data.linestyles.new("outline")
ls = lset.linestyle
ls.color = lin("#0b0d24")[:3]

sc.render.resolution_x, sc.render.resolution_y = 1024, 1536
sc.render.filepath = f"{OUT}/vending_machine.png"
bpy.ops.render.render(write_still=True)

# front view, straight-on like the wallpaper
cam.location = (0, -6, 0.95)
sc.render.filepath = f"{OUT}/vending_machine_front.png"
bpy.ops.render.render(write_still=True)
cam.location = (2.4, -4.2, 2.35)

# ---------- pixel art variant: low-res render, nearest upscale, palette quantize ----------
PX, PY, UP = 64, 96, 8
sc.render.resolution_x, sc.render.resolution_y = PX, PY
sc.render.line_thickness = 0.6
sc.render.filter_size = 0.0
sc.render.filepath = f"{OUT}/_px_raw.png"
bpy.ops.render.render(write_still=True)
img = bpy.data.images.load(f"{OUT}/_px_raw.png")
a = np.array(img.pixels[:], dtype=np.float32).reshape(PY, PX, 4)
a[..., 3] = (a[..., 3] > 0.5).astype(np.float32)          # hard alpha
a[..., :3] = np.round(a[..., :3] * 7) / 7                   # posterize
big = np.repeat(np.repeat(a, UP, 0), UP, 1)
out = bpy.data.images.new("px", PX * UP, PY * UP, alpha=True)
out.pixels = big.ravel().tolist()
out.filepath_raw = f"{OUT}/vending_machine_pixel.png"; out.file_format = "PNG"; out.save()
import os; os.remove(f"{OUT}/_px_raw.png")

bpy.ops.wm.save_as_mainfile(filepath=f"{OUT}/vending_machine.blend")
print("BUILD_OK")
