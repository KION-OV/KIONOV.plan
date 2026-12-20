"""Private lokale Brücke zu Blender. Es werden nur Daten aus dem Rust-Bildkern gelesen."""
import sys
import json
from pathlib import Path
import math
import bpy
import numpy as np
from mathutils import Matrix, Vector
from bpy_extras.object_utils import world_to_camera_view

base = Path(sys.argv[-1])


def node(g, kind, x=0, y=0):
    a = g.nodes.new(kind)
    a.location = (x, y)
    return a


def link(g, a, ak, b, bk):
    g.links.new(a.outputs[ak], b.inputs[bk])


def rgb(v, gain=1.0):
    return (*[c * gain for c in v[:3]], 1.0)


def ramp(g, colors, x=0, y=0):
    n = node(g, "ShaderNodeValToRGB", x, y)
    e = n.color_ramp.elements
    e[0].position, e[0].color = colors[0]
    e[1].position, e[1].color = colors[-1]
    for t, c in colors[1:-1]:
        e.new(t).color = c
    return n


def configure(d):
    if bpy.app.version < (4, 4, 0):
        raise ValueError("Blender ab 4.4 erforderlich")
    if not bpy.app.build_options.cycles:
        raise ValueError("Cycles fehlt in dieser Installation")
    if d["clean"]:
        import _cycles
        if not getattr(_cycles, "with_openimagedenoise", False):
            raise ValueError("Open Image Denoise ist hier nicht verfügbar")
    bpy.ops.wm.read_factory_settings(use_empty=True)
    s = bpy.context.scene
    s.name = "KIONOV.plan"
    s["KIONOV_geometry_sha256"] = d["geometry"]
    s.render.engine = "CYCLES"
    s.render.resolution_x, s.render.resolution_y = d["size"]
    s.render.resolution_percentage = 100
    s.render.pixel_aspect_x = 1
    s.render.pixel_aspect_y = 1
    s.render.threads_mode = "FIXED"
    s.render.threads = d["threads"]
    s.render.image_settings.file_format = "PNG"
    s.render.image_settings.color_mode = "RGBA"
    s.render.image_settings.color_depth = "8"
    s.render.image_settings.compression = 35
    s.render.film_transparent = False
    s.render.use_file_extension = True
    s.render.use_stamp = False
    s.cycles.device = "CPU"
    s.cycles.samples = d["samples"]
    s.cycles.preview_samples = min(16, d["samples"])
    s.cycles.seed = 31415
    s.cycles.use_animated_seed = False
    s.cycles.use_adaptive_sampling = False
    s.cycles.max_bounces = 6
    s.cycles.glossy_bounces = 3
    s.cycles.diffuse_bounces = 3
    s.cycles.transmission_bounces = 6
    s.cycles.transparent_max_bounces = 12
    s.cycles.sample_clamp_indirect = 4
    s.cycles.use_denoising = d["clean"]
    if d["clean"]:
        s.cycles.denoiser = "OPENIMAGEDENOISE"
        s.cycles.denoising_input_passes = "RGB_ALBEDO_NORMAL"
        s.cycles.denoising_prefilter = "ACCURATE"
        if hasattr(s.cycles, "denoising_use_gpu"):
            s.cycles.denoising_use_gpu = False
    s.view_settings.view_transform = "AgX"
    s.view_settings.look = "AgX - Medium High Contrast"
    s.view_settings.exposure = d["recipe"]["ev"]
    s.view_settings.gamma = 1.0
    s.unit_settings.system = "METRIC"
    s.unit_settings.scale_length = 1.0
    bpy.context.preferences.filepaths.save_version = 0
    return s


def camera(s, d):
    f = d["frame"]
    data = bpy.data.cameras.new("Architekturkamera")
    obj = bpy.data.objects.new("Architekturkamera", data)
    s.collection.objects.link(obj)
    data.type = "ORTHO" if f["orthographic"] else "PERSP"
    data.sensor_fit = "HORIZONTAL"
    data.sensor_width = 36.0
    data.clip_start = 0.01
    data.clip_end = 2000000.
    if f["orthographic"]:
        data.ortho_scale = f["width"]
    else:
        data.lens = 36.0 / f["width"]
    data.shift_x, data.shift_y = f["shift"]
    m = Matrix((Vector(f["right"]), Vector(f["up"]), -Vector(f["forward"]))).transposed().to_4x4()
    m.translation = Vector(f["eye"])
    obj.matrix_world = m
    s.camera = obj
    bpy.context.view_layer.update()
    return obj


def check_camera(s, d, cam, mesh):
    w, h = d["size"]
    maximum = 0.
    for i, x, y in d["witness"]:
        # Auswertung an den von Blender eingelesenen Netzpunkten.
        co = mesh.vertices[i].co
        target = world_to_camera_view(s, cam, co)
        delta = math.hypot((target.x - x)*w, (1.0 - target.y - y)*h)
        if not math.isfinite(delta) or target.z < 0:
            raise ValueError("Kontrollpunkt außerhalb der Kamera")
        maximum = max(maximum, delta)
    print("KIONOV Kamera", len(d["witness"]), maximum, flush=True)
    if maximum > 0.75:
        raise ValueError("Kamerastand um %.3f Pixel versetzt" % maximum)
    return maximum


def scenery(g, xyz, generated, sky, d):
    # Die frei berechnete Kulisse wird für Sicht- und Spiegelstrahlen verwendet.
    # Sie ergänzt das Licht des Himmels, sie ist kein Vermessungsergebnis.
    info = d["backdrop"]
    width, height = info["pixels"]
    if [width,height] != [8192,704]:
        raise ValueError("Größe der Landschaft ungültig")
    texels = np.fromfile(base / "Umfeld.rgba", dtype=np.uint8)
    if texels.size != width*height*4:
        raise ValueError("Unvollständige Landschaft")
    pixels=texels.reshape((-1, 4)).astype(np.float32)/255.
    pixels[:,:3] *= pixels[:,:3]
    pixels[:,:3] *= np.array(info["gain"], dtype=np.float32)
    pixels[:,:3] *= 1.32
    # Für die drei unteren Reihen des Wolkenhimmels ist kein Überlauf gewünscht.
    pixels[:,3] *= np.repeat(np.minimum(np.arange(height)/26.,1.),width)
    im=bpy.data.images.new("Voralpen · fiktive Kulisse",width=width,height=height,
                           alpha=True,float_buffer=True)
    im.colorspace_settings.name="Non-Color"
    im.alpha_mode="CHANNEL_PACKED"
    im.pixels.foreach_set(pixels.ravel())
    im.update()
    if d["blend"]:
        im.pack()
    del pixels
    def mathop(name,x,y,one=None,two=None,third=None):
        n = node(g, "ShaderNodeMath", x,y)
        n.operation=name
        for i,k in enumerate((one,two,third)):
            if isinstance(k, tuple):
                link(g,k[0],k[1],n,i)
            elif k is not None:
                n.inputs[i].default_value=k
        return n
    angle=mathop("ARCTAN2",-600,-320,(xyz,"X"),(xyz,"Y"))
    u=mathop("MULTIPLY_ADD",-380,-280,(angle,0),1./math.tau,.5+.5/width)
    v=mathop("MULTIPLY_ADD",-380,-510,(xyz,"Z"),1280./height,106.5/height)
    a=mathop("MAXIMUM",-170,-505,(v,0),.5/height)
    b=mathop("MINIMUM",20,-500,(a,0),1.-.5/height)
    vec=node(g,"ShaderNodeCombineXYZ",220,-330)
    link(g,u,0,vec,"X")
    link(g,b,0,vec,"Y")
    img=node(g,"ShaderNodeTexImage",420,-285)
    img.image=im
    img.interpolation="Linear"
    img.extension="REPEAT"
    link(g,vec,0,img,"Vector")
    beams=node(g,"ShaderNodeLightPath",170,-780)
    camera=mathop("MAXIMUM",420,-730,(beams,"Is Camera Ray"),(beams,"Is Glossy Ray"))
    direct=mathop("MAXIMUM",610,-720,(camera,0),(beams,"Is Transmission Ray"))
    mask=mathop("MULTIPLY",810,-430,(direct,0),(img,"Alpha"))
    blend=node(g,"ShaderNodeMixRGB",1020,15)
    link(g,mask,0,blend,0)
    link(g,sky,"Color",blend,1)
    link(g,img,"Color",blend,2)
    return blend


def inner_light(g, glow, warmth):
    # Unterschiedliche Leuchtdichte über die Breite der Scheibe.
    pt=node(g,"ShaderNodeNewGeometry",-1390,-460)
    scale=node(g,"ShaderNodeVectorMath",-1170,-430)
    scale.operation="MULTIPLY"
    scale.inputs[1].default_value=(1.15,1.15,.36)
    link(g,pt,"Position",scale,0)
    field=node(g,"ShaderNodeTexNoise",-950,-460)
    field.inputs["Scale"].default_value=1.07
    field.inputs["Detail"].default_value=2.
    link(g,scale,0,field,0)
    curtain=node(g,"ShaderNodeTexNoise",-952,-790)
    curtain.inputs["Scale"].default_value=9.
    curtain.inputs["Detail"].default_value=3.
    link(g,scale,0,curtain,0)
    combine=node(g,"ShaderNodeMath",-728,-580)
    combine.operation="MULTIPLY_ADD"
    combine.inputs[1].default_value=.31
    link(g,curtain,"Fac",combine,0)
    link(g,field,"Fac",combine,2)
    hue=ramp(g,[(.24,(.101,.054,.029,1.)),(.74,(1.,.51,.19,1.)),(.95,(1.,.77,.51,1.))],-475,-480)
    link(g,combine,0,hue,"Fac")
    link(g,hue,0,glow,"Color")
    glow.inputs["Strength"].default_value=1.5*warmth


def world(s, d):
    studio = d["style"][0] == 1
    light = d["style"][1]
    power = [6.4, 0.72, 4.2, 0.65][light]
    data = bpy.data.lights.new("Sonne", "SUN")
    sun = bpy.data.objects.new("Sonne", data)
    s.collection.objects.link(sun)
    sun.rotation_euler = (-Vector(d["sun"])).to_track_quat("-Z", "Y").to_euler()
    data.energy = power
    if light==3:
        # Die breite Lichtquelle füllt Schatten auf, nach Sonnenuntergang
        # ist keine helle Sonnenscheibe mehr im Glas zu sehen.
        sun.visible_glossy=False
    data.color = [(1., 0.9, 0.76), (1., 0.96, 0.88), (1., 0.52, 0.23), (0.50, 0.67, 1.)][light]
    data.angle = math.radians([2.4, 35., 3., 22.][light])
    s.world = bpy.data.worlds.new("Himmelslicht")
    s.world.use_nodes = True
    g = s.world.node_tree
    g.nodes.clear()
    tex = node(g, "ShaderNodeTexCoord", -860, 20)
    z = node(g, "ShaderNodeSeparateXYZ", -640, 20)
    link(g, tex, "Generated", z, 0)
    # Helligkeitsverlauf in der Welt bleibt beim Blickwechsel fest.
    a = [(1.85, 2.12, 2.35), (1.28, 1.36, 1.47), (3.4, 1.51, 0.57), (0.46, 0.465, 0.71)][light]
    b = [(0.23, 0.51, 1.13), (0.60, 0.75, 0.93), (0.22, 0.34, 0.78), (0.044, 0.113, 0.393)][light]
    if studio:
        a = b = (1.40, 1.36, 1.29)
    sky = ramp(g, [(0., rgb(a)), (.25 if light==3 else .4, rgb(b)), (1., rgb(b, .6))], -410, 20)
    link(g, z, "Z", sky, "Fac")
    if d["style"][0] == 4:
        sky=scenery(g,z,tex,sky,d)
    bg = node(g, "ShaderNodeBackground", 1280, 20)
    link(g, sky, "Color", bg, "Color")
    bg.inputs["Strength"].default_value = [0.85, 0.92, 0.65, 0.62][light]
    out = node(g, "ShaderNodeOutputWorld", 1530, 20)
    link(g, bg, 0, out, "Surface")


def glass(g, out, d):
    clear = node(g, "ShaderNodeBsdfTransparent", -350, 230)
    clear.inputs["Color"].default_value = (0.76, 0.83, 0.88, 1.)
    sheen = node(g, "ShaderNodeBsdfPrincipled", -340, -20)
    sheen.inputs["Base Color"].default_value = (.58, .69, .74, 1.)
    sheen.inputs["Metallic"].default_value = 1.
    sheen.inputs["Roughness"].default_value = .048
    facing = node(g, "ShaderNodeFresnel", -850, 410)
    facing.inputs["IOR"].default_value = 1.52
    fresnel = node(g, "ShaderNodeMapRange", -540, 430)
    interior = d["recipe"]["camera"].get("foot") is not None
    fresnel.inputs["To Min"].default_value = .04 if interior else .18
    fresnel.inputs["To Max"].default_value = .96
    link(g, facing, 0, fresnel, 0)
    join = node(g, "ShaderNodeMixShader", 50, 180)
    link(g, fresnel, 0, join, 0)
    link(g, clear, 0, join, 1)
    link(g, sheen, 0, join, 2)
    warmth = d["recipe"]["paint"]["window_warmth"]
    if warmth and not interior:
        glow = node(g, "ShaderNodeEmission", 45, -90)
        glow.inputs["Color"].default_value = (1., .49, .19, 1.)
        inner_light(g,glow,warmth*(.22 if d["style"][1]==3 else .20))
        total = node(g, "ShaderNodeAddShader", 300, 240)
        link(g, join, 0, total, 0)
        link(g, glow, 0, total, 1)
        join = total
    link(g, join, 0, out, "Surface")


def mask_finish(g, out, base, coat, band):
    # Die Grenzen liegen im selben metrischen Weltkoordinatensystem
    # wie die Gebäudegeometrie. Öffnungen bleiben Teil des Meshes.
    coord = node(g, "ShaderNodeNewGeometry", -1730, 1870)
    axis = node(g, "ShaderNodeVectorMath", -1490, 1920)
    axis.operation = "DOT_PRODUCT"
    axis.inputs[1].default_value = (*band["axis"], 0.)
    link(g, coord, "Position", axis, 0)
    level = node(g, "ShaderNodeSeparateXYZ", -1490, 1500)
    link(g, coord, "Position", level, 0)

    def within(source, key, limits, y):
        pair = node(g, "ShaderNodeMath", -950, y)
        pair.operation = "MULTIPLY"
        for j, op in enumerate(("GREATER_THAN", "LESS_THAN")):
            side = node(g, "ShaderNodeMath", -1230, y + 100 - j * 235)
            side.operation = op
            side.inputs[1].default_value = limits[j] + (-1e-6 if j == 0 else 1e-6)
            link(g, source, key, side, 0)
            link(g, side, 0, pair, j)
        return pair

    inside = node(g, "ShaderNodeMath", -710, 1550)
    inside.label = "Materialgrenze in m"
    inside.operation = "MULTIPLY"
    link(g, within(axis, "Value", band["span"], 1790), 0, inside, 0)
    link(g, within(level, "Z", band["level"], 1300), 0, inside, 1)
    mix = node(g, "ShaderNodeMixShader", 540, 890)
    mix.label = "Putz und Teilfläche"
    out.location = (830, 840)
    link(g, inside, 0, mix, 0)
    link(g, base, "BSDF", mix, 1)
    link(g, coat, "BSDF", mix, 2)
    link(g, mix, 0, out, "Surface")


def material(i, d, wall=None):
    local = d["finishes"][i-len(d["roles"])] if i>=len(d["roles"]) else None
    role = "wall" if local else d["roles"][i]
    paint = d["recipe"]["paint"]
    if local:
        paint = dict(paint, plaster=local["name"])
    name = {"wall":paint["plaster"],"roof":paint["roof"],"frame":paint["trim"],"ground":paint["site"]}.get(role,role)
    m = wall if wall is not None else bpy.data.materials.new("KIONOV · " + role + " · " + name)
    color = local["linear"] if local else d["params"][i]
    if local:
        m["kionov_feld"] = local["field"]
        m["kionov_anstrich"] = local["name"]
    if wall is None:
        m.diffuse_color = rgb(color)
        m.use_nodes = True
        g = m.node_tree
        g.nodes.clear()
        out = node(g, "ShaderNodeOutputMaterial", 630, 150)
    else:
        g = m.node_tree
    if role == "glass":
        glass(g, out, d)
        return m
    shader = node(g, "ShaderNodeBsdfPrincipled", 120, 150)
    if wall is None:
        link(g, shader, "BSDF", out, "Surface")
    shader.inputs["Base Color"].default_value = rgb(color)
    shader.inputs["Roughness"].default_value = .73
    metal = role in ("metal", "sill") or (role=="roof" and paint["roof"] in ("copper","zinc"))
    wood = role in ("timber","door","stair","floor") or (role=="frame" and paint["trim"]=="oak") or (role=="wall" and paint["plaster"]=="wood")
    if metal:
        shader.inputs["Metallic"].default_value = .42
        shader.inputs["Roughness"].default_value = .38
    elif role=="frame":
        shader.inputs["Roughness"].default_value = .42
    if role=="ground" and paint["site"]=="studio":
        return m
    # Position in Metern anstelle je Teilstück aufgespannter Texturen.
    pos = node(g, "ShaderNodeNewGeometry", -1720, 40)
    source, key = pos, "Position"
    if wood:
        source = node(g, "ShaderNodeVectorMath", -1470, 40)
        source.operation = "MULTIPLY"
        source.inputs[1].default_value = (.31,5.,3.) if role=="floor" else (6., 6., .36)
        link(g, pos, "Position", source, 0)
        key = 0
    grain = node(g, "ShaderNodeTexNoise", -1170, 250)
    link(g, source, key, grain, "Vector")
    land = role in ("ground","terrain")
    grain.inputs["Scale"].default_value = 8. if wood else 1.15 if land else 22.
    grain.inputs["Detail"].default_value = 5.
    grain.inputs["Roughness"].default_value = .68
    amount = .22 if wood else .53 if land else .055
    tint = ramp(g,[(.24, rgb(color,1-amount)),(.78,rgb(color,1+amount))],-840,250)
    link(g, grain, "Fac", tint, "Fac")
    surface, key = tint, "Color"
    # Stehfalz und Schalung folgen der Orientierung der Fläche.
    if role=="roof" or (wood and role=="wall"):
        direction = node(g,"ShaderNodeVectorMath",-1470,-330)
        direction.operation="CROSS_PRODUCT"
        direction.inputs[1].default_value=(0.,0.,1.)
        link(g,pos,"Normal",direction,0)
        norm = node(g,"ShaderNodeVectorMath",-1230,-320)
        norm.operation="NORMALIZE"
        link(g,direction,0,norm,0)
        along = node(g, "ShaderNodeVectorMath",-1010,-320)
        along.operation="DOT_PRODUCT"
        link(g,norm,0,along,0)
        link(g,pos,"Position",along,1)
        tile = role=="roof" and not metal
        coord = node(g,"ShaderNodeCombineXYZ",-780,-320)
        link(g,along,"Value",coord,"X")
        sep = node(g,"ShaderNodeSeparateXYZ",-1040,-610)
        link(g,pos,"Position",sep,0)
        link(g,sep,"Z",coord,"Y")
        brick = node(g,"ShaderNodeTexBrick",-550,-300)
        brick.inputs["Scale"].default_value=1.
        brick.inputs["Brick Width"].default_value=.145 if wood else .23 if tile else .54
        brick.inputs["Row Height"].default_value=.16 if tile else 2500.
        brick.inputs["Mortar Size"].default_value=.003 if wood else .006 if tile else .011
        brick.inputs["Mortar Smooth"].default_value=.35
        brick.offset = .5 if tile else 0.
        link(g,coord,0,brick,"Vector")
        link(g,tint,"Color",brick,"Color1")
        brick.inputs["Color2"].default_value=rgb(color,.77 if wood or tile else .93)
        brick.inputs["Mortar"].default_value=rgb(color,.29 if wood else .38)
        surface,key=brick,"Color"
    if role=="floor":
        # Dielen in Weltkoordinaten, fortlaufend über die Deckendreiecke.
        shader.inputs["Roughness"].default_value=.48
        plank=node(g,"ShaderNodeTexBrick",-532,-280)
        plank.inputs["Scale"].default_value=1.
        plank.inputs["Brick Width"].default_value=1.76
        plank.inputs["Row Height"].default_value=.18
        plank.inputs["Mortar Size"].default_value=.0015
        plank.inputs["Mortar Smooth"].default_value=.33
        plank.offset=.419
        link(g,pos,"Position",plank,"Vector")
        link(g,tint,"Color",plank,"Color1")
        plank.inputs["Color2"].default_value=rgb(color,.64)
        plank.inputs["Mortar"].default_value=rgb(color,.29)
        surface,key=plank,"Color"
    link(g,surface,key,shader,"Base Color")
    detail=node(g,"ShaderNodeTexNoise",-870,590)
    link(g,pos,"Position",detail,"Vector")
    detail.inputs["Scale"].default_value=78. if land else 325.
    detail.inputs["Detail"].default_value=2.
    bump=node(g,"ShaderNodeBump",-260,460)
    bump.inputs["Strength"].default_value=.36 if land else .1
    bump.inputs["Distance"].default_value=.044 if land else .0012
    link(g,detail,"Fac",bump,"Height")
    link(g,bump,"Normal",shader,"Normal")
    if role=="ground" and d["style"][0]==4:
        # Am Waldrand geht ausschließlich die fiktive Wiese in die Kulisse über.
        # Die Transparenz darf auch bei hoher Kamera keine Geländekante erzeugen.
        axis = node(g,"ShaderNodeSeparateXYZ",-790,-350)
        link(g,pos,"Incoming",axis,0)
        variation = node(g,"ShaderNodeMapRange",-780,-610)
        variation.inputs["To Min"].default_value=-.012
        variation.inputs["To Max"].default_value=.012
        link(g,grain,"Fac",variation,0)
        v = node(g,"ShaderNodeMath",-515,-380)
        v.operation="ADD"
        link(g,axis,"Z",v,0)
        link(g,variation,0,v,1)
        alpha = node(g,"ShaderNodeMapRange",-290,-380)
        alpha.interpolation_type="SMOOTHSTEP"
        alpha.inputs["From Min"].default_value=.016
        alpha.inputs["From Max"].default_value=.062
        link(g,v,0,alpha,0)
        mix = node(g,"ShaderNodeMixShader",425,140)
        clear=node(g,"ShaderNodeBsdfTransparent",130,-270)
        link(g,alpha,0,mix,0)
        link(g,clear,0,mix,1)
        link(g,shader,"BSDF",mix,2)
        link(g,mix,0,out,"Surface")

    if wall is not None:
        return shader
    if local and local.get("band"):
        before = {n.as_pointer() for n in g.nodes}
        base = material(0, d, m)
        for n in g.nodes:
            if n.as_pointer() not in before:
                n.location.y -= 1840
        b = local["band"]
        m["kionov_bereich"] = [*b["axis"], *b["span"], *b["level"]]
        mask_finish(g, out, base, shader, b)
    return m


def building(s, d, mats):
    # Die Eckpunkte bleiben nach der Konvertierung einzeln überprüfbar.
    raw = np.fromfile(base / "Geometrie.bin", dtype=[("role","<u4"),("id","<u4"),("xyz","<f4",9)])
    n = d["count"]
    if len(raw)!=n or n<1 or n>700000 or np.max(raw["role"])>=len(mats) or not np.isfinite(raw["xyz"]).all():
        raise ValueError("Unvollständige Modellgeometrie")
    mesh = bpy.data.meshes.new("CAD-Flächen")
    mesh.vertices.add(n*3)
    mesh.loops.add(n*3)
    mesh.polygons.add(n)
    mesh.vertices.foreach_set("co", np.ascontiguousarray(raw["xyz"]).ravel())
    mesh.loops.foreach_set("vertex_index",np.arange(n*3,dtype=np.int32))
    mesh.polygons.foreach_set("loop_start",np.arange(0,n*3,3,dtype=np.int32))
    for mat in mats:
        mesh.materials.append(mat)
    slots = raw["role"].astype(np.int32)
    if d["finishes"]:
        selected = np.fromfile(base / "Oberflaechen.bin",dtype=np.uint8)
        if len(selected)!=n or np.max(selected)>=len(mats):
            raise ValueError("Unvollständige Fassadenzuordnung")
        active=selected>0
        if np.any(slots[active]!=0) or np.any(selected[active]<len(d["roles"])):
            raise ValueError("Unerwartete Materialrolle")
        slots[active]=selected[active]
        tag=mesh.attributes.new("kionov_rolle","INT","FACE")
        tag.data.foreach_set("value",raw["role"].astype(np.int32))
    mesh.polygons.foreach_set("material_index",slots)
    tag = mesh.attributes.new("kionov_objekt","INT","FACE")
    tag.data.foreach_set("value",raw["id"].astype(np.int32))
    mesh.update(calc_edges=True)
    obj=bpy.data.objects.new("Gebäude",mesh)
    s.collection.objects.link(obj)
    if d["style"][0]!=0:
        lo,hi=map(Vector,d["bounds"])
        radius=max(400.,(hi-lo).length*120.)
        c=(lo+hi)*.5
        level=d["recipe"]["grade"]
        ground=bpy.data.meshes.new("Umgebung")
        if d["style"][0] == 4:
            radius=max(300.,(hi-lo).length*20.)
            rim=[math.tau*i/128. for i in range(128)]
            rim=[(c.x+radius*math.cos(a),c.y+radius*math.sin(a)) for a in rim]
        else:
            rim=[(c.x+x*radius,c.y+y*radius) for x,y in [(-1,-1),(1,-1),(1,1),(-1,1)]]
        a,b,e,f=d["well"]
        def clip(path,axis,at,sign):
            out=[]
            for q,v in zip(path[-1:]+path[:-1],path):
                x,y=sign*(q[axis]-at),sign*(v[axis]-at)
                if x*y<0:
                    t=x/(x-y)
                    out.append(tuple(at if k==axis else q[k]+(v[k]-q[k])*t for k in (0,1)))
                if y>=0:
                    out.append(v)
            return out
        loops=[rim]
        if a<e and b<f:
            strip=clip(clip(rim,0,a,1),0,e,-1)
            loops=[clip(rim,0,a,-1),clip(rim,0,e,1),clip(strip,1,b,-1),clip(strip,1,f,1)]
        vertices,polygons=[],[]
        for path in loops:
            if len(path)>=3:
                polygons.append(list(range(len(vertices),len(vertices)+len(path))))
                vertices.extend((x,y,level) for x,y in path)
        ground.from_pydata(vertices,[],polygons)
        ground.materials.append(mats[16])
        floor=bpy.data.objects.new("Umgebung · nur Darstellung",ground)
        floor["KIONOV_visual_only"]=True
        s.collection.objects.link(floor)
    return mesh


def room_lamps(scene,mesh,d):
    """Ergänzt weiches Licht hinter Öffnungen nur für die Visualisierung."""
    power=d["recipe"]["paint"]["window_warmth"]
    if power<=0. or len(mesh.polygons)>180000:
        return
    from mathutils.bvhtree import BVHTree
    glass=d["roles"].index("glass")
    bpy.context.view_layer.update()
    house=scene.objects["Gebäude"]
    tree=BVHTree.FromObject(house,bpy.context.evaluated_depsgraph_get())
    up=Vector((0.,0.,1.))
    placed=[]
    panes=[p for p in mesh.polygons if p.material_index==glass]
    for i in range(0,len(panes)-1,2):
        if len(placed)>=64:
            break
        a,b=panes[i:i+2]
        centre=(a.center+b.center)*.5
        normal=Vector((a.normal.x,a.normal.y,0.))
        if normal.length<.90:
            continue
        normal.normalize()
        # Eine geschlossene Raumhöhe ist zuverlässiger als die Reihenfolge
        # der Wandpunkte. Bei unklarer Situation keine Leuchte hinzufügen.
        candidates=[]
        for sign in (-1,1):
            n=normal*sign
            origin=centre+n*.045
            hit,_,_,far=tree.ray_cast(origin,n,3.8)
            if hit is None:
                far=3.8
            if far<.95:
                continue
            pt=origin+n*min(far*.54,1.95)
            slab,ceiling,_,above=tree.ray_cast(pt,up,3.8)
            floor,facing,_,below=tree.ray_cast(pt,-up,3.8)
            if slab is None or floor is None or abs(ceiling.z)<.7 or abs(facing.z)<.7:
                continue
            if 1.94<above+below<5.4 and above>.40 and below>.28:
                candidates.append(slab-up*.24)
        if len(candidates)!=1:
            continue
        pt=candidates[0]
        if any((pt-q).length<1.6 for q in placed):
            continue
        if d["style"][0] and pt.z<d["recipe"]["grade"]:
            continue
        lamp=bpy.data.lights.new("Innenlicht · Bildwirkung","AREA")
        lamp.shape="DISK"
        lamp.size=.66
        lamp.color=(1.,.69,.44) if d["recipe"]["camera"].get("foot") is not None else (1.,.51,.223)
        lamp.energy=66.*power*(.65+.35*math.cos(3.21*pt.x+4.57*pt.y+.35*pt.z))
        obj=bpy.data.objects.new("Lichtstudie · %02d"%(len(placed)+1),lamp)
        obj.location=pt
        obj["KIONOV_visual_only"]=True
        scene.collection.objects.link(obj)
        placed.append(pt)
    scene["KIONOV_lighting_studies"]=len(placed)
    print("Lichtstudie",len(placed),"Blickpunkte",flush=True)


def run():
    data=json.loads((base/"Auftrag.json").read_text(encoding="utf-8"))
    scene=configure(data)
    cam=camera(scene,data)
    world(scene,data)
    mats=[material(i,data) for i in range(len(data["roles"])+len(data["finishes"]))]
    mesh=building(scene,data,mats)
    room_lamps(scene,mesh,data)
    bpy.context.view_layer.update()
    error=check_camera(scene,data,cam,mesh)
    if data["blend"]:
        scene.render.filepath="//Ansicht.png"
        for screen in bpy.data.screens:
            for area in screen.areas:
                if area.type=="VIEW_3D":
                    area.spaces.active.region_3d.view_perspective="CAMERA"
                    area.spaces.active.overlay.show_overlays=False
                    area.spaces.active.shading.color_type="MATERIAL"
        bpy.ops.wm.save_as_mainfile(filepath=str(base/"Szene.blend"),check_existing=False,compress=True)
    else:
        scene.render.filepath=str(base/"Ausgabe.png")
        bpy.ops.render.render(write_still=True)
    out={"version":bpy.app.version_string,"device":scene.cycles.device,"engine":scene.render.engine,
         "samples":scene.cycles.samples,"seed":scene.cycles.seed,
         "faces":len(mesh.polygons),"denoised":bool(scene.cycles.use_denoising),
         "max_pixel_error":error,"corners":len(data["witness"])}
    (base/"Bericht.json").write_text(json.dumps(out),encoding="utf-8")
try:
    run()
except Exception as exc:
    (base/"Fehler.txt").write_text(type(exc).__name__+" · "+str(exc)[:700],encoding="utf-8")
    raise
