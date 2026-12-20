// Weltkoordinaten, z nach oben. Ein Eintrag je Objektfläche. Die GPU verfolgt
// Primärstrahlen, gerichtete Schatten, Glas und lokale Abschattung im selben BVH.
struct BoxNode{
    lo:vec3f,after:u32, hi:vec3f,first:u32, count:u32,a:u32,b:u32,c:u32
}
struct Facet{
    origin:vec3f,role:u32, u:vec3f,field:u32, v:vec3f,id:u32
}
struct Params{
    eye:vec4f, x:vec4f, y:vec4f,z:vec4f,
    sun:vec4f, power:vec4f, bounce:vec4f,
    color:array<vec4f,17>,
    size:vec4u,style:vec4u,state:vec4u,well:vec4f,finishes:array<vec4f,12>,
    areas:array<vec4f,12>,heights:array<vec4f,12>,
}
@group(0) @binding(0) var<uniform> p:Params;
@group(0) @binding(1) var<storage,read> nodes:array<BoxNode>;
@group(0) @binding(2) var<storage,read> triangles:array<Facet>;
@group(0) @binding(3) var<storage,read_write> pixels:array<u32>;

@group(0) @binding(4) var<storage,read> landscape:array<u32>;
fn mountain(x:i32, y:u32)->vec4f{
    return unpack4x8unorm(landscape[y*8192u+(u32(x)&8191u)]);
}
fn backdrop(d:vec3f,sky:vec3f)->vec3f{
    let t=d.z*1280.0+106.0;
    if t<0.0||t>=703.0{return sky;}
    let u=atan2(d.x,d.y)*(8192.0/6.28318530718)+4096.0;
    let x=i32(floor(u));
    let y=u32(floor(t));
    let a=mix(mountain(x,y),mountain(x+1,y),fract(u));
    let b=mix(mountain(x,y+1u),mountain(x+1,y+1u),fract(u));
    let v=mix(a,b,fract(t));
    var gain=vec3f(1.05,1.11,1.16);
    switch p.style.y{
        case 1u:{gain=vec3f(0.97,1.01,1.07);}
        case 2u:{gain=vec3f(1.09,0.71,0.52);}
        case 3u:{gain=vec3f(0.15,0.225,0.43);}
        default:{}
    }
    return mix(sky,v.rgb*v.rgb*gain,v.a*smoothstep(0.0,26.0,t));
}
const NONE=4294967295u;
struct Hit {at:f32, index:u32}
fn ray(o:vec3f,d:vec3f,limit:f32,opaque:bool,any_hit:bool)->Hit{
    let inv=select(select(vec3f(1e12),vec3f(-1e12),d<vec3f(0.0)),vec3f(1.0)/d,abs(d)>vec3f(1e-12));
    var res=Hit(limit,NONE);
    var i=0u;
    let k=arrayLength(&nodes);
    while i<k {
        let n=nodes[i];
        let u=(n.lo-o)*inv;
        let v=(n.hi-o)*inv;
        let a=min(u,v);
        let b=max(u,v);
        if max(0.0,max(a.x,max(a.y,a.z)))>min(res.at,min(b.x,min(b.y,b.z))){
            i=n.after;continue;
        }
        for(var j=n.first;j<n.first+n.count;j++){
            let s=triangles[j];
            if opaque && s.role==5u {continue;}
            let h=cross(d,s.v);
            let det=dot(s.u,h);
            if abs(det)<1e-12{continue;}
            let f=1.0/det;
            let x=o-s.origin;
            let l=dot(x,h)*f;
            if l< -1e-6||l>1.000001{continue;}
            let m=cross(x,s.u);
            let y=dot(d,m)*f;
            if y< -1e-6 || l+y>1.000001{continue;}
            let t=dot(s.v,m)*f;
            if t>0.00005&&t<res.at{
                res=Hit(t,j);
                if any_hit{return res;}
            }
        }
        i++;
    }
    return res;
}
fn random2(xy:vec2i)->f32{
    var t=(u32(xy.x)*0x9E3779B1u)^(u32(xy.y)*0x85EBCA77u);
    t=t^(t>>16u);t*=0x7feb352du;t=t^(t>>15u);
    return f32(t>>8u)*(1.0/16777216.0);
}
fn noise(q:vec2f)->f32{
    let i=vec2i(floor(q));
    let t=smoothstep(vec2f(0.0),vec2f(1.0),fract(q));
    let a=mix(random2(i),random2(i+vec2i(1,0)),t.x);
    let b=mix(random2(i+vec2i(0,1)),random2(i+vec2i(1,1)),t.x);
    return mix(a,b,t.y);
}
fn grain(uv:vec2f)->f32{return noise(uv*vec2f(62.0,7.0));}
fn finish(k:u32,field:u32,m:vec3f)->vec4f{
    if field!=0u && p.finishes[0].w!=0.0{
        for(var i=0u;i<12u;i++){
            let c=p.finishes[i];
            if abs(c.w)==f32(field){
                let a=p.areas[i];let h=p.heights[i];
                let u=dot(m.xy,a.xy);
                if a.z>=a.w||(u>=a.z&&u<=a.w&&m.z>=h.x&&m.z<=h.y){
                    return vec4f(c.xyz,select(0.0,1.0,c.w<0.0));
                }
                break;
            }
            if c.w==0.0{break;}
        }
    }
    return vec4f(p.color[k].rgb,f32(p.style.z));
}
fn tint(s:Facet,m:vec3f)->vec3f{return finish(s.role,s.field,m).rgb;}
fn tex(k:u32,m:vec3f,n:vec3f,d:vec3f,wood:bool)->f32{
    let u=select(m.x,m.y,abs(n.x)>abs(n.y));
    let coord=vec2f(u,m.z);
    if k==16u||k==13u{
        let amp=select(select(1.18,0.42,p.style.x==3u),0.0,p.style.x==1u);
        let field=0.29*noise(m.xy*0.34)+0.17*noise(m.xy*3.5)+0.54*noise(m.xy*54.0);
        return 1.0+(field-0.5)*amp*min(abs(d.z)*12.0,1.0);
    }
    if k==0u&&wood{
        let b=u/0.145;
        let plank=select(1.0,0.58,fract(b)<0.065);
        return plank*(0.75+0.24*random2(vec2i(i32(floor(b)),91))+0.2*grain(coord));
    }
    if k==11u{
        let r=m.y/0.18;
        let a=m.x/1.76+random2(vec2i(17,i32(floor(r))));
        let seam=select(1.0,0.58,fract(a)<0.002||fract(r)<0.016);
        return seam*(0.78+0.23*random2(vec2i(floor(vec2f(a,r))))+0.23*grain(vec2f(m.y,m.x*0.25)));
    }
    if k==15u||k==3u||k==6u||k==12u{return 0.84+0.3*grain(coord);}
    if k==0u||k==1u||k==10u{return 0.971+noise(coord*21.0)*0.058;}
    if k==8u{
        let row=select(m.y,m.x,abs(n.x)>abs(n.y));
        if p.style.w==0u||p.style.w==3u{
            let t=fract(u/0.55);
            if t<0.042{return 0.67;}if t<0.084{return 1.24;}
            return 0.98+noise(vec2f(u*4.0,row*3.0))*0.045;
        }
        let r=row/0.31;let c=u/0.24+0.5*floor(r);
        let joint=select(1.0,0.57,fract(r)<0.075||fract(c)<0.048);
        return joint*(0.82+0.23*random2(vec2i(floor(vec2f(c,r))))+0.11*fract(r));
    }
    return 1.0;
}
fn sky(d:vec3f)->vec3f{
    if p.style.x==1u{return vec3f(1.37,1.34,1.28);}
    var horizon=vec3f(1.44,1.79,2.14);
    var zenith=vec3f(0.21,0.52,1.15);
    switch p.style.y{
        case 1u:{horizon=vec3f(1.52,1.57,1.64);zenith=vec3f(0.74,0.87,1.02);}
        case 2u:{horizon=vec3f(2.84,1.40,0.66);zenith=vec3f(0.21,0.33,0.65);}
        case 3u:{horizon=vec3f(0.49,0.47,0.68);zenith=vec3f(0.039,0.117,0.36);}
        default:{}
    }
    let a=mix(horizon,zenith,1.0-exp(-max(d.z,0.0)*select(4.6,8.8,p.style.y==3u)));
    let t=max(0.0,dot(d,p.sun.xyz));
    let halo=pow(t,24.0)*0.22+pow(t,320.0)*0.55+pow(t,4096.0)*6.0;
    let c=a+p.power.rgb*halo;
    if p.style.x==4u{return backdrop(d,c);}return c;
}
fn glass(m:vec3f,n:vec3f,d:vec3f,q:u32)->vec3f{
    let r=reflect(d,n);
    var at=sky(r);
    if r.z<0.0{at=mix(at,p.color[16].rgb*0.78,min(1.0,-r.z*16.0));}
    var behind=vec3f(0.036,0.056,0.064);
    if q!=0u{
        let reflection=ray(m+n*0.001,r,60.0,true,false);
        if reflection.index!=NONE{at=tint(triangles[reflection.index],m+n*0.001+r*reflection.at)*0.53;}
        let inside=ray(m-n*0.001,d,65.0,true,false);
        if inside.index!=NONE{
            let a=tint(triangles[inside.index],m-n*0.001+d*inside.at);
            behind+=a*p.bounce.rgb*(0.14/(1.0+inside.at*0.4));
        }
    }
    let u=select(m.x,m.y,abs(n.x)>abs(n.y));
    let curtains=noise(vec2f(u*15.3,floor(m.z/3.2)*2.7+48.0));
    let attenuation=0.37+0.71*noise(vec2f(u*0.53,m.z*0.61+43.0))+0.29*curtains;
    let warm=vec3f(2.15,0.96,0.34)*(p.bounce.w*attenuation);
    let f=0.24+0.63*pow(1.0-clamp(-dot(d,n),0.0,1.0),5.0);
    return mix(behind+warm,at*vec3f(0.63,0.79,0.91),f);
}
struct Contribution{lit:vec3f,plain:vec3f,guide:u32}
fn group(n:vec3f,k:u32)->u32{
    if k==16u{return 6u;}
    if abs(n.z)>0.76{return select(5u,4u,n.z>0.0);}
    if abs(n.x)>abs(n.y){return select(1u,0u,n.x>0.0);}
    return select(3u,2u,n.y>0.0);
}
fn well(m:vec3f)->bool{
    return all(m.xy>p.well.xy)&&all(m.xy<p.well.zw);
}
fn surface(m:vec3f,n:vec3f,k:u32,field:u32,d:vec3f,seed:f32,q:u32)->Contribution{
    var light=p.sun.xyz;
    let origin=m+n*0.0007;
    var ambient=1.0;
    if q>=2u{
        let theta=seed*6.28318530718;
        let a=normalize(cross(select(vec3f(0,1,0),vec3f(0,0,1),abs(n.z)<0.8),n));
        let b=cross(n,a);
        let disk=a*cos(theta)+b*sin(theta);
        let t=select(1u,2u,q>=3u);
        for(var j=0u;j<t;j++){
            let rad=sqrt(fract(seed*3.11+f32(j)*0.51)*0.76+0.05);
            let u=select(-disk,disk,j==0u);
            let dir=n*sqrt(1.0-rad*rad)+u*rad;
            let ao=ray(origin,dir,2.4,true,false);
            if ao.index!=NONE{ambient-=0.74*(1.0-ao.at/2.4)/f32(t);}
        }
        if q>=3u{light=normalize(light+disk*0.009);}
    }else if q>0u{
        let dir=select(n,normalize(n+vec3f(0,0,1.35)),abs(n.z)<0.8);
        let ao=ray(origin,dir,1.4,true,false);
        if ao.index!=NONE{ambient=0.69+0.31*ao.at/1.4;}
    }
    let cosine=max(0.0,dot(n,light));
    var direct=vec3f(0);var shine=vec3f(0);
    if cosine>0.0 && !(p.style.x!=0u&&origin.z<p.sun.w&&!well(origin+light*((p.sun.w-origin.z)/max(light.z,1e-6)))) {
        if ray(origin,light,2e6,true,true).index==NONE{
            direct=p.power.rgb*cosine;
            let spec=select(select(0.0,0.08,k==3u),0.24,k==7u||k==8u||k==4u);
            if spec>0.0{
                shine=p.power.rgb*(spec*pow(max(0.0,dot(n,normalize(light-d))),32.0));
            }
        }
    }
    var diffuse=p.bounce.rgb*(0.58+0.35*n.z+0.075*n.x);
    if p.state.w!=0u && (k==1u||k==11u||k==12u||k==6u||k==3u||k==4u) {
        diffuse+=vec3f(0.73,0.43,0.21)*(p.bounce.w*(0.66+0.3*n.z));
    }
    let indirect=diffuse*ambient;
    let coat=finish(k,field,m);var base=coat.xyz;
    if q!=0u{base*=tex(k,m,n,d,coat.w>0.0);}
    return Contribution(base*(indirect+direct)+shine,base*(indirect/ambient+direct)+shine,group(n,k));
}
fn trace(o:vec3f,d:vec3f,seed:f32,q:u32,through:bool)->Contribution{
    var ground=false;
    var far=2e6;
    var under=p.style.x!=0u&&o.z<p.sun.w;
    if p.style.x!=0u&&((under&&d.z>1e-6)||(o.z>p.sun.w&&d.z< -1e-6)){
        let depth=(p.sun.w-o.z)/d.z;
        if well(o+d*depth){under=false;}else{far=min(far,depth);ground=!under;}
    }
    let point=ray(o,d,far,through,false);
    var n=vec3f(0,0,1);
    var k=16u;var field=0u;
    if point.index!=NONE{
        let t=triangles[point.index];
        n=normalize(cross(t.u,t.v));if dot(n,d)>0.0{n= -n;}k=t.role;field=t.field;
    }else if under{let c=p.bounce.rgb*p.color[16].rgb*0.14;return Contribution(c,c,7u);
    }else if !ground{let c=sky(d);return Contribution(c,c,7u);}
    let m=o+d*point.at;
    var horizon=vec3f(0);var haze=0.0;
    if k==16u{
        let far_at=bitcast<f32>(p.state.z);
        if p.style.x==4u{
            horizon=sky(normalize(vec3f(d.xy,max(d.z,-0.027))));
            haze=smoothstep(0.80,1.60,point.at/far_at);
        }else{
            horizon=sky(vec3f(d.xy/max(length(d.xy),0.000001),0.0));
            haze=1.0-exp(-max(point.at/max(far_at*0.52,15.0)-1.0,0.0)*0.38);
        }
        if haze>0.996{return Contribution(horizon,horizon,7u);}
    }
    if k==5u{return Contribution(m,n,8u);}
    let r=surface(m,n,k,field,d,seed,q);return Contribution(mix(r.lit,horizon,haze),mix(r.plain,horizon,haze),r.guide);
}
fn sample_ray(o:vec3f,d:vec3f,seed:f32,q:u32)->Contribution{
    let hit=trace(o,d,seed,q,false);
    if hit.guide!=8u {return hit;}
    let m=hit.lit;
    let n=hit.plain;
    if p.state.w==0u {let c=glass(m,n,d,q);return Contribution(c,c,7u);}
    let view=trace(m-n*0.001,d,seed,min(q,1u),true).lit;
    let r=reflect(d,n);
    let secondary=ray(m+n*0.001,r,65.0,true,false);
    var reflected=sky(r)*0.54;
    if secondary.index!=NONE{
        reflected=tint(triangles[secondary.index],m+n*0.001+r*secondary.at)*p.bounce.rgb*0.37;
    }
    let sheen=0.052+0.78*pow(1.0-clamp(-dot(n,d),0.0,1.0),5.0);
    let c=mix(view*vec3f(0.82,0.89,0.93),reflected,sheen);
    return Contribution(c,c,7u);
}
fn offset(i:u32,n:u32,seed:f32)->vec2f{
    if n==1u{return vec2f(0.5);}
    if n==2u{return vec2f(select(0.75,0.25,i==0u));}
    if n==4u{
        let pts=array<vec2f,4>(vec2f(0.375,0.125),vec2f(0.875,0.375),vec2f(0.125,0.625),vec2f(0.625,0.875));
        return pts[i];
    }
    return fract((f32(i)+0.5)*vec2f(0.7548777,0.5698403)+seed*vec2f(1.0,3.13));
}
fn tone(col:vec3f,n:u32)->vec3f{
    let f=max(col*(0.68*p.power.w/f32(n)),vec3f(0));
    let a=clamp((f*(2.51*f+0.03))/(f*(2.43*f+0.59)+0.14),vec3f(0),vec3f(1));
    return max(vec3f(0),1.055*pow(a,vec3f(1.0/2.4))-0.055);
}
@compute @workgroup_size(8,8,1)
fn render(@builtin(global_invocation_id) id:vec3u){
    let wh=p.size.xy;
    let xy=id.xy+vec2u(0,p.state.x);
    if any(xy>=wh)||id.y>=p.state.y{return;}
    let n=p.size.z;let q=p.size.w;
    let seed=random2(vec2i(xy));
    var col=vec3f(0);var clean=vec3f(0);var guide=7u;
    for(var i=0u;i<n;i++){
        let uv=(vec2f(xy)+offset(i,n,seed))/vec2f(wh);
        let rel=(p.x.xyz*(uv.x-0.5+p.x.w)+p.y.xyz*((0.5-uv.y)*f32(wh.y)/f32(wh.x)+p.y.w))*p.z.w;
        let ortho=p.eye.w!=0.0;
        let o=select(p.eye.xyz,p.eye.xyz+rel,ortho);
        let d=select(normalize(p.z.xyz+rel),p.z.xyz,ortho);
        let s=sample_ray(o,d,seed+f32(i)*0.618034,q);
        col+=s.lit;clean+=s.plain;
        if i==0u{guide=s.guide;}else if s.guide!=guide{guide=7u;}
    }
    var rgb=tone(col,n);var encoded=1.0;
    if q>=2u && guide<7u{
        let clear=tone(clean,n);
        let weights=vec3f(0.224,0.699,0.077);
        let a=dot(clear,weights);
        let b=dot(rgb,weights);
        let loss=select(0.0,min(31.0,round(clamp(1.0-b/max(a,0.000001),0.0,1.0)*48.0)),a>0.004);
        encoded=(f32(guide)*32.0+loss)/255.0;
        rgb=clear;
    }
    pixels[id.y*wh.x+id.x]=pack4x8unorm(vec4f(rgb,encoded));
}
