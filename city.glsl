#version 300 es
precision highp float; precision highp int; precision highp sampler2D;
uniform sampler2D D, sheet, letters; uniform vec2 size; uniform float aspect, time, letterMode, green;
uniform vec3 eye, F, R, U; uniform vec4 world; uniform vec2 grid; // ox oy hmax repos
uniform vec4 feet[40]; uniform int nFeet; // x y heading kind: 0 a person, 1 a car, 2 a motorcycle, 10 more when its lamps are lit
uniform int bCell, bItem, bPart, bTree, bCrate, bStreet, bRepo;
layout(location=0) out vec4 oCol; layout(location=1) out vec4 oGlow; layout(location=2) out uvec4 oId;
const float CELL=.8, FAR=1e9, PI=3.14159265;
const vec3 SUN=vec3(-.817,.383,.431), SUNL=vec3(1.30,.78,.46), SKYL=vec3(.34,.40,.66);
vec4 at(int i){return texelFetch(D,ivec2(i&2047,i>>11),0);}
float item(int i){return at(bItem+(i>>2))[i&3];}
float hash(uint a,uint b){uint h=a*374761393u+b*668265263u;h=(h^(h>>13))*1274126177u;return float((h^(h>>16))>>8)/16777216.;}
uint fl(float v){return uint(int(floor(v)));}
float sm(float x){float t=clamp(x,0.,1.);return t*t*(3.-2.*t);}
vec3 hsl(float h,float s,float l){vec3 k=mod(vec3(0.,8.,4.)+h/30.,12.);return l-s*min(l,1.-l)*clamp(min(k-3.,9.-k),-1.,1.);}
float noise(vec2 p){vec2 i=floor(p),f=smoothstep(0.,1.,p-i);
  #define H(a,b) hash(uint(int(a)),uint(int(b)))
  return mix(mix(H(i.x,i.y),H(i.x+1.,i.y),f.x),mix(H(i.x,i.y+1.),H(i.x+1.,i.y+1.),f.x),f.y);}
vec3 sky(vec3 d){float fla=max(length(d.xy),1e-4),t=clamp(dot(d.xy,SUN.xy)/(fla*.9),-1.,1.)*.5+.5,e=max(d.z,0.);
  vec3 lo=mix(vec3(.19,.14,.29),vec3(.86,.40,.21),t*t),mi=mix(vec3(.095,.085,.22),vec3(.33,.14,.29),t*t);
  return mix(mix(lo,mi,sm(e/.17)),vec3(.016,.026,.078),sm((e-.08)/.55));}
struct Hit{float t;int of;int face;}; // face: 0 x 1 y 2 flat 3 trunk 4 leaves 5 6 slopes 7 curved 8 dome
bool slab(vec3 o,vec3 iv,vec3 lo,vec3 hi,float far,out float t0,out float t1,out int f){
  vec3 a=(lo-o)*iv,b=(hi-o)*iv,n=min(a,b),x=max(a,b);t0=n.x;f=0;if(n.y>t0){t0=n.y;f=1;}if(n.z>t0){t0=n.z;f=2;}
  t1=min(x.x,min(x.y,x.z));return t0<t1&&t1>0.&&t0<far;}
void slopes(vec4 a,vec4 b,out vec4 s0,out vec4 s1){float mx=(a.x+a.y)*.5,my=(a.z+a.w)*.5;int f=int(b.z);bool ax=f==1||f==3;s1=vec4(0);
  if(f<3){float k=(b.y-b.w)/((ax?a.w-a.z:a.y-a.x)*.5);vec3 n0=ax?vec3(0,-k,1):vec3(-k,0,1),n1=ax?vec3(0,k,1):vec3(k,0,1);vec3 m=vec3(mx,my,b.y);s0=vec4(n0,dot(n0,m));s1=vec4(n1,dot(n1,m));}
  else{float k=(b.y-b.w)/(ax?a.w-a.z:a.y-a.x);vec3 n=ax?vec3(0,-k,1):vec3(-k,0,1);s0=vec4(n,dot(n,vec3(a.y,a.w,b.y)));}}
bool part(int k,vec3 o,vec3 d,vec3 iv,float far,out float t,out int face){int i=bPart+k*9;vec4 a=at(i),b=at(i+1);float t0,t1;
  if(!slab(o,iv,vec3(a.x,a.z,b.x),vec3(a.y,a.w,b.y),far,t0,t1,face))return false;int f=int(b.z);
  if(f>=1&&f<=4){vec4 s[2];slopes(a,b,s[0],s[1]);for(int j=0;j<2;j++){if(s[j].z==0.)continue;float al=dot(s[j].xyz,d),of=s[j].w-dot(s[j].xyz,o);
      if(abs(al)<1e-7){if(of<0.)return false;}else if(al<0.){if(of/al>t0){t0=of/al;face=5+j;}}else t1=min(t1,of/al);}}
  else if(f==5){vec2 m=vec2(a.x+a.y,a.z+a.w)*.5;float r=(a.y-a.x)*.5;vec2 q=o.xy-m;float fl2=max(dot(d.xy,d.xy),1e-9),bb=dot(q,d.xy),c=bb*bb-fl2*(dot(q,q)-r*r);if(c<=0.)return false;
    t=(-bb-sqrt(c))/fl2;float z=o.z+d.z*t;if(t>1e-4&&t<far&&z>=b.x&&z<=b.w){face=7;return true;}
    float rise=b.y-b.w,ball=(r*r+rise*rise)/(2.*rise);vec3 mm=vec3(m,b.y-ball)-o;bb=dot(mm,d);c=bb*bb-dot(mm,mm)+ball*ball;if(c<=0.)return false;t=bb-sqrt(c);face=8;return t>1e-4&&t<far&&o.z+d.z*t>b.w;}
  if(t0<t1&&t1>0.&&t0<far){t=max(t0,1e-4);return true;}return false;}
void crown(vec4 a,float ph,out vec4 b[3]){float s=sin(time*.9+ph)*a.w*.05;b[0]=vec4(a.x+s,a.y,a.z+a.w*.75,a.w);b[1]=vec4(a.x-a.w*.34+s*1.7,a.y+a.w*.22,a.z+a.w*1.5,a.w*.66);b[2]=vec4(a.x+a.w*.42+s*1.3,a.y-a.w*.2,a.z+a.w*1.1,a.w*.7);}
// The crown has leaves of its own: its edge is broken up by a fine grain, more the nearer you are.
bool tree(int k,vec3 o,vec3 d,float far,out float t,out int face){vec4 a=at(bTree+k*2),e=at(bTree+k*2+1),b[3];t=far;face=0;
  vec3 mid=vec3(a.xy,a.z+a.w*1.1)-o;float along=dot(mid,d),miss=dot(mid,mid)-along*along;
  if(miss<a.w*a.w*3.6){crown(a,e.x,b);for(int j=0;j<3;j++){vec3 m=b[j].xyz-o;float x=dot(m,d),q=x*x-dot(m,m)+b[j].w*b[j].w;if(q>0.){float h=x-sqrt(q);if(h>.01&&h<t){vec3 g=o+d*h-b[j].xyz;vec3 cl=floor(g*64.);float edge=q/(b[j].w*b[j].w);if(edge<.42&&hash(fl(cl.x)*7u^fl(cl.z),fl(cl.y)^uint(k))>.30+edge*1.7)continue;t=h;face=4;}}}}
  vec2 p=a.xy-o.xy;float f=max(dot(d.xy,d.xy),1e-9),x=dot(p,d.xy),q=x*x-f*(dot(p,p)-e.z*e.z);
  if(q>0.){float h=(x-sqrt(q))/f,z=o.z+d.z*h;if(h>.01&&h<t&&z>0.&&z<a.z+a.w*.3){t=h;face=3;}}return face!=0;}
Hit shoot(vec3 o,vec3 d,float far,bool any){Hit h=Hit(far,-1,0);vec3 iv=1./mix(d,vec3(1e-7),lessThan(abs(d),vec3(1e-7)));
  vec2 lo=(world.xy-o.xy)*iv.xy,hi=(world.xy+grid*CELL-o.xy)*iv.xy;float t0=max(max(min(lo.x,hi.x),min(lo.y,hi.y)),0.),t1=min(min(max(lo.x,hi.x),max(lo.y,hi.y)),far);
  if(o.z>world.z){if(d.z>=0.)return h;t0=max(t0,(world.z-o.z)*iv.z);}else if(d.z>0.)t1=min(t1,(world.z-o.z)*iv.z);
  if(t0>=t1)return h;vec3 p=o+d*(t0+1e-4);ivec2 c=clamp(ivec2((p.xy-world.xy)/CELL),ivec2(0),ivec2(grid)-1),s=ivec2(d.x>=0.?1:-1,d.y>=0.?1:-1);
  vec2 dt=abs(CELL*iv.xy),tn=(world.xy+vec2(c+ivec2(s.x>0,s.y>0))*CELL-o.xy)*iv.xy;float en=t0;
  for(int n=0;n<220;n++){float ex=min(tn.x,tn.y);int i=bCell+(c.y*int(grid.x)+c.x)*3;vec4 top=at(i+2);
    if(min(o.z+d.z*en,o.z+d.z*ex)<=top.x){vec4 l=at(i);float t;int f;
      for(int j=0;j<int(l.y);j++){int k=int(item(int(l.x)+j));if(part(k,o,d,iv,h.t,t,f)){h=Hit(t,k,f);if(any)return h;}}
      for(int j=0;j<int(l.w);j++){int k=int(item(int(l.z)+j));if(tree(k,o,d,h.t,t,f)){h=Hit(t,k,f);if(any)return h;}}}
    if(h.of>=0&&h.t<=ex)return h;if(ex>=t1)return h;en=ex;if(tn.x<tn.y){tn.x+=dt.x;c.x+=s.x;}else{tn.y+=dt.y;c.y+=s.y;}
    if(c.x<0||c.y<0||c.x>=int(grid.x)||c.y>=int(grid.y))return h;}return h;}
float ink(int crate,float line,float col,vec2 in_,float lod){vec4 c=at(bCrate+crate*2+1);if(c.w<1.)return 0.;float i=c.z+mod(line*71.+col,c.w);ivec2 q=ivec2(int(i)&1023,int(i)>>10);
  float n=floor(texelFetch(letters,q,0).r*255.+.5);return textureLod(sheet,(vec2(mod(n,16.),floor(n/16.))+clamp(in_,.03,.97))/vec2(16.,8.),lod).r;}
struct S{vec3 col,glow;float t,id,u,v,mark;};
S surface(vec3 o,vec3 d,Hit h,float pix,bool plain){vec3 p=o+d*h.t;S s;s.t=h.t;s.glow=vec3(0);s.mark=0.;s.u=0.;s.v=p.z;
  if(h.face==3||h.face==4){vec4 a=at(bTree+h.of*2),e=at(bTree+h.of*2+1);s.id=20000.+float(h.of*2+(h.face==3?1:0));
    if(h.face==3){s.col=vec3(.16,.09,.06)*(.8+.5*hash(uint(p.z*60.),uint(h.of)));s.mark=3.;return s;}
    vec4 b[3];crown(a,e.x,b);vec4 c=b[0];float m=9.;for(int j=0;j<3;j++){float g=abs(length(p-b[j].xyz)-b[j].w);if(g<m){m=g;c=b[j];}}
    vec3 n=normalize(p-c.xyz),q=(p-c.xyz)*(letterMode>0.?80./(1.+h.t*.5):110./(1.+h.t*.2));float leaf=hash((fl(q.x)*7u)^fl(q.z),fl(q.y)^uint(h.of));
    float fa=max(dot(n,SUN),0.);bool lit=fa>0.&&(plain||shoot(p+n*.01,SUN,12.,true).of<0);vec3 li=SKYL*(.85+.45*n.z)+(lit?SUNL*(.15+.85*fa):vec3(0));float own=hash(uint(h.of),5u);
    vec3 alb=e.y<.5?hsl(108.+40.*own,.55,.24+.20*leaf):e.y<1.5?hsl(40.+14.*own,.34,.25+.16*leaf):hsl(2.+14.*leaf,.85,.34+.14*leaf);
    s.col=alb*li*1.15*(.65+.6*leaf);s.glow=alb*(e.y>1.5?.45:.03);s.mark=4.;s.u=leaf;return s;}
  int i=bPart+h.of*9;vec4 a=at(i),b=at(i+1),c2=at(i+2),w0=at(i+3),w1=at(i+4),bn=at(i+5),bb=at(i+6),mi=at(i+7),dr=at(i+8);
  vec2 m=vec2(a.x+a.y,a.z+a.w)*.5;float r=(a.y-a.x)*.5,hue=c2.x,fresh=c2.y;int kind=int(c2.z);uint seed=uint(c2.w);vec3 n;vec4 s0,s1;
  if(h.face==0)n=vec3(-sign(d.x),0,0);else if(h.face==1)n=vec3(0,-sign(d.y),0);else if(h.face==5||h.face==6){slopes(a,b,s0,s1);n=normalize(h.face==5?s0.xyz:s1.xyz);}
  else if(h.face==7)n=normalize(vec3(p.xy-m,0));else if(h.face==8)n=normalize(vec3(p.xy-m,r));else n=vec3(0,0,-sign(d.z));
  float u,wide;if(h.face==0){u=d.x>0.?a.w-p.y:p.y-a.z;wide=a.w-a.z;}else if(h.face==7){u=(atan(p.x-m.x,p.y-m.y)+PI)*r;wide=2.*PI*r;}else{u=d.y>0.?p.x-a.x:a.y-p.x;wide=a.y-a.x;}
  int side=h.face==0||h.face==7?0:h.face==1?1:h.face==2?2:3;s.id=1.+float(h.of*4+side);s.u=u;
  float foot=h.t*pix/max(abs(dot(n,d)),.25),fa=max(dot(n,SUN),0.);bool sun=fa>0.&&(plain||shoot(p+n*.003,SUN,24.,true).of<0);
  vec3 sl=sun?SUNL*(.25+.75*fa):vec3(0),amb=SKYL*(.88+.20*n.x+.12*abs(n.y));
  if(int(b.z)==6){bool lamp=p.z>b.y-(kind==4?.035:.05),st=kind>=3,on=st||fract(time*.45+hash(seed,9u))<.5;
    if(lamp&&on){s.col=st?vec3(1,.97,.86):vec3(1,.22,.14);s.glow=st?vec3(1,.9,.7)*1.2:vec3(1,.16,.08)*1.3;s.mark=6.;}else{s.col=hsl(hue,.25,.42)*(amb+sl);s.mark=1.;}return s;}
  if(side>=2){if(n.z<0.){float al=mi.w>.5?p.x-m.x:p.y-m.y;if(abs(abs(fract(al/.22))-.5)<.14){s.col=vec3(1,.84,.52)*.8;s.glow=vec3(1,.7,.35)*.3;}else s.col=hsl(hue,.3,.1);return s;}
    float edge=min(min(p.x-a.x,a.y-p.x),min(p.y-a.z,a.w-p.y)),gr=(hash(uint(p.x*7.),uint(p.y*7.))-.5)*(1.-sm(foot*9.-.4));
    if(kind==1){float bar=(min(fract(p.x/.09),fract(p.y/.09))<.14?1.:0.)*(1.-sm(foot/.05));vec3 c=vec3(.10,.30,.17)*(.8+2.*gr)+(amb+sl*.3)*.16;s.col=mix(c,vec3(.62,.74,.70)*.7,bar);s.glow=c*.1;return s;}
    vec3 alb=hsl(hue,.5,.17+.33*fresh+gr*.06);bool sp=n.z<.98;float tile=sp&&foot<.04?.8+.35*fract(p.z/.035):1.,rim=!sp&&edge<max(.045,foot)?1.-sm((foot-.08)/.2):0.;
    // Seams and gravel on a flat roof, seen from close by.
    if(!sp&&foot<.012){float k=1.-foot/.012;alb*=1.+k*(.35*(noise(p.xy*70.)-.5)-(min(fract(p.x/.24),fract(p.y/.24))<.04?.4:0.));}
    vec3 c=alb*(SKYL*(.6+.65*n.z)+sl*.75)*tile;c=mix(c,hsl(hue,.6,.62)*(sun?1.:.55),rim*.55)+alb*fresh*.55;if(mi.y>.5){s.col=mix(c,vec3(.36,.98,.62),.6);s.glow=vec3(.36,.98,.62)*.45;}else{s.col=c;s.glow=alb*fresh*fresh*.22;}return s;}
  vec3 alb=hsl(hue,.36,.40);if(foot<.03&&abs(letterMode-.6)>.01){float k=1.-sm((foot-.012)/.018),row=fract(p.z/.16),co=fract(u/.12),sh=1.;int fi=int(hash(uint(mi.x),0x31u)*4.);
    if(h.face==7)sh=row<.14?1.4:1.;else if(fi==1&&row<.12)sh=1.45;else if(fi==2&&co<.2)sh=1.4;else if(fi==3&&(row<.05||fract(u/.24+floor(p.z/.16)*.5)<.035))sh=.55;alb*=1.+(sh-1.)*k;}
  // Close by, the wall is laid in courses.
  if(foot<.006&&abs(letterMode-.6)>.01){float k=1.-foot/.006,ro=floor(p.z/.02),q=fract(u/.05+.5*mod(ro,2.));alb*=1.+k*((fract(p.z/.02)<.12||q<.05?-.28:0.)+.16*(hash(uint(ro),fl(u/.05+.5*mod(ro,2.)))-.5));}
  float soft=.45+.55*sm(p.z/.55);vec3 wall=alb*(amb+sl)*soft;
  if(kind==1){float leaf=hash(uint(u*34.)^seed,uint(p.z*34.)),hi=.55+.45*hash(uint(u*9.),seed);vec3 pl=p.z<b.w*hi?vec3(.12,.42,.16)*(.35+.75*leaf):vec3(.05,.13,.10);bool bar=fract(u/.09)<.13||fract(p.z/.15)<.09;wall=bar&&foot<.05?vec3(.55,.68,.62)*(amb+sl*.6):pl+(amb+sl)*.05;}
  vec3 c=wall,g=kind==1?wall*.06:vec3(0),glass=hsl(hue,.3,.055)+sky(vec3(d.xy,-d.z))*.13;
  // Code on the wall, letter by letter, sharp as far as the picture allows.
  if(letterMode<.5&&kind==0||letterMode<.5&&kind==3){float lw=.026,lh=.052;vec2 q=vec2(u/lw,p.z/lh);float k=1.-sm((foot-.006)/.010);
    if(k>0.){float ln=floor(q.y),co=floor(q.x);float t=ink(int(mi.x),ln+mod(c2.w,97.),co,vec2(fract(q.x),1.-fract(q.y)),max(0.,log2(foot/lw*32.)));
      float column=floor(u/.075),hh=hash(uint(column),seed^41u),head=fract(time*(.1+hh*.6)+hh*31.)*1.6,be=head-(b.w-p.z)/(b.w-b.x);bool fall=hh<.22&&be>0.&&be<.3;
      vec3 tint=fall?vec3(.72,1.,.86):hsl(hue,.55,.80);c=mix(c,tint,t*k*(fall?.9:.42));g+=tint*t*k*(fall?.30:.02);}}
  vec4 w=side==0?w0:w1;float cols=w.x,rows=w.y,cnt=w.z,pub=w0.w,fns=w1.w;
  if(cnt>0.){float cw=wide/cols,ch=(bn.y-bn.x)/rows,fine=sm((foot/min(cw,ch)-.34)/.45),share=.38*cnt/(cols*rows),pb=pub/max(fns,1.);vec3 ev=mix(wall,mix(glass,vec3(.95,.74,.40),pb),share),eg=vec3(1,.72,.34)*.22*pb*share;
    if(p.z>bn.x&&p.z<bn.y&&u>0.&&u<wide){vec2 q=vec2(u/cw,(bn.y-p.z)/ch),cc=min(floor(q),vec2(cols,rows)-1.),f=q-cc;float k=cc.y*cols+cc.x;vec3 ne=c,ng=g;
      if(k<cnt&&f.x>.17&&f.x<.83&&f.y>.16&&f.y<.80){s.mark=1.;float P=min(ceil(pub*cnt/max(fns,1.)),cnt);
        if(floor((k+1.)*P/cnt)>floor(k*P/cnt)){float hh=hash(uint(k)^0x5a5au,seed),dim=hh<.09?.72+.28*sin(time*(.3+hh*4.)+hh*60.):1.;vec3 wa=mix(vec3(1,.76,.36),vec3(1,.90,.62),hash(uint(k),seed^3u));
          // A room behind the pane: floor, back wall, a lamp, now and then somebody at the desk.
          vec2 par=(f-vec2(.5,.48));if(foot<cw*.05){vec3 rd=side==0?vec3(d.y*sign(-d.x),d.z,abs(d.x)):vec3(d.x*sign(d.y),d.z,abs(d.y));vec2 bk=par+vec2(rd.x,-rd.y)/max(rd.z,.2)*.35;
            float room=abs(bk.x)<.42&&abs(bk.y)<.36?1.:.72;room*=bk.y>.30?.62:1.;float who=hash(uint(k)^77u,seed);if(who<.30){vec2 z=bk-vec2((who/.30-.5)*.5,.08);if(length(z*vec2(1.,.9))<.075||(abs(z.x)<.12&&z.y>.09))room*=.22;}
            wa*=room*(1.15-.5*length(bk-vec2(0.,-.3)));}
          ne=wa*.8*dim;ng=wa*.26*dim;}else ne=glass;
        if(foot<cw*.10&&(abs(f.x-.5)<.03||abs(f.y-.48)<.035))ne*=.55;}
      else if(k<cnt&&f.x>.12&&f.x<.88&&f.y>=.80&&f.y<.90)ne=wall*1.5+vec3(.04,.04,.05);c=mix(ne,ev,fine);g=mix(ng,eg,fine);}}
  bool street=bn.z<.5?h.face==0&&d.x>0.:bn.z<1.5?h.face==0&&d.x<0.:bn.z<2.5?h.face==1&&d.y>0.:bn.z<3.5?h.face==1&&d.y<0.:false;
  float off=h.face==0?p.y-(bb.z+bb.w)*.5:p.x-(bb.x+bb.y)*.5;
  if(street&&b.x==0.&&kind!=2){float dw=h.face==0?dr.x:dr.y,dh=dr.z,x=abs(off),fr=max(.016,foot*.8),k=1.-sm((foot-.06)/.14);
    if(x<dw*.5+fr&&p.z<dh+fr&&k>0.){s.mark=2.;bool en=bn.w>.5;vec3 br=en?vec3(1,.86,.52):vec3(.96,.66,.30),dd,sh;if(x>dw*.5||p.z>dh){dd=br*.9;sh=br*.25;}else{float inn=1.-p.z/dh;dd=br*(en?.28+.48*inn:.12+.35*inn);sh=dd*(en?.22:.12);
        if(en&&(x<.008||abs(p.z-dh*.72)<.008)){dd*=.35;sh=vec3(0);}
        if(!en&&foot<.006){vec2 pn=abs(vec2(off/dw*2.,p.z/dh*2.-1.));float ed=max(abs(pn.x-.5),abs(pn.y-.5)*1.);if(abs(ed-.38)<.03)dd*=.55;if(length(vec2(off-dw*.36,p.z-dh*.46))<.007){dd=br*1.3;sh=br*.4;}}}
      c=mix(c,dd,k);g=mix(g,sh,k);}}
  if(mi.z>.5){bool th=(h.face==0)!=(mi.w>.5);vec3 L=vec3(1,.84,.52);if(b.x==0.&&th){float k=.18+.5*sm(p.z/b.y);c+=L*alb*k*1.6;g+=L*.03*k;}
    else if(!th){vec4 q=h.face==0?vec4(a.z,a.w,bb.z,bb.w):vec4(a.x,a.y,bb.x,bb.y);float z=h.face==0?p.y:p.x;if((b.x==0.&&((z-q.x<.022&&q.x>q.z+.01)||(q.y-z<.022&&q.y<q.w-.01)))||(b.x>0.&&p.z<b.x+.03)){c=L*.85;g=L*.22;s.mark=2.;}}}
  if(p.z>b.w-max(.035,foot*.8)){float k=1.-sm((foot-.07)/.2);vec3 t=hsl(hue,.65,.55)*(.6+.5*fresh);c=mix(c,t,.8*k);g+=t*.16*fresh*k;}
  s.col=c;s.glow=g;return s;}
void ground(vec3 d,vec3 p,float t,float pix,out vec3 col,out vec3 glow){float foot=t*pix/max(-d.z,.06);vec3 alb=vec3(.060,.068,.092),emit=vec3(0);glow=vec3(0);bool plate=false;float soft=1.;
  ivec2 c=ivec2(floor((p.xy-world.xy)/CELL));bool in_=c.x>=0&&c.y>=0&&c.x<int(grid.x)&&c.y<int(grid.y);
  if(in_){int i=bCell+(c.y*int(grid.x)+c.x)*3;vec4 l=at(i),m=at(i+1);
    for(int j=0;j<int(m.y);j++){int k=bCrate+int(item(int(m.x)+j))*2;vec4 q=at(k),e=at(k+1);if(p.x<q.x||p.x>q.y||p.y<q.z||p.y>q.w)continue;
      alb=p.y<e.y?hsl(126.,.45,.11+.06*noise(p.xy*60.)*(1.-sm(foot*20.))+.03*noise(p.xy*14.)):hsl(e.x,.45,.14);plate=true;
      if(p.y>=e.y&&foot<.02){float ro=floor(p.y/.08);if(fract(p.y/.08)<.06||fract(p.x/.12+.5*mod(ro,2.))<.04)alb*=.72;}
      float ed=min(min(p.x-q.x,q.y-p.x),min(p.y-q.z,q.w-p.y));if(ed<max(.06,foot*.7)){float k2=1.-sm((foot-.1)/.3);emit=hsl(e.x,.7,.46)*(.2+.45*k2);glow=emit*.2*k2;}}
    for(int j=0;j<int(m.w);j++){int k=bStreet+int(item(int(m.z)+j))*2;vec4 q=at(k),e=at(k+1);if(p.x<q.x||p.x>q.y||p.y<q.z||p.y>q.w)continue;
      bool ax=e.y>.5;float al=ax?p.x-q.x:p.y-q.z,off=ax?p.y-(q.z+q.w)*.5:p.x-(q.x+q.y)*.5,ha=(ax?q.w-q.z:q.y-q.x)*.5,lo=ax?q.y-q.x:q.w-q.z,walk=e.z,sd=abs(off),fine=1.-sm((foot-.03)/.10);int cl=int(e.x);plate=true;emit=vec3(0);
      if(cl==3){float ro=floor(al/.07),jo=(ro-2.*floor(ro/2.))*.5;alb=vec3(.070,.078,.094)*(.85+.35*hash(fl(ro),fl(off/.11+jo))*fine);if(fract(al/.07)<.10||fract(off/.11+jo)<.08)alb*=1.-.45*fine;alb*=1.+.3*(noise(p.xy*90.)-.5)*(1.-sm(foot*60.));}
      else if(sd>ha-walk){alb=vec3(.120,.128,.146);if(fract(al/.16)<.05||fract((sd-ha)/.16)<.05)alb*=1.-.3*fine;if(sd<ha-walk+max(.022,foot*.5))alb=vec3(.26,.28,.31);alb*=1.+.25*(noise(p.xy*110.)-.5)*(1.-sm(foot*60.));}
      else{alb=vec3(.036,.040,.050)*(.9+.25*noise(p.xy*30.)*fine)*(1.+.5*(noise(p.xy*160.)-.5)*(1.-sm(foot*70.)));float en=min(al,lo-al);vec3 wh=vec3(.42,.45,.47)*(.35+.65*fine);
        #define LINE(a,w) (abs(sd-(a))<max(w,foot*.6))
        if(en>.10&&en<.34){if(fract(off/.10)<.5)alb=wh;}else if(en>.40){bool da=fract(al/.42)<.5;bool mk=cl==0?LINE(.022,.008)||(da&&LINE((ha-walk)*.5,.008)):cl==1?da&&LINE(0.,.009):false;if(mk)alb=cl==0&&sd<.05?vec3(.62,.42,.12):wh;}
        // A drain cover now and then.
        float dn=floor(al/3.1);vec2 dc=vec2(al-(dn+.3)*3.1,off-(ha-walk)*.62);if(length(dc)<.05&&foot<.02)alb=vec3(.10,.11,.12)*(fract(dc.x/.014)<.4?.4:1.);}
      float st=e.w;if(st>0.){float n=floor(al/st);for(float mm=n-1.;mm<=n+1.;mm++){if(mm<0.||mm>=floor(lo/st))continue;for(float sg=-1.;sg<2.;sg+=2.){if(cl>0&&(mod(mm,2.)<.5)!=(sg>0.))continue;
          vec2 dd=vec2(al-(mm+.5)*st,off-sg*(ha-walk+.05));float k=max(1.-length(dd)/.95,0.);emit+=(alb*3.2+vec3(.035,.028,.014))*vec3(1,.86,.58)*k*k;}}}
      break;}
    float nr=.25;for(int j=0;j<int(l.y);j++){int k=bPart+int(item(int(l.x)+j))*9;vec4 a=at(k),b=at(k+1);if(b.x>0.)continue;nr=min(nr,length(max(max(vec2(a.x,a.z)-p.xy,p.xy-vec2(a.y,a.w)),0.)));}soft=.35+.65*sm(nr/.25);}
  for(int j=0;j<int(world.w);j++){vec4 q=at(bRepo+j);vec2 dd=max(q.xz-p.xy,p.xy-q.yw);float ed=abs(max(dd.x,dd.y));if(ed>.6)continue;vec3 am=vec3(1,.64,.14);float ln=min(max(.05,foot*.6),.2),fade=sqrt(min(.1/ln,1.));
    if(ed<ln){emit=am*.46*fade;glow=am*.16*fade;}else if(ed<.55)alb+=am*.16*(1.-ed/.55);if(ed>.17&&ed<.17+max(.03,foot*.5)&&foot<.2){float al=abs(dd.x)<abs(dd.y)?p.y:p.x;if(fract(al*1.6-time*.8)<.45){emit=am*.34;glow=am*.1;}}
    float dy=min(abs(p.y-q.z),abs(p.y-q.w));if(dy<.6&&p.x>q.x-.3&&p.x<q.y+.3){float n=floor((p.x-q.x)/1.15+.5),dx=p.x-q.x-n*1.15,ds=length(vec2(dx,dy));if(ds<.095){float ri=ds<.025||(ds>.048&&ds<max(.066,foot))?1.:.25;emit=vec3(1,.8,.34)*(.25+.55*ri);glow=emit*.35;}else if(ds<.6){float k=1.-ds/.6;alb+=vec3(1,.64,.14)*.3*k*k;}}}
  bool sh=shoot(vec3(p.xy,.004),SUN,24.,true).of>=0;col=alb*(SKYL*1.35+(sh?vec3(0):SUNL*.85))*soft+emit;
  // Who stands here darkens the ground, and lit lamps throw a beam ahead.
  for(int i=0;i<nFeet;i++){vec4 w=feet[i];vec2 q=p.xy-w.xy;if(w.w<.5){float n=length(q)/.068;if(n<1.)col*=.35+.65*sm(n);continue;}
    bool lit=w.w>9.;float r2=dot(q,q);if(r2>(lit?4.2:.3))continue;float s=sin(w.z),c=cos(w.z);vec2 l=vec2(q.x*c-q.y*s,q.x*s+q.y*c)/.154;
    float out_=length(max(abs(l)-(mod(w.w,10.)<1.5?vec2(.88,2.07):vec2(.64,1.06)),0.));if(out_<.35)col*=.30+.70*sm(out_/.35);
    float ah=l.y-1.9;if(lit&&ah>0.&&ah<11.)col+=vec3(1.,.90,.66)*(.22*sm(ah/1.5)*(1.-sm(ah/11.))*(1.-sm(abs(l.x)/(.7+ah*.30))));}
  float pu=sm((noise(p.xy*1.7)-.46)*5.),gz=clamp(1.+d.z,0.,1.),far=1.-.6*sm((t-6.)/20.),k=(.08+.52*gz*gz*gz)*(.55+.75*pu)*(plate?.7:1.)*far*.3;if(k<.012||!in_)return;
  float calm=1.-sm(foot*4.),rip=.012*calm*(1.-pu*.7);vec3 rd=normalize(vec3(d.x+(noise(p.xy*9.+vec2(time*.7,0))-.5)*rip*2.,d.y+(noise(p.xy*9.-vec2(0,time*.6))-.5)*rip*2.,-d.z)),o=vec3(p.xy,.004);
  Hit h=shoot(o,rd,18.,false);vec3 rc,rg=vec3(0);if(h.of>=0){S s=surface(o,rd,h,pix,true);rc=s.col+s.glow*.5;rg=s.glow;}else rc=sky(rd);col=col*(1.-k*.45)+rc*k;glow+=rg*k;}
void main(){vec2 q=vec2(gl_FragCoord.x,size.y-gl_FragCoord.y);float A=(2.*q.x/size.x-1.)*.86,B=-(2.*q.y/size.y-1.)*.86*aspect;vec3 d=normalize(F+R*A+U*B);float pix=1.72/size.x,tg=d.z<-1e-5?-eye.z/d.z:FAR;
  Hit h=shoot(eye,d,min(tg,400.),false);S s;s.id=0.;s.u=0.;s.v=0.;s.mark=0.;s.glow=vec3(0);
  if(h.of>=0)s=surface(eye,d,h,pix,false);else if(tg<400.){vec3 p=eye+d*tg;ground(d,p,tg,pix,s.col,s.glow);s.t=tg;s.u=p.x;s.v=p.y;}else{s.col=sky(d);s.t=60000.;
    vec3 a=d*140.;vec3 c=floor(a);float st=hash(fl(c.x)*31u^fl(c.y),fl(c.z));if(st>.9965&&d.z>.1&&length(fract(a)-.5)<.22)s.col+=vec3(.82,.87,1.)*(st-.9965)*200.*min((d.z-.1)*4.,1.);}
  if(s.t<50000.){float x=s.t/52.,kp=exp(-x*sqrt(x));vec3 hz=sky(normalize(vec3(d.xy,abs(d.z)*.35+.02)))*(.86-.46*sm(-d.z/.16));s.col=mix(hz,s.col,kp);s.glow*=kp;}
  float hot=s.mark==4.&&s.col.r>s.col.g*1.8?0.:1.,k=s.mark==6.?0.:s.mark==2.?green*.45:green*hot;
  #define GREEN(c) {float l=dot(c,vec3(.34,.50,.16)),q=clamp((l-.42)/.55,0.,1.);c=mix(c,mix(vec3(.10,1.02,.40),vec3(.72,1.12,.82),q)*l,k);}
  GREEN(s.col) GREEN(s.glow)
  oCol=vec4(s.col,s.t);oGlow=vec4(s.glow,s.mark);oId=floatBitsToUint(vec4(s.id,s.u,s.v,0));gl_FragDepth=min(s.t/500.,1.);}
