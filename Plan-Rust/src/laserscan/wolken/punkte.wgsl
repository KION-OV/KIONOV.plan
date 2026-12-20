// Instanzierte Messpunkte im lokalen Koordinatensystem des Scans.
// Die Tiefenspanne liegt vor der CAD-Darstellung im Hintergrund des Dialogs.
struct Lens {
   right: vec4f,
   up: vec4f,
   depth: vec4f,
   marks: vec4f,
}
@group(0) @binding(0) var<uniform> camera: Lens;
struct Mark {
   @builtin(position) clip: vec4f,
   @location(0) color: vec3f,
   @location(1) uv: vec2f,
}
@vertex
fn point(@builtin(vertex_index) vertex:u32,@location(0) local: vec3f,@location(1) tone:vec4f) -> Mark {
    let offsets=array<vec2f,4>(vec2f(-1.,1.),vec2f(1.,1.),vec2f(-1.,-1.),vec2f(1.,-1.));
    let point=vec4f(local,1.);
    let uv=offsets[vertex];
    var mark:Mark;
    let xy=vec2f(dot(camera.right,point),dot(camera.up,point));
    mark.clip=vec4f(xy+camera.marks.xy*uv,dot(camera.depth,point),1.);
    var c=tone.rgb;
    if camera.marks.w>0.5 {
      c=select(c/12.92,pow((c+0.055)/1.055,vec3f(2.4)),c>vec3f(0.04045));
    }
    mark.color=c;
    mark.uv=uv;
    return mark;
}
@fragment
fn paint(p:Mark)->@location(0) vec4f {
    if dot(p.uv,p.uv)>1.05 {discard;}
    return vec4f(p.color,1.);
}
