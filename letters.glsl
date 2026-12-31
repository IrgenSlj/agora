#version 300 es
precision highp float;precision highp int;precision highp sampler2D;
vec3 tone(vec3 c){c=max(c,0.);return .012+.988*mix(c,.62+.34*(1.-exp(-(c-.62)/.55)),step(.62,c));}
vec3 bloom(sampler2D G,vec2 uv,float w){float b=log2(max(w/240.,1.));return textureLod(G,uv,b+1.3).rgb*.45+textureLod(G,uv,b+2.4).rgb*.40+textureLod(G,uv,b+3.6).rgb*.75;}
// Sharp letters: every dot keeps its own colour and edge, and the letter over it is chosen per cell and surface. A letter is cut where its surface ends.
uniform sampler2D A,B,D,text,sheet;uniform highp usampler2D C;uniform vec2 size,full,cell;uniform float time,aspect;uniform vec3 eye,F,R,U;uniform int bPart,bCrate,bTree,bLeaf,bCode;out vec4 o;
// The last colouring: the edges after a hit, then slow time drains toward one cold green but for what is warm, then the dark.
uniform float deep,dark,hurt;
vec3 last(vec3 c,vec2 uv){vec2 e=uv*2.-1.;c=mix(c,vec3(.10,0.,.01),clamp((dot(e,e)-.35)*.9,0.,1.)*hurt);
 float l=dot(c,vec3(.3,.6,.1)),k=deep*.55*(1.-min(max(c.r-c.g,0.)*255./90.,1.));c+=(vec3(l*.62,l*1.10+.02,l*.92+.024)-c)*k;return c*(1.-dark);}
float hash(uint a,uint b){uint h=a*374761393u+b*668265263u;h=(h^(h>>13))*1274126177u;return float((h^(h>>16))>>8)/16777216.;}
vec4 at(int i){return texelFetch(D,ivec2(i&2047,i>>11),0);}float luma(vec3 c){return dot(c,vec3(.28,.58,.14));}
const int RAMP[10]=int[](32,46,58,45,61,43,42,111,35,64);const int LEAF[5]=int[](37,38,42,37,64);
vec2 screen(vec3 p){vec3 v=p-eye;float z=max(dot(v,F),.02);return vec2(dot(v,R)/z/.86*.5+.5,.5-dot(v,U)/z/(.86*aspect)*.5)*full;}
// The letters lie on what they are written on: a wall, a roof, a road. Each dot finds its own place there, so a line of code runs to the vanishing point.
uniform sampler2D big;uniform float lay;uniform vec4 world;uniform vec2 grid;uniform int bCell,bItem,bName,bSign;
const float SLIM=.6,LINE=.040,WRITE=40.,WRITING=16.;
vec3 ray(vec2 at){vec2 q=at/full*2.-1.;return F+R*(q.x*.86)+U*(q.y*.86*aspect);}
int word(float i){int k=int(i);return int(texelFetch(text,ivec2(k&1023,k>>10),0).r*255.+.5);}
// The ink of a letter at f within it; gx and gy say how far the next dot is. A letter too small to read becomes the tone of its line.
float glyph(int ch,vec2 f,vec2 gx,vec2 gy){vec2 s=vec2(16.,8.);float small=max(length(gx),length(gy));if(ch<=32)return 0.;
 float v=textureGrad(big,(vec2(ch&15,ch>>4)+clamp(f,.02,.98))/s,gx/s,gy/s).r;return mix(v,.20,smoothstep(.30,.70,small));}
// How much larger the letters of something `away` must be to stay readable: a whole step, and the share of the next.
vec2 steps(float away){float k=max(log2(12.*(cell.x/6.)*away*1.72/full.x/LINE)+1.,0.);return vec2(floor(k),smoothstep(.7,1.,fract(k)));}
vec2 wall(vec4 a,bool x,bool curved,vec3 lead,vec3 d){if(curved){vec2 m=vec2(a.x+a.y,a.z+a.w)*.5,q=eye.xy-m;float r=(a.y-a.x)*.5,g=dot(d.xy,d.xy),b=dot(q,d.xy),t=(-b-sqrt(max(b*b-g*(dot(q,q)-r*r),0.)))/g;vec3 p=eye+d*t;return vec2((atan(p.x-m.x,p.y-m.y)+3.14159265)*r,p.z);}
 if(x){vec3 p=eye+d*(((lead.x>0.?a.x:a.y)-eye.x)/d.x);return vec2(lead.x>0.?a.w-p.y:p.y-a.z,p.z);}
 vec3 p=eye+d*(((lead.y>0.?a.z:a.w)-eye.y)/d.y);return vec2(lead.y>0.?p.x-a.x:a.y-p.x,p.z);}
// Where this wall lost its letters to a shot: along it, down from its top, seconds since. They come back one by one (loose.rs).
uniform vec4 hole[8];uniform int holes;vec3 pit[8];int pits=0;
// 0 while the letter with its middle at m is out, over 1 for a moment when it is written back.
float there(vec2 m,float h){float k=1.;for(int i=0;i<pits;i++){float r=distance(m,pit[i].xy)+(h-.5)*.07;if(r<.15){float t=pit[i].z-3.5-r*22.-h*1.6;k=t<0.?0.:max(k,1.+max(1.-t*1.6,0.));}}return k;}
// A page of code: its text goes on from line to line, as many letters each as the wall is wide.
// A file changed lately writes itself anew: a bright letter runs along the lines, the new text behind it, the old before it. `lately` is 0 to 1, `tall` the height of the wall.
float page(vec2 u,vec2 ux,vec2 uy,float wide,float high,float from,vec4 e,float seed,float lately,float tall,out float fall){vec2 s=vec2(high*SLIM,high),q=u/s;float cols=max(floor(wide/s.x),1.);vec2 c=floor(q);fall=0.;if(c.x<0.||c.x>=cols)return 0.;
 float h=hash(uint(int(c.x)),uint(int(seed))),f=fract(time*(.08+h*.25)+h*31.)*90.-mod(c.y,90.);if(h<.16&&f>0.&&f<7.)fall=1.-f/7.;
 float back=there((c+.5)*s,h);if(back==0.)return 0.;fall=max(fall,back-1.);
 float i=c.y*cols+c.x;if(lately>.3){float t=time/WRITE+hash(uint(int(seed)),77u)*7.,n=cols*max(ceil(tall/high),1.),head=fract(t)*WRITE/WRITING*n,d=i-head;from+=floor(t)*613.;
  if(d>=0.){if(d<cols*.35)return 0.;from-=613.;}else if(head-n<cols)fall=max(fall,1.3*max(1.+d/(cols*.6),0.));}
 return glyph(word(e.z+mod(from+i,e.w)),q-c,(ux-u)/s,(uy-u)/s);}
// One name, its middle at m, along x or y, its head away from you.
float title(vec2 p,vec2 px,vec2 py,vec2 m,bool x,float high,vec2 of){vec2 r=x?vec2(1,0):vec2(0,1),up=x?vec2(0,1):vec2(-1,0);if(dot(m-eye.xy,up)<0.){r=-r;up=-up;}vec2 s=vec2(high*SLIM,-high);
 #define ON(v) (vec2(dot((v)-m,r),dot((v)-m,up))/s+vec2(of.y*.5,.5))
 vec2 q=ON(p);if(q.x<0.||q.x>=of.y||q.y<0.||q.y>=1.)return 0.;return glyph(word(of.x+floor(q.x)),fract(q),ON(px)-q,ON(py)-q);}
// Dots and strokes on the ground, in squares of the world.
float grains(vec2 p,vec2 px,vec2 py,float high,float light){vec2 s=vec2(high*SLIM,high),q=p/s;vec2 c=floor(q);float h=hash(uint(int(c.x)),uint(int(c.y))^77u);
 return glyph(light<.08?32:h<.34?46:h<.50&&light>.2?58:h<.58&&light>.35?43:32,q-c,(px-p)/s,(py-p)/s);}
vec3 hsl(float h,float s,float l){vec3 k=mod(vec3(0.,8.,4.)+h/30.,12.);return l-s*min(l,1.-l)*clamp(min(k-3.,9.-k),-1.,1.);}
// Letters that build. u is the place on the wall, along it and up.
// A brace as tall as its wall, drawn as strokes so that no height stretches it: x from its stem, inwards; y from its middle.
float brace(float x,float y,float half_,float r,float foot){y=abs(y);if(y>half_+r)return 0.;float d=y>half_-r?(x<r?abs(length(vec2(x-r,y-half_+r))-r):9.):y<r?(x>-r?abs(length(vec2(x+r,y-r))-r):9.):abs(x);
 float th=max(r*.24,foot*.5);return 1.-smoothstep(th,th+foot*1.2,d);}
// The same sign over and over from lo on.
float signs(int ch,vec2 lo,vec2 sz,vec2 u,vec2 ux,vec2 uy){vec2 s=vec2(sz.x,-sz.y),q=(u-lo)/s;return glyph(ch,fract(q),(ux-u)/s,(uy-u)/s);}
// What a wall is built of: { } its corners, = its floors, | its posts, -> and a number at the door (what it gives out), < > an arch round it (a trait), // a hedge (comments), # scaffolding (a test fails).
float built(int P,int side,vec3 d,float wide,vec2 u,vec2 ux,vec2 uy,out vec3 tint){vec4 b=at(P+1),c2=at(P+2),w=at(P+3+side),bn=at(P+5),dr=at(P+8);int say=int(dr.w+.5),said=say&127,pub=say>>9;bool ground=b.x==0.;
 float ink=0.,v,high=b.w-b.x;vec3 stone=mix(vec3(.66,1.,.76),hsl(c2.x,.6,.78),.25);tint=stone;
 #define PUT(e,t) {v=(e);if(v>ink){ink=v;tint=t;}}
 if(w.z>0.&&u.y>bn.x-.03&&u.y<bn.y+.02){float cw=wide/w.x,ch=(bn.y-bn.x)/w.y,hi=min(ch*.42,.12);float y=bn.y-u.y,row=floor(y/ch+.5);
  // A floor lies between two rows of windows; a row is as many functions as fit side by side.
  if(row<=w.y&&abs(y-row*ch)<hi*.5)PUT(signs(61,vec2(0.,bn.y-row*ch+hi*.5),vec2(hi*.8,hi),u,ux,uy)*.8,stone)
  if(w.x>1.){float col=floor(u.x/cw+.5);if(col>0.&&col<w.x&&u.y>bn.x&&u.y<bn.y)PUT(signs(124,vec2(col*cw-min(cw*.17,.06),bn.y),vec2(min(cw*.34,.12),min(ch,.24)),u,ux,uy)*.8,stone)}}
 if(int(b.z)!=5){float r=min(clamp(high*.05,.03,.09),wide*.07),y=u.y-b.x-high*.5,foot=max(length(ux-u),length(uy-u)),k=r*1.35;PUT(brace(min(u.x,wide-u.x)-k,y,high*.5-r*.3,r,foot),vec3(.80,1.,.86))}
 if(!ground)return ink;
 bool door=bn.z<.5?side==0&&d.x>0.:bn.z<1.5?side==0&&d.x<0.:bn.z<2.5?side==1&&d.y>0.:bn.z<3.5?side==1&&d.y<0.:false;float dw=side==0?dr.x:dr.y,dh=dr.z,mid=wide*.5;
 float hedge=said>0?.05+.45*float(said)/100.:0.;hedge=min(hedge,high*.6);
 if(u.y<hedge&&!(door&&abs(u.x-mid)<dw*.75))PUT(signs(47,vec2(0.,0.),vec2(.030,.075),u,ux,uy),vec3(.36,.86,.40))
 if((say&128)>0&&(door||bn.z>3.5)){float ah=min(max(dh,.24)*.95,high*.45),aw=min(ah*.62,wide*.30),foot=max(length(ux-u),length(uy-u)),x=abs(u.x-mid)-dw*.5-.05,y=abs(u.y-ah),th=max(.016,foot*.5);vec3 gold=vec3(1.45,1.16,.60);// Two strokes from the door frame out to the point and back.
  if(x>-th&&y<ah)PUT(1.-smoothstep(th,th+foot*1.2,abs(x-aw*(1.-y/ah))*ah/length(vec2(ah,aw))),gold)}
 if(door&&pub>0){int n=pub>99?3:pub>9?2:1;float k=float(n+3),hi=min(.13,wide*.9/(k*SLIM)),x=(u.x-mid)/(hi*SLIM)+k*.5,y=(dh+.03+hi-u.y)/hi;
  if(x>=0.&&x<k&&y>=0.&&y<1.){int i=int(x),t=i==0?45:i==1?62:i==2?32:48+(n-1-(i-3)==2?pub/100:n-1-(i-3)==1?(pub/10)%10:pub%10);vec2 s=vec2(hi*SLIM,-hi);ink*=.15;PUT(glyph(t,fract(vec2(x,y)),(ux-u)/s,(uy-u)/s),vec3(1.5,1.35,.92))}}
 if((say&256)>0)PUT(signs(35,vec2(0.,0.),vec2(.20,.24),u,ux,uy),vec3(1.5,.55,.32))
 return ink;}
void main(){vec2 top=vec2(gl_FragCoord.x,full.y-gl_FragCoord.y),c=floor(top/cell),f=fract(top/cell);ivec2 m=ivec2(size)-1;vec2 k=size/full;
 ivec2 p=min(ivec2(gl_FragCoord.xy*k),m);vec4 a=texelFetch(A,p,0),g=texelFetch(B,p,0),e=uintBitsToFloat(texelFetch(C,p,0));float id=e.x,mk=g.a;vec3 col=a.rgb;
 // The outline of what stands in front, one dot wide.
 float line=0.;if(id>0.&&a.a<30.){for(int i=0;i<4;i++){ivec2 q=clamp(p+ivec2(i==0?1:i==1?-1:0,i==2?1:i==3?-1:0),ivec2(0),m);float d2=texelFetch(A,q,0).a;if(uintBitsToFloat(texelFetch(C,q,0)).r!=id&&a.a<d2+.002)line=1.-a.a/30.;}}
 // What this surface looks like within the letter.
 vec3 sum=vec3(0);vec2 uv=vec2(0);float n=0.,dep=a.a;for(int i=0;i<5;i++){vec2 s=(c+(i==0?vec2(.5):vec2((i&1)==1?.2:.8,i<3?.22:.78)))*cell;ivec2 q=clamp(ivec2(vec2(s.x,full.y-s.y)*k),ivec2(0),m);vec4 e2=uintBitsToFloat(texelFetch(C,q,0)),g2=texelFetch(B,q,0);
  if(e2.x==id&&g2.a==mk){sum+=texelFetch(A,q,0).rgb;if(n==0.)uv=e2.yz;n++;}}
 vec3 mean=n>0.?sum/n:col;if(n==0.)uv=e.yz;vec3 bl=bloom(B,gl_FragCoord.xy/full,size.x);float light=luma(tone(mean+bl));vec3 own=tone(col+bl);
 vec3 leafy=vec3(-1.),wood=vec3(0);float frame=0.;int ch=32;float strong=1.55,lift=.045,back=.58;int q=int(id);uint cx=uint(int(c.x)),cy=uint(int(c.y));
 float st=clamp(sqrt(light)*11.-1.2,0.,9.);ch=RAMP[int(st+.5)];
 // People and vehicles wear the code of their crate, hung on the top of their shape; faces, hands and lamps stay plain.
 if(q>=30000){if(mk==7.){vec2 r=c-floor(e.yz*full/cell);int i=int(e.w+mod((r.y+400.)*61.+r.x+4000.,1800.));int t=int(texelFetch(text,ivec2(i&1023,i>>10),0).r*255.+.5);ch=t>32?t:32;strong=1.5;lift=.04;back=.66;}else{ch=32;back=1.;}}
 else if(id==0.){if(a.a>50000.){float h=hash(cx,cy);ch=luma(own)>.3?42:32;back=1.;}
  else{float h=hash(uint(int(floor(uv.x*9.))),uint(int(floor(uv.y*9.)))+7u);if(light<.42)ch=h<.10?46:h<.14?58:h<.17?44:light>.24&&h<.45?45:32;back=.86;strong=1.9;}}
 else if(q>=20000){ch=mk==4.?LEAF[int(hash(cx,cy^uint(q))*4.99)]:124; if(mk==4.){own=mix(own,tone(mean+bl),.7);strong=1.9;}else strong=1.6;back=.44;
  // A crown close by is written in the code of its own tests, a line to each height, counted from its middle so that the words stay on it.
  int k2=(q-20000)/2;vec4 w=at(bLeaf+k2);if(mk==4.&&w.y>0.&&a.a<7.){vec4 t=at(bTree+k2*2),t2=at(bTree+k2*2+1);vec3 mid=vec3(t.x,t.y,t.z+t.w);float away=distance(mid,eye);vec2 r=c-floor(screen(mid)/cell);
   float wide=exp2(clamp(ceil(log2(t.w*2.6/max(away,.2)*full.x/cell.x)),4.,8.));int i=int(w.x+mod(r.y*wide+r.x+wide*.5,w.y));int v=int(at(bCode+(i>>2))[i&3]+.5);ch=(v&127)>32?v&127:32;bool ck=v>127;
   vec3 ti=t2.y<.5?(ck?vec3(.93,1.,.62):vec3(.50,.92,.56)):t2.y<1.5?(ck?vec3(.80,1.,.62):vec3(.42,.80,.50)):(ck?vec3(1.,.86,.60):vec3(1.,.52,.42));
   float near=1.-clamp((away-4.)/3.,0.,1.);leafy=(own*1.7+vec3(.02,.07,.02))*(1.-(.30+.40*near)*(ck?1.35:1.))+ti*(.30+.40*near)*(ck?1.35:1.);back=.72;}}
 else if(mk==1.){ch=light>.5?58:light>.3?61:light>.12?46:32;strong=1.35;back=.80;}
 else if(mk==2.){ch=light>.4?35:124;back=.7;strong=1.35;}
 else if(mk==0.&&(q-1)%4<2){int P=bPart+(q-1)/4*9;vec4 box=at(P),b=at(P+1),c2=at(P+2),mi=at(P+7),e2=at(bCrate+int(mi.x)*2+1);
  if(c2.z!=1.&&e2.w>0.){// The code of the file, letter after letter, hung on the far corner of the wall.
   vec3 u,v;if((q-1)%4==0){float X=eye.x<(box.x+box.y)*.5?box.x:box.y;u=vec3(X,box.z,b.x);v=vec3(X,box.w,b.x);}else{float Y=eye.y<(box.z+box.w)*.5?box.z:box.w;u=vec3(box.x,Y,b.x);v=vec3(box.y,Y,b.x);}
   vec2 s=floor(screen(dot(u-eye,F)>dot(v-eye,F)?u:v)/cell),r=c-s;int i=int(e2.z+mod((r.y+400.)*211.+mod(c2.w,97.)*13.+r.x+4000.,e2.w));int t=int(texelFetch(text,ivec2(i&1023,i>>10),0).r*255.+.5);if(t>32)ch=t;
   strong=1.9;lift=.06;back=.46;float hh=hash(cx,uint(q)),fall=fract(time*(.08+hh*.25)+hh*31.)*90.-mod(c.y,90.);if(hh<.16&&fall>0.&&fall<7.){float w=1.-fall/7.;strong+=2.2*w;lift+=.16*w;}}}
 else if(q>0&&(q-1)%4>=2){float h=hash(cx,cy^uint(q));ch=light<.10?32:h<.34?46:h<.52&&light>.2?58:h<.60&&light>.35?43:32;back=.80;strong=1.7;}
 float ink=ch==32?0.:texelFetch(sheet,ivec2((ch&15)*int(cell.x)+int(f.x*cell.x),(ch>>4)*int(cell.y)+int(f.y*cell.y)),0).r;
 
 if(lay>.5&&id<20000.&&(id>0.||a.a<50000.)&&mk!=6.){vec3 d=ray(gl_FragCoord.xy),dx=ray(gl_FragCoord.xy+vec2(1,0)),dy=ray(gl_FragCoord.xy+vec2(0,1));float fall=0.,f2;
  if(q==0){if(d.z<-1e-4){vec2 p=eye.xy-d.xy*eye.z/d.z,px=eye.xy-dx.xy*eye.z/min(dx.z,-1e-5),py=eye.xy-dy.xy*eye.z/min(dy.z,-1e-5),k2=steps(a.a);float hi=LINE*exp2(k2.x);
    ink=mix(grains(p,px,py,hi,light),grains(p,px,py,hi*2.,light),k2.y);own=mix(own,tone(mean+bl),.25);strong=1.7;back=.88;lift=.03;
    ivec2 g2=ivec2(floor((p-world.xy)/.8));if(g2.x>=0&&g2.y>=0&&g2.x<int(grid.x)&&g2.y<int(grid.y)){vec4 l=at(bCell+(g2.y*int(grid.x)+g2.x)*3+2);
     for(int j=0;j<int(l.z);j++){int w=int(l.y)+j;int n2=bSign+int(at(bItem+(w>>2))[w&3])*2;vec4 s=at(n2);float v=title(p,px,py,s.xy,s.w>.5,s.z,at(n2+1).xy);if(v>0.){ink=max(ink*.4,v);strong=1.5;lift=.20;}}}}}
  else{int side=(q-1)%4,P=bPart+(q-1)/4*9;vec4 box=at(P),b=at(P+1),c2=at(P+2),mi=at(P+7),e2=at(bCrate+int(mi.x)*2+1);float X=box.y-box.x,Y=box.w-box.z;
   if(side<2&&e2.w>0.){bool rd=int(b.z)==5&&side==0;vec2 u=wall(box,side==0,rd,d,d),ux=wall(box,side==0,rd,d,dx),uy=wall(box,side==0,rd,d,dy);float wide=rd?3.14159265*X:side==0?Y:X;
    vec3 near=clamp(eye,vec3(box.x,box.z,b.x),vec3(box.y,box.w,b.y));vec2 k2=steps(max(distance(near,eye),.2));float hi=LINE*exp2(k2.x),from=mod(c2.w,97.)*13.;
    for(int i=0;i<holes;i++){vec4 H=hole[i];if(H.z<b.x-.02||H.z>b.y+.02)continue;vec2 m=vec2(box.x+box.y,box.z+box.w)*.5;float v=0.;
     if(rd){if(abs(distance(H.xy,m)-X*.5)>.04)continue;v=(atan(H.x-m.x,H.y-m.y)+3.14159265)*X*.5;}
     else if(side==0){if(abs(H.x-(d.x>0.?box.x:box.y))>.02||H.y<box.z||H.y>box.w)continue;v=d.x>0.?box.w-H.y:H.y-box.z;}
     else{if(abs(H.y-(d.y>0.?box.z:box.w))>.02||H.x<box.x||H.x>box.y)continue;v=d.y>0.?H.x-box.x:box.y-H.x;}
     pit[pits++]=vec3(v,b.y-H.z,H.w);}
    #define DOWN(v) vec2((v).x,b.y-(v).y)
    ink=page(DOWN(u),DOWN(ux),DOWN(uy),wide,hi,from,e2,c2.w,c2.y,b.y-b.x,fall);if(k2.y>0.){ink=mix(ink,page(DOWN(u),DOWN(ux),DOWN(uy),wide,hi*2.,from,e2,c2.w,c2.y,b.y-b.x,f2),k2.y);fall=mix(fall,f2,k2.y);}
    if(mk==0.){own=mix(own,tone(mean+bl),.35);strong=1.9+2.2*fall;lift=.06+.16*fall;back=.50;}else{own=tone(col+bl);strong=1.30;lift=.02;back=.84;}
    if(lay>1.5&&c2.z!=1.&&c2.z!=2.){vec3 t;ink*=.55;frame=built(P,side,d,wide,u,ux,uy,t);wood=t*(.30+.85*sqrt(max(light,.02)));}}
   else if(side>=2&&d.z<0.){ink=0.;back=.92;strong=1.5;lift=.10;int fm=int(b.z);if(fm<5){bool ax=fm==0?X>=Y:fm==1||fm==3;vec2 mid=vec2(box.x+box.y,box.z+box.w)*.5;float room=ax?Y:X,z0=e.z;vec2 sl=vec2(0);
    if(side==3&&fm>0){float kx;// Which slope: the one this side of the ridge, or the only one.
     if(fm<3){vec2 p=eye.xy+d.xy*(a.a/length(d));float s=ax?sign(p.y-mid.y):sign(p.x-mid.x);kx=-(b.y-b.w)/(room*.5)*s;mid+=(ax?vec2(0,s):vec2(s,0))*room*.25;z0=(b.y+b.w)*.5;room*=.5;}
     else{kx=(b.y-b.w)/room;z0=(b.y+b.w)*.5;}
     sl=ax?vec2(0,kx):vec2(kx,0);}
    // The plane z = z0 + sl.(p - mid).
    #define FLOOR(v) (eye.xy+(v).xy*((z0+dot(sl,eye.xy-mid)-eye.z)/((v).z-dot(sl,(v).xy))))
    vec2 of=at(bName+int(mi.x)).xy;float hi=min(room*.5,(ax?X:Y)*.86/(of.y*SLIM));ink=title(FLOOR(d),FLOOR(dx),FLOOR(dy),mid,ax,hi,of);}}}
  leafy=vec3(-1.);}
 float gn=mk==6.?0.:1.;vec3 low=own*back,high=leafy.x<0.?own*strong+lift*mix(vec3(1),vec3(.35,1.,.55),gn):leafy;vec3 r=mix(low,high,ink);if(lay>1.5)r=mix(r,wood,frame);if(line>0.)r=mix(r,max(own*1.7+vec3(.02,.07,.035),r),line*.8);if(mk==6.)r=max(r,own);o=vec4(last(r,gl_FragCoord.xy/full),1.);}
