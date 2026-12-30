#version 300 es
// What flies: lights (shots and their tails, a stash spreading) into the picture itself, letters (rain, a person come apart) over it. One little square each.
// VERTEX and LETTERS choose which half and which kind; chip.js puts them in.
precision highp float;precision highp int;precision highp sampler2D;
uniform vec2 size,full,cell;uniform float aspect;uniform vec3 eye,F,R,U;uniform sampler2D A,sheet;
// The last colouring: the edges after a hit, then slow time drains toward one cold green but for what is warm, then the dark.
uniform float deep,dark,hurt;
vec3 last(vec3 c,vec2 uv){vec2 e=uv*2.-1.;c=mix(c,vec3(.10,0.,.01),clamp((dot(e,e)-.35)*.9,0.,1.)*hurt);
 float l=dot(c,vec3(.3,.6,.1)),k=deep*.55*(1.-min(max(c.r-c.g,0.)*255./90.,1.));c+=(vec3(l*.62,l*1.10+.02,l*.92+.024)-c)*k;return c*(1.-dark);}
/// Where a point stands on the screen, -1 to 1, and how far off; -1 behind you.
vec3 seen(vec3 p){vec3 v=p-eye;float z=dot(v,F);return z<.05?vec3(0,0,-1):vec3(dot(v,R)/z/.86,dot(v,U)/z/(.86*aspect),length(v));}
#ifdef VERTEX
layout(location=1) in vec4 p;layout(location=2) in vec3 col;layout(location=3) in vec3 glow;layout(location=4) in vec3 next;
flat out vec3 vCol,vGlow;flat out vec4 where;flat out vec3 to;
void main(){vec3 s=seen(p.xyz);vec2 corner=vec2(gl_VertexID&1,gl_VertexID>>1);vCol=col;vGlow=glow;gl_Position=vec4(2.,2.,2.,1.);if(s.z<0.)return;
#ifdef LETTERS
 // On whole dots, so the letter stays sharp; hidden where something nearer stands.
 vec2 at=floor((s.xy*.5+.5)*full-cell*.5);ivec2 q=ivec2((s.xy*.5+.5)*size);if(any(lessThan(q,ivec2(0)))||any(greaterThanEqual(q,ivec2(size)))||texelFetch(A,q,0).a<s.z-.1)return;
 where=vec4(at,p.w,s.z);gl_Position=vec4((at+corner*cell)/full*2.-1.,0.,1.);
#else
 float w=size.x/480.,r=clamp(p.w/max(s.z,.15),.6,7.)*w;vec2 at=(s.xy*.5+.5)*size;where=vec4(at,r,s.z);
 // Lights that follow each other closely are one stroke, not beads.
 vec3 s2=seen(next);to=vec3(at,s.z);if(s2.z>0.&&distance(p.xyz,next)<.07)to=vec3((s2.xy*.5+.5)*size,s2.z);
 gl_Position=vec4(mix(min(at,to.xy)-r-1.,max(at,to.xy)+r+1.,corner)/size*2.-1.,0.,1.);
#endif
}
#else
flat in vec3 vCol,vGlow;flat in vec4 where;flat in vec3 to;layout(location=0) out vec4 oCol;
#ifdef LETTERS
void main(){vec2 f=gl_FragCoord.xy-where.xy;int n=int(where.z+.5);ivec2 s=ivec2(cell);float ink=texelFetch(sheet,ivec2((n&15)*s.x+int(f.x),(n>>4)*s.y+s.y-1-int(f.y)),0).r;
 if(ink<.02)discard;oCol=vec4(last(vCol,gl_FragCoord.xy/full),ink);}
#else
layout(location=1) out vec4 oGlow;layout(location=2) out uvec4 oId;
void main(){vec2 d=to.xy-where.xy,q=gl_FragCoord.xy-where.xy;float k=clamp(dot(q,d)/max(dot(d,d),1e-4),0.,1.),far=mix(where.w,to.z,k);
 if(length(q-d*k)>where.z)discard;oCol=vec4(vCol,far);oGlow=vec4(vGlow,6.);oId=floatBitsToUint(vec4(0.));gl_FragDepth=clamp((far-.1)/500.,0.,1.);}
#endif
#endif
