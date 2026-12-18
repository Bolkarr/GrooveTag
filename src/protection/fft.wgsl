@group(0) @binding(0) var<storage,read> samples: array<f32>;
@group(0) @binding(1) var<storage,read_write> power: array<f32>;
var<workgroup> v: array<vec2f,1024>;
@compute @workgroup_size(128)
fn main(@builtin(local_invocation_index) lane:u32,@builtin(workgroup_id) group:vec3u) {
 for(var i=lane;i<1024u;i+=128u){
   let w=0.5-0.5*cos(6.28318530718*f32(i)/1024.0);
   v[reverseBits(i)>>22u]=vec2f(w*samples[group.x*1024u+i],0.0);
 }
 workgroupBarrier();
 for(var halfSize=1u;halfSize<1024u;halfSize*=2u){
   for(var j=lane;j<512u;j+=128u){
     let k=j%halfSize;
     let a=2u*(j-k)+k;
     let angle=-3.14159265359*f32(k)/f32(halfSize);
     let b=v[a+halfSize];
     let t=b*cos(angle)+vec2f(-b.y,b.x)*sin(angle);
     let x=v[a];
     v[a]=x+t;
     v[a+halfSize]=x-t;
   }
   workgroupBarrier();
 }
 for(var i=lane;i<=512u;i+=128u){
   power[group.x*513u+i]=dot(v[i],v[i]);
 }
}
