// Gemeinsame Orthoprojektion für Bauteile, Platten, Glas und Beschriftung.
struct View {
    right: vec4f,
    up: vec4f,
    depth: vec4f,
    pixels: vec4f,
    lo:vec4f,
    hi:vec4f,
    keys:vec4u,
}
@group(0) @binding(0) var<uniform> cam: View;

fn project(v: vec3f) -> vec4f {
    let p = vec4f(v, 1.0);
    return vec4f(dot(cam.right, p), dot(cam.up, p), dot(cam.depth, p), 1.0);
}

fn rgba(rgb: vec3f, alpha: f32) -> vec4f {
    var c = clamp(rgb, vec3f(0.0), vec3f(1.0));
    if cam.pixels.w > 0.5 {
        c = select(c / 12.92, pow((c + 0.055) / 1.055, vec3f(2.4)), c > vec3f(0.04045));
    }
    return vec4f(c, alpha);
}


// Messung und sichtbare Ansicht verwenden dieselbe räumliche Begrenzung.
fn out_of_box(p:vec3f) -> bool {
    return cam.lo.w>0.5 && (any(p<cam.lo.xyz) || any(p>cam.hi.xyz));
}
fn ignored(id:u32)->bool {return cam.keys.y!=0u && id==cam.keys.y;}
fn marked(id:u32)->bool {return id!=0u && id==cam.keys.x;}
fn show_color(color:vec3f,id:u32)->vec3f {
    return select(color,mix(color,vec3f(0.0,0.58,0.66),0.78),marked(id));
}
fn cut_line(p:vec3f)->f32{
    let dist=min(p-cam.lo.xyz,cam.hi.xyz-p);
    let fw=fwidth(p);
    let reach=select(vec3f(8.0),dist/max(fw,vec3f(0.0000001)),fw>vec3f(0.0000001));
    return select(0.0,1.0-smoothstep(0.0,1.7,min(min(reach.x,reach.y),reach.z)),cam.lo.w>0.5);
}
fn cut_tint(color:vec4f,edge:f32)->vec4f{
    return mix(color,rgba(vec3f(0.10,0.16,0.21),1.0),edge);
}

// Schraffur einer Schnittfläche. Die Abstände wachsen in Zweierschritten,
// damit sie beim Verkleinern weder zulaufen noch flimmern.
// 1 tragend, 2 Dämmung, 3 Holz, 4 einschichtige Wand.
fn schraffur(color:vec3f,q:vec3f,n:vec3f,stoff:i32)->vec3f{
    let kern=vec3f(0.643,0.706,0.741);
    let base=select(color,kern,stoff==4);
    if stoff==0||(cam.keys.w&1u)==0u{return base;}
    let uv=select(select(q.xy,q.xz,n.y>0.5),q.yz,n.x>0.5);
    let px=max(cam.pixels.z,0.001);
    let steg=0.07*exp2(max(0.0,ceil(log2(7.0/(0.07*px)))));
    let a=abs(fract((uv.x+uv.y)*0.7071/steg)-0.5)*steg*px;
    let b=abs(fract((uv.x-uv.y)*0.7071/steg)-0.5)*steg*px;
    let c=abs(fract((uv.y+uv.x*0.2)/steg)-0.5)*steg*px;
    let d=select(select(a,min(a,b),stoff==2),c,stoff==3);
    let staerke=select(0.46,0.30,stoff>=2&&stoff<4);
    return mix(base,vec3f(0.16,0.22,0.28),staerke*(1.0-smoothstep(0.35,1.15,d)));
}
// Baustoff aus dem vierten Farbwert, siehe kappen.rs.
fn stoff_prisma(a:f32)->i32{
    let v=i32(round(a*255.0));
    return select((255-v)/20,v/20,v<128);
}
// Eintrittspunkt des Sehstrahls in die Box für einen Punkt in der Box.
struct Eintritt { q:vec3f, n:vec3f }
fn eintritt(p:vec3f)->Eintritt{
    let ray=normalize(cam.depth.xyz);
    let steady=abs(ray)<vec3f(0.0000001);
    let near=select(cam.hi.xyz,cam.lo.xyz,ray>vec3f(0.0));
    let e=select((near-p)/select(ray,vec3f(1.0),steady),vec3f(-1e20),steady);
    let t=max(max(e.x,e.y),e.z);
    return Eintritt(p+t*ray,select(vec3f(0.0),vec3f(1.0),e==vec3f(t)));
}

struct Face {
    @builtin(position) clip: vec4f,
    @location(0) world: vec3f,
    @location(1) uvw: vec3f,
    @location(2) tint: vec4f,
    @location(3) @interpolate(flat) id:u32,
}
fn corner_body(ix:u32,a:vec4f,b:vec4f,levels:vec4f,rgb:vec4f,id:u32)->Face{
    let i = ix & 3u;
    let far_end = i == 1u || i == 2u;
    let pair = select(a,b,i > 1u);
    let xy = select(pair.xy,pair.zw,(i & 1u) != 0u);
    let heights = select(levels.xy,levels.zw,ix >= 4u);
    let xyz = vec3f(xy,select(heights.x,heights.y,far_end));
    let local = vec3f(select(0.0,1.0,far_end),select(0.0,1.0,i > 1u),select(0.0,1.0,ix >= 4u));
    return Face(project(xyz),xyz,local,rgb,id);
}
@vertex
fn body(@builtin(vertex_index) ix:u32,@location(0) a:vec4f,@location(1) b:vec4f,@location(2) levels:vec4f,@location(3) rgb:vec4f,@location(4) name:u32)->Face{
    return corner_body(ix,a,b,levels,rgb,name);
}
fn shaded(f:Face)->vec4f{
    let n = normalize(cross(dpdx(f.world),dpdy(f.world)));
    let sun = dot(n.xy,vec2f(-0.49,0.81));
    let side = 1.0-abs(n.z);
    // Das Raster unterteilt Putz an Laibungen und bis zu jedem Knoten.
    // Durchgehende Oberflächen erhalten ein gemeinsames Richtungslicht.
    let trim = f.tint.a > 0.5;
    let shade = side * (0.25 - 0.17 * sun + select(0.0,0.085 * (1.0 - f.uvw.z),trim));
    let dark = vec3f(0.19,0.27,0.34);
    let base = mix(show_color(f.tint.rgb,f.id),dark,select(0.0,shade,(cam.keys.w&2u)!=0u));
    // Die drei lokalen Koordinaten liefern Kanten ohne Dreiecksdiagonalen.
    // Auf schmalen Flächen verschwinden zuerst die Umrisse.
    let fw = fwidth(f.uvw);
    let dist = min(f.uvw,vec3f(1.0)-f.uvw) / max(fw,vec3f(0.000001));
    let line = (vec3f(1.0) - smoothstep(vec3f(0.0),vec3f(1.12),dist))
         * smoothstep(vec3f(0.000001),vec3f(0.000005),fw)
         * (vec3f(1.0) - smoothstep(vec3f(0.07),vec3f(0.5),fw));
    let edge = select(0.0,max(max(line.x,line.y),line.z),trim);
    return rgba(mix(base,dark,select(0.0,0.45 * edge,(cam.keys.w&1u)!=0u)),1.0);
}
@fragment
fn surface(f:Face)->@location(0) vec4f{return shaded(f);}
@fragment
fn clipped(f:Face,@builtin(front_facing) vorn:bool)->@location(0) vec4f{
    let color=shaded(f);let edge=cut_line(f.world);
    if out_of_box(f.world)||ignored(f.id){discard;}
    // Die Rückseite eines geschlossenen Teils ist nur im Schnitt zu sehen.
    if !vorn&&cam.lo.w>0.5{return rgba(show_color(f.tint.rgb*0.82,f.id),1.0);}
    return cut_tint(color,edge);
}

// Ein gemeinsames Netz für eine ganze Öffnung. Die unteren drei
// Indexbits bleiben die lokalen Ecknummern des jeweiligen Teilkörpers.
@vertex
fn family(@builtin(vertex_index) ix:u32,
          @location(0) local:vec3f,@location(1) tint:vec4f,
          @location(2) origin:vec3f,@location(3) axis:vec2f,@location(4) number:u32) -> Face {
    let v=vec2f(-axis.y,axis.x);
    let xy=origin.xy+(local.x*axis+local.y*v);
    let xyz=vec3f(xy,origin.z+local.z);
    let i=ix&3u;
    let far_end=i==1u||i==2u;
    let uvw=vec3f(select(0.0,1.0,far_end),select(0.0,1.0,i>1u),select(0.0,1.0,(ix&4u)!=0u));
    return Face(project(xyz),xyz,uvw,tint,number);
}

struct Flat {
    @builtin(position) clip: vec4f,
    @location(0) rgb: vec4f,
    @location(1) world:vec3f,
}
@vertex
fn triangle(@location(0) xyz: vec3f, @location(1) c: vec4f) -> Flat {
    return Flat(project(xyz),c,xyz);
}
@fragment
fn plain(f: Flat,@builtin(front_facing) vorn:bool) -> @location(0) vec4f {
    let n=normalize(cross(dpdx(f.world),dpdy(f.world)));
    let shade=(1.0-abs(n.z))*(0.25-0.17*dot(n.xy,vec2f(-0.49,0.81)));
    let base=mix(f.rgb.rgb,vec3f(0.19,0.27,0.34),select(0.0,shade,f.rgb.a<0.5&&(cam.keys.w&2u)!=0u));
    let edge=cut_line(f.world);
    if out_of_box(f.world){discard;}
    // Geschlossene freie Körper: Liegt die Rückseite vorn, hat die Box die
    // Hülle geöffnet. Dann wird die Schnittebene gefüllt.
    let v=i32(round(f.rgb.a*255.0));
    let putz=v>=38&&v<=52;
    if cam.lo.w>0.5&&(putz||(v>=128&&v<=222)){
        let innen=select(((v/10)&1)!=0,v<45,putz);
        if vorn==innen{
            let s=eintritt(f.world);
            return rgba(schraffur(f.rgb.rgb,s.q,s.n,select((220-v)/20,0,putz)),1.0);
        }
    }
    return cut_tint(rgba(base,1.0),edge);
}

fn corner(i:u32) -> vec2f {
    let right = i == 1u || i == 2u || i == 4u;
    let high = i == 2u || i == 4u || i == 5u;
    return vec2f(select(0.0,1.0,right),select(0.0,1.0,high));
}
struct Pane {
    @builtin(position) clip: vec4f,
    @location(0) uv: vec2f,
    @location(1) picked: f32,
    @location(2) world:vec3f,
    @location(3) @interpolate(flat) id:u32,
}
@vertex
fn window(@builtin(vertex_index) ix:u32,@location(0) a:vec4f,@location(1) b:vec4f,@location(2) id:u32) -> Pane {
    let uv = corner(ix);
    let q = vec3f(mix(a.xy,b.xy,uv.x),mix(a.z,b.z,uv.y));
    return Pane(project(q),uv,select(a.w,1.0,marked(id)),q,id);
}
@fragment
fn glazing(f:Pane) -> @location(0) vec4f {
    if out_of_box(f.world)||ignored(f.id){discard;}
    let tint = mix(vec3f(0.27,0.55,0.69),vec3f(0.0,0.62,0.70),f.picked);
    let band = 1.0-smoothstep(0.0,0.045,abs(f.uv.x-0.42*f.uv.y-0.12));
    let shine = 0.27 * f.uv.y + 0.21 * band;
    return rgba(mix(tint,vec3f(0.9,0.98,1.0),shine),0.70 + f.picked*0.17);
}

// Linienbreiten bleiben unabhängig von der Brennweite lesbar.
// Negative Breiten codieren Elektroleuchten und Luftauslässe.
struct Mark {
    @builtin(position) clip: vec4f,
    @location(0) uv: vec2f,
    @location(1) data: vec3f,
    @location(2) tint: vec3f,
    @location(3) world:vec3f,
    @location(4) @interpolate(flat) id:u32,
}
@vertex
fn symbol(@builtin(vertex_index) ix:u32,@location(0) a:vec4f,
          @location(1) b:vec3f,@location(2) rgb:vec4f,@location(3) id:u32) -> Mark {
    let q = corner(ix);
    let px = cam.pixels.xy;
    let picked=marked(id);
    var start = project(a.xyz);
    if a.w < 0.0 {
        let r = clamp(cam.pixels.z*0.155,select(1.0,7.0,picked||b.x>0.5),13.0);
        let uv = (q*2.0-1.0)*(r+2.0);
        let pos = start + vec4f(uv*px,0.0,0.0);
        return Mark(pos,uv,vec3f(a.w,r,select(b.x,1.0,picked)),show_color(rgb.xyz,id),a.xyz,id);
    }
    let finish = project(b);
    let axis = (finish.xy-start.xy)/px;
    let normal = vec2f(-axis.y,axis.x)/max(0.0001,length(axis));
    let width = max(0.4,select(a.w,3.0,picked)*0.62);
    let d = (q.y*2.0-1.0)*(width+0.55);
    let pos = mix(start,finish,q.x)+vec4f(normal*d*px,-0.000002,0.0);
    return Mark(pos,vec2f(d,0.0),vec3f(a.w,width,0.0),show_color(rgb.xyz,id),mix(a.xyz,b,q.x),id);
}
@fragment
fn ink(f:Mark) -> @location(0) vec4f {
    if out_of_box(f.world)||ignored(f.id){discard;}
    let p = abs(f.uv);
    let r = f.data.y;
    if f.data.x >= 0.0 {
        let alpha = 1.0-smoothstep(r-0.5,r+0.5,p.x);
        if alpha < 0.025 {discard;}
        return rgba(f.tint,alpha);
    }
    let light = f.data.x > -1.5;
    let reach = select(max(p.x,p.y),length(p),light);
    let ring = clamp(r*0.27,0.0,1.45);
    let coverage = 1.0-smoothstep(r+ring-0.5,r+ring+0.5,reach);
    if coverage < 0.025 {discard;}
    let paper = select(vec3f(0.81,0.96,0.98),vec3f(1.0,0.94,0.73),light);
    let glyph = select(abs(reach-r*0.5),abs(p.x-p.y)*0.71,light);
    let border = select(1.3,2.7,f.data.z>0.5);
    let interior = smoothstep(0.22,1.1,glyph) * smoothstep(border-0.5,border+0.5,r-reach);
    let shape = mix(f.tint,paper,interior);
    return rgba(mix(shape,vec3f(1.0),smoothstep(r-0.25,r+0.4,reach)),coverage);
}



// Beim Zerschneiden einer Wandschicht bleibt die angeschnittene Fläche
// geschlossen. Der Sehstrahl läuft von der sichtbaren alten Vorderfläche
// bis zur ersten gültigen Ebene der Box. Dort prüfen wir die vier Seiten
// und die Höhen des einzelnen Prismas. Auch Gehrungen bleiben so erhalten.
struct Prism {
    @builtin(position) clip:vec4f,
    @location(0) world:vec3f,
    @location(1) uvw:vec3f,
    @location(2) tint:vec4f,
    @location(3) @interpolate(flat) id:u32,
    @location(4) @interpolate(flat) a:vec4f,
    @location(5) @interpolate(flat) b:vec4f,
    @location(6) @interpolate(flat) heights:vec4f,
}
@vertex
fn cut_body(@builtin(vertex_index) ix:u32,@location(0) a:vec4f,@location(1) b:vec4f,@location(2) levels:vec4f,@location(3) rgb:vec4f,@location(4) name:u32)->Prism{
    let q=corner_body(ix,a,b,levels,rgb,name);
    return Prism(q.clip,q.world,q.uvw,q.tint,q.id,a,b,levels);
}
fn cross_2d(a:vec2f,b:vec2f)->f32{return a.x*b.y-a.y*b.x;}
// rand: Abstand zu den Längsseiten und zu Ober- und Unterkante in Metern.
struct Cut { world:vec3f, depth:f32, slice:bool, keep:bool, normal:vec3f, rand:vec2f }
fn pierce(f:Prism)->Cut {
    if !out_of_box(f.world){return Cut(f.world,f.clip.z,false,true,vec3f(0.0),vec2f(1.0));}
    let drop=Cut(f.world,1.0,false,false,vec3f(0.0),vec2f(1.0));
    let ray=normalize(cam.depth.xyz);
    let steady=abs(ray)<vec3f(0.0000001);
    let near=select(cam.hi.xyz,cam.lo.xyz,ray>vec3f(0.0));
    let enter=select((near-f.world)/select(ray,vec3f(1.0),steady),vec3f(-1e20),steady);
    let t=max(max(enter.x,enter.y),enter.z);
    if t<0.0{return drop;}
    let eps=0.00004;
    let q=f.world+t*ray;
    if any(q<cam.lo.xyz-vec3f(eps))||any(q>cam.hi.xyz+vec3f(eps)){return drop;}
    let a=f.a.xy;let b=f.a.zw;let c=f.b.xy;let d=f.b.zw;
    let side=vec4f(cross_2d(b-a,q.xy-a),cross_2d(c-b,q.xy-b),cross_2d(d-c,q.xy-c),cross_2d(a-d,q.xy-d));
    let err=eps*vec4f(length(b-a),length(c-b),length(d-c),length(a-d));
    if any(side < -err)&&any(side>err){return drop;}
    let u=clamp(dot(q.xy-a,b-a)/max(1e-14,dot(b-a,b-a)),0.0,1.0);
    let z=mix(f.heights.xz,f.heights.yw,vec2f(u));
    if q.z<z.x-eps||q.z>z.y+eps{return drop;}
    let normal=select(vec3f(0.0),vec3f(1.0),enter==vec3f(t));
    let laengs=min(abs(side.x)/max(1e-7,length(b-a)),abs(side.z)/max(1e-7,length(d-c)));
    return Cut(q,clamp(project(q).z,0.0,1.0),true,true,normal,vec2f(laengs,min(q.z-z.x,z.y-q.z)));
}
struct ColorDepth{@location(0) color:vec4f,@builtin(frag_depth) depth:f32}
struct NameDepth{@location(0) number:u32,@builtin(frag_depth) depth:f32}
@fragment
fn section(f:Prism)->ColorDepth{
    let a=Face(f.clip,f.world,f.uvw,f.tint,f.id);
    let color=shaded(a);
    let edge=cut_line(f.world);
    let q=pierce(f);
    if !q.keep||ignored(f.id){discard;}
    if !q.slice{return ColorDepth(cut_tint(color,edge),q.depth);}
    let ink=fuge(schraffur(f.tint.rgb,q.world,q.normal,stoff_prisma(f.tint.a)),q.rand.x);
    return ColorDepth(rgba(show_color(ink,f.id),1.0),q.depth);
}
// Dünne Linie zwischen zwei Lagen, etwa einen Bildpunkt breit.
fn fuge(color:vec3f,rand:f32)->vec3f{
    let d=max(rand,0.0)*cam.pixels.z;
    return mix(color,vec3f(0.10,0.16,0.21),select(0.0,0.62*(1.0-smoothstep(0.3,1.1,d)),(cam.keys.w&1u)!=0u));
}
// Lagen der Platten gibt es nur als Schnittfläche. Der kleine Versatz lässt an
// gemeinsamen Flächen die Wand vorgehen.
@fragment
fn kappe(f:Prism)->ColorDepth{
    let q=pierce(f);
    if !q.keep||!q.slice{discard;}
    let rand=select(q.rand.y,1.0,q.normal.z>0.5);
    let ink=fuge(schraffur(f.tint.rgb,q.world,q.normal,stoff_prisma(f.tint.a)),rand);
    return ColorDepth(rgba(ink,1.0),min(1.0,q.depth+0.000002));
}
@fragment
fn kappe_id(f:Prism)->NameDepth{
    let q=pierce(f);
    if !q.keep||!q.slice{discard;}
    return NameDepth(0u,min(1.0,q.depth+0.000002));
}
@fragment
fn section_id(f:Prism)->NameDepth{
    let q=pierce(f);
    if !q.keep||ignored(f.id){discard;}
    return NameDepth(f.id,q.depth);
}
@fragment
fn object_id(f:Face)->@location(0) u32{
    if ignored(f.id)||out_of_box(f.world){discard;}return f.id;
}
@fragment
fn reference(f:Face)->@location(0) vec4f{
    let q=shaded(f);
    if !ignored(f.id)||out_of_box(f.world){discard;}
    return vec4f(mix(q.rgb,rgba(vec3f(0.04,0.42,0.54),1.0).rgb,0.44),0.29);
}
@fragment
fn block_id(f:Flat)->@location(0) u32{
    if out_of_box(f.world){discard;}return 0u;
}
@fragment
fn pane_id(f:Pane)->@location(0) u32{
    if ignored(f.id)||out_of_box(f.world){discard;}return f.id;
}
@fragment
fn symbol_id(f:Mark)->@location(0) u32{
    if f.id==0u || ignored(f.id)||out_of_box(f.world){discard;}
    let p=abs(f.uv);
    let r=f.data.y;
    if f.data.x>=0.0{
        if p.x>r {discard;}
    }else{
        let reach=select(max(p.x,p.y),length(p),f.data.x > -1.5);
        if reach>r+clamp(r*0.27,0.0,1.45){discard;}
    }
    return f.id;
}
