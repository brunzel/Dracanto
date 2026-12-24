// glow: theme rim color, a = rim strength. eye: xyz eye position, w = 1 for a
// perspective camera (per-fragment view vector) or 0 for the orthographic overlay.
// options: x = sRGB target, y = body height above rest, zw = layer origin on the target in px.
struct Camera { view_projection:mat4x4<f32>, ground:vec4<f32>, options:vec4<f32>, glow:vec4<f32>, eye:vec4<f32>, light:vec4<f32> };
@group(0) @binding(0) var<uniform> camera:Camera;
@group(0) @binding(1) var<storage,read> worlds:array<mat4x4<f32>>;
struct Input { @location(0) position:vec3<f32>, @location(1) normal:vec3<f32>, @location(2) color:vec4<f32>, @builtin(instance_index) node:u32 };
struct Output { @builtin(position) clip:vec4<f32>, @location(0) normal:vec3<f32>, @location(1) color:vec4<f32>, @location(2) world:vec3<f32> };
@vertex fn vs_main(v:Input)->Output {
    var o:Output;
    let model=worlds[v.node];let p=model*vec4(v.position,1.);
    o.clip=camera.view_projection*p;o.world=p.xyz;
    // Assets are rigid with uniform scale; inverse scale keeps normals correct.
    let a=model[0].xyz;let b=model[1].xyz;let c=model[2].xyz;
    o.normal=normalize(a*v.normal.x/dot(a,a)+b*v.normal.y/dot(b,b)+c*v.normal.z/dot(c,c));
    o.color=v.color;return o;
}
fn encode(c:vec3<f32>)->vec3<f32>{
    if camera.options.x>0.5 {return c;}
    return select(1.055*pow(max(c,vec3(0.)),vec3(1./2.4))-.055,c*12.92,c<=vec3(.0031308));
}
fn view_dir(world:vec3<f32>)->vec3<f32>{
    if camera.eye.w>0.5 {return normalize(camera.eye.xyz-world);}
    return normalize(camera.eye.xyz);
}
@fragment fn fs_main(v:Output)->@location(0) vec4<f32>{
    var color=v.color.rgb;
    let n=normalize(v.normal);
    if v.color.a>1.5 {
        // The star at the tail shines by itself: a golden middle, its edge in the theme glow.
        let facing=max(dot(n,view_dir(v.world)),0.);
        let edge=mix(vec3(1.,.36,.05),camera.glow.rgb,.6);
        return vec4(encode(mix(edge,vec3(1.,.74,.24),.85*pow(facing,3.))),1.);
    }
    var light=.38+.62*max(dot(n,camera.light.xyz),0.);
    if v.color.a<0. {
        color=camera.ground.rgb;
        // Under his feet and the tail behind them; it fades while he is in the air.
        let d=length((v.world.xz-vec2(.35,0.))/vec2(1.7,1.1));
        light=1.-.38*exp(-d*d*2.)/(1.+camera.options.y);
        return vec4(encode(color*light),1.);
    }
    // Theme rim light separates the plush from every background; eye materials
    // (alpha 0.5) keep their dark pupils.
    let rim=pow(1.-max(dot(n,view_dir(v.world)),0.),2.6)*select(camera.glow.a,0.,v.color.a<.75);
    return vec4(encode(color*light+camera.glow.rgb*rim),1.);
}
@fragment fn fs_fire(v:Output)->@location(0) vec4<f32>{
    let radius=length(v.normal.xy);
    let alpha=(1.-smoothstep(.25,1.,radius))*v.color.a;
    let color=mix(v.color.rgb,vec3(1.,.88,.42),max(0.,1.-radius*2.));
    return vec4(encode(color),alpha);
}
@vertex fn vs_fire(v:Input)->Output {
    var o:Output;o.clip=camera.view_projection*vec4(v.position,1.);o.world=v.position;o.normal=v.normal;o.color=v.color;return o;
}
// The resolved layer holds premultiplied color; its texels map 1:1 to the target.
@group(1) @binding(0) var layer:texture_2d<f32>;
@vertex fn vs_composite(@builtin(vertex_index) i:u32)->@builtin(position) vec4<f32>{
    return vec4(f32(i&1u)*4.-1.,f32(i>>1u)*4.-1.,0.,1.);
}
@fragment fn fs_composite(@builtin(position) p:vec4<f32>)->@location(0) vec4<f32>{
    return textureLoad(layer,vec2<i32>(p.xy-camera.options.zw),0);
}
